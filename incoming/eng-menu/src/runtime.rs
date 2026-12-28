//! Deterministic headless menu runtime driven exclusively by [`MenuCommand`] and [`InputCode`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bindings::{BindingConflict, InputCode, KeyBindings, LeaveBlocker, RebindError, RebindPolicy};
use crate::command::MenuCommand;
use crate::error::MenuError;
use crate::layout::{LayoutStyle, PageLayout, TextMeasurer, Viewport, solve_page_layout};
use crate::locale::LocaleTable;
use crate::page::{ButtonAction, ControlDef, ControlKind, MenuCatalog, PageDef};
use crate::settings::{SettingValue, SettingsSchema, SettingsStore};

/// Metadata for one generic save slot (no game-specific concepts).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSlotMeta {
    pub occupied: bool,
    pub revision: u64,
}

/// Deterministic save-slot index manipulated by `SaveSlot`, `LoadSlot`, and `DeleteSlot` actions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSlotStore {
    slots: BTreeMap<String, SaveSlotMeta>,
}

impl SaveSlotStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn slot(&self, slot_id: &str) -> SaveSlotMeta {
        self.slots.get(slot_id).cloned().unwrap_or_default()
    }

    pub fn save(&mut self, slot_id: &str) -> SaveSlotMeta {
        let entry = self.slots.entry(slot_id.to_owned()).or_default();
        entry.occupied = true;
        entry.revision = entry.revision.saturating_add(1);
        entry.clone()
    }

    pub fn delete(&mut self, slot_id: &str) -> bool {
        let entry = self.slots.entry(slot_id.to_owned()).or_default();
        let was_occupied = entry.occupied;
        entry.occupied = false;
        was_occupied
    }
}

/// Active modal or interaction mode inside [`MenuRuntime`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuMode {
    Normal,
    ListeningForBinding { action_id: String },
    Confirming { prompt_key: String, action: ButtonAction, confirm_focused: bool },
}

/// One page frame on the navigation stack with remembered focus coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageFrame {
    pub page_id: String,
    pub row: usize,
    pub col: usize,
}

/// Pure-data effects produced by [`MenuRuntime::handle_command`] and [`MenuRuntime::submit_binding_input`].
#[derive(Clone, Debug, PartialEq)]
pub enum MenuEffect {
    FocusChanged { page_id: String, control_id: String },
    PageOpened { from_page: String, to_page: String },
    PageClosed { from_page: String, to_page: String },
    PageSwitchedTab { from_page: String, to_page: String },
    BackDisallowed { page_id: String },
    RootBack { page_id: String },
    SettingChanged { setting_id: String, value: SettingValue },
    SettingsReset,
    BindingListenStarted { action_id: String },
    BindingListenCancelled { action_id: String },
    BindingChanged { action_id: String, input: InputCode, conflicts: Vec<BindingConflict> },
    BindingRejected { action_id: String, error: RebindError },
    BindingsReset,
    LeaveBlocked { page_id: String, blockers: Vec<LeaveBlocker> },
    ConfirmationOpened { prompt_key: String },
    ConfirmationCancelled,
    SlotSaved { slot_id: String, revision: u64 },
    SlotLoaded { slot_id: String, occupied: bool, revision: u64 },
    SlotDeleted { slot_id: String, was_occupied: bool },
    EventEmitted { event_id: String },
}

/// Headless menu state machine managing navigation stack, focus, settings, bindings, and save slots.
#[derive(Clone, Debug)]
pub struct MenuRuntime {
    catalog: MenuCatalog,
    schema: SettingsSchema,
    settings: SettingsStore,
    bindings: KeyBindings,
    save_slots: SaveSlotStore,
    stack: Vec<PageFrame>,
    mode: MenuMode,
    rebind_policy: RebindPolicy,
}

impl MenuRuntime {
    /// Creates a validated menu runtime opened at `entry_page`.
    pub fn new(
        entry_page: &str,
        catalog: MenuCatalog,
        schema: SettingsSchema,
        settings: SettingsStore,
        bindings: KeyBindings,
    ) -> Result<Self, MenuError> {
        catalog.validate_links(&schema, &bindings)?;
        let page = catalog
            .page(entry_page)
            .ok_or_else(|| MenuError::new(format!("entry page '{entry_page}' not found in catalog")))?;
        let (row, col) = page
            .first_focus()
            .ok_or_else(|| MenuError::new(format!("entry page '{entry_page}' has no enabled controls")))?;

        Ok(Self {
            catalog,
            schema,
            settings,
            bindings,
            save_slots: SaveSlotStore::new(),
            stack: vec![PageFrame { page_id: entry_page.to_owned(), row, col }],
            mode: MenuMode::Normal,
            rebind_policy: RebindPolicy::KeepBothAndSurfaceConflict,
        })
    }

    pub fn catalog(&self) -> &MenuCatalog {
        &self.catalog
    }

    pub fn schema(&self) -> &SettingsSchema {
        &self.schema
    }

    pub fn settings(&self) -> &SettingsStore {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut SettingsStore {
        &mut self.settings
    }

    pub fn bindings(&self) -> &KeyBindings {
        &self.bindings
    }

    pub fn bindings_mut(&mut self) -> &mut KeyBindings {
        &mut self.bindings
    }

    pub fn save_slots(&self) -> &SaveSlotStore {
        &self.save_slots
    }

    pub fn mode(&self) -> &MenuMode {
        &self.mode
    }

    pub fn stack(&self) -> &[PageFrame] {
        &self.stack
    }

    pub fn set_rebind_policy(&mut self, policy: RebindPolicy) {
        self.rebind_policy = policy;
    }

    pub fn is_at_root(&self) -> bool {
        self.stack.len() == 1
    }

    pub fn current_frame(&self) -> &PageFrame {
        self.stack.last().expect("menu navigation stack is never empty")
    }

    pub fn current_page(&self) -> &PageDef {
        let id = &self.current_frame().page_id;
        self.catalog.page(id).expect("stacked page id is always validated in catalog")
    }

    pub fn focus_coords(&self) -> (usize, usize) {
        let frame = self.current_frame();
        (frame.row, frame.col)
    }

    pub fn focused_control(&self) -> &ControlDef {
        let (r, c) = self.focus_coords();
        self.current_page().control_at(r, c).expect("focused coordinates always point to a valid control")
    }

    /// Processes one of the eight [`MenuCommand`]s and returns all resulting [`MenuEffect`]s.
    pub fn handle_command(&mut self, cmd: MenuCommand) -> Vec<MenuEffect> {
        match self.mode.clone() {
            MenuMode::Confirming { prompt_key, action, confirm_focused } => {
                self.handle_confirm_command(cmd, prompt_key, action, confirm_focused)
            }
            MenuMode::ListeningForBinding { action_id } => {
                if cmd == MenuCommand::Back {
                    self.mode = MenuMode::Normal;
                    vec![MenuEffect::BindingListenCancelled { action_id }]
                } else {
                    Vec::new()
                }
            }
            MenuMode::Normal => self.handle_normal_command(cmd),
        }
    }

    /// Delivers a physical [`InputCode`] while the runtime is in [`MenuMode::ListeningForBinding`].
    pub fn submit_binding_input(&mut self, code: InputCode) -> Vec<MenuEffect> {
        let MenuMode::ListeningForBinding { action_id } = self.mode.clone() else {
            return Vec::new();
        };
        self.mode = MenuMode::Normal;
        match self.bindings.rebind(&action_id, 0, code.clone(), self.rebind_policy) {
            Ok(outcome) => vec![MenuEffect::BindingChanged {
                action_id: outcome.action_id,
                input: outcome.bound,
                conflicts: outcome.conflicts,
            }],
            Err(error) => vec![MenuEffect::BindingRejected { action_id, error }],
        }
    }

    /// Computes numeric layout geometry for the currently active page.
    pub fn layout_current_page(
        &self,
        viewport: Viewport,
        text_scale: f64,
        locale: &LocaleTable,
        measurer: &dyn TextMeasurer,
        style: &LayoutStyle,
    ) -> PageLayout {
        let page = self.current_page();
        let listening_action = match &self.mode {
            MenuMode::ListeningForBinding { action_id } => Some(action_id.as_str()),
            _ => None,
        };
        let footer_text = if page.require_valid_bindings_to_leave && self.bindings.can_leave_page().is_err() {
            locale.resolve("ui.footer_leave_blocked")
        } else if page.require_valid_bindings_to_leave && !self.bindings.conflicts().is_empty() {
            locale.resolve("ui.footer_conflict")
        } else {
            locale.resolve("ui.footer_hint")
        };

        solve_page_layout(
            page,
            &self.catalog,
            &self.schema,
            &self.settings,
            &self.bindings,
            locale,
            measurer,
            viewport,
            text_scale,
            self.focus_coords(),
            listening_action,
            &footer_text,
            style,
        )
    }

    fn handle_confirm_command(
        &mut self,
        cmd: MenuCommand,
        prompt_key: String,
        action: ButtonAction,
        confirm_focused: bool,
    ) -> Vec<MenuEffect> {
        match cmd {
            MenuCommand::Left | MenuCommand::Right | MenuCommand::Up | MenuCommand::Down => {
                self.mode = MenuMode::Confirming { prompt_key, action, confirm_focused: !confirm_focused };
                Vec::new()
            }
            MenuCommand::Accept => {
                self.mode = MenuMode::Normal;
                if confirm_focused {
                    self.execute_button_action(&action)
                } else {
                    vec![MenuEffect::ConfirmationCancelled]
                }
            }
            MenuCommand::Back => {
                self.mode = MenuMode::Normal;
                vec![MenuEffect::ConfirmationCancelled]
            }
            MenuCommand::NextPage | MenuCommand::PrevPage => Vec::new(),
        }
    }

    fn handle_normal_command(&mut self, cmd: MenuCommand) -> Vec<MenuEffect> {
        match cmd {
            MenuCommand::Up => self.move_vertical(-1),
            MenuCommand::Down => self.move_vertical(1),
            MenuCommand::Left => self.handle_horizontal(-1),
            MenuCommand::Right => self.handle_horizontal(1),
            MenuCommand::Accept => self.handle_accept(),
            MenuCommand::Back => self.try_pop_page(),
            MenuCommand::NextPage => self.switch_tab(1),
            MenuCommand::PrevPage => self.switch_tab(-1),
        }
    }

    fn move_vertical(&mut self, dir: isize) -> Vec<MenuEffect> {
        let page = self.current_page().clone();
        let (cur_row, cur_col) = self.focus_coords();
        let enabled_rows: Vec<usize> = page
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.controls.iter().any(|c| c.enabled))
            .map(|(idx, _)| idx)
            .collect();
        if enabled_rows.len() <= 1 {
            return Vec::new();
        }
        let pos = enabled_rows.iter().position(|&r| r == cur_row).unwrap_or(0) as isize;
        let next_pos = (pos + dir).rem_euclid(enabled_rows.len() as isize) as usize;
        let next_row = enabled_rows[next_pos];

        // Preserve column affinity while landing on an enabled control in `next_row`.
        let enabled_cols: Vec<usize> =
            page.rows[next_row].controls.iter().enumerate().filter(|(_, c)| c.enabled).map(|(idx, _)| idx).collect();
        let next_col =
            if enabled_cols.contains(&cur_col) { cur_col } else { enabled_cols[cur_col.min(enabled_cols.len() - 1)] };

        if (next_row, next_col) == (cur_row, cur_col) {
            return Vec::new();
        }
        let frame = self.stack.last_mut().expect("stack non-empty");
        frame.row = next_row;
        frame.col = next_col;
        let ctrl_id = page.rows[next_row].controls[next_col].id.clone();
        vec![MenuEffect::FocusChanged { page_id: page.id, control_id: ctrl_id }]
    }

    fn handle_horizontal(&mut self, dir: isize) -> Vec<MenuEffect> {
        let page = self.current_page().clone();
        let (cur_row, cur_col) = self.focus_coords();
        let ctrl = &page.rows[cur_row].controls[cur_col];

        match &ctrl.kind {
            ControlKind::Slider { setting_id } | ControlKind::Choice { setting_id } => {
                if let Ok(value) = self.settings.adjust(setting_id, dir as i32, &self.schema) {
                    return vec![MenuEffect::SettingChanged { setting_id: setting_id.clone(), value }];
                }
                Vec::new()
            }
            _ => {
                let enabled_cols: Vec<usize> = page.rows[cur_row]
                    .controls
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.enabled)
                    .map(|(idx, _)| idx)
                    .collect();
                if enabled_cols.len() <= 1 {
                    return Vec::new();
                }
                let pos = enabled_cols.iter().position(|&c| c == cur_col).unwrap_or(0) as isize;
                let next_pos = (pos + dir).rem_euclid(enabled_cols.len() as isize) as usize;
                let next_col = enabled_cols[next_pos];
                if next_col == cur_col {
                    return Vec::new();
                }
                let frame = self.stack.last_mut().expect("stack non-empty");
                frame.col = next_col;
                let ctrl_id = page.rows[cur_row].controls[next_col].id.clone();
                vec![MenuEffect::FocusChanged { page_id: page.id, control_id: ctrl_id }]
            }
        }
    }

    fn handle_accept(&mut self) -> Vec<MenuEffect> {
        let ctrl = self.focused_control().clone();
        match ctrl.kind {
            ControlKind::Button { action, confirm_key } => {
                if let Some(prompt_key) = confirm_key {
                    self.mode = MenuMode::Confirming { prompt_key: prompt_key.clone(), action, confirm_focused: false };
                    vec![MenuEffect::ConfirmationOpened { prompt_key }]
                } else {
                    self.execute_button_action(&action)
                }
            }
            ControlKind::Toggle { setting_id } | ControlKind::Choice { setting_id } => {
                if let Ok(value) = self.settings.adjust(&setting_id, 1, &self.schema) {
                    vec![MenuEffect::SettingChanged { setting_id, value }]
                } else {
                    Vec::new()
                }
            }
            ControlKind::Slider { .. } => Vec::new(),
            ControlKind::KeyBind { action_id } => {
                self.mode = MenuMode::ListeningForBinding { action_id: action_id.clone() };
                vec![MenuEffect::BindingListenStarted { action_id }]
            }
        }
    }

    fn execute_button_action(&mut self, action: &ButtonAction) -> Vec<MenuEffect> {
        match action {
            ButtonAction::OpenPage(target_id) => self.open_page(target_id),
            ButtonAction::SwitchRoot(target_id) => self.switch_root(target_id),
            ButtonAction::Back => self.try_pop_page(),
            ButtonAction::EmitEvent(event_id) => vec![MenuEffect::EventEmitted { event_id: event_id.clone() }],
            ButtonAction::ResetSettings => {
                self.settings.reset_all(&self.schema);
                vec![MenuEffect::SettingsReset]
            }
            ButtonAction::ResetBindings => {
                self.bindings.restore_defaults();
                vec![MenuEffect::BindingsReset]
            }
            ButtonAction::SaveSlot(slot_id) => {
                let meta = self.save_slots.save(slot_id);
                vec![MenuEffect::SlotSaved { slot_id: slot_id.clone(), revision: meta.revision }]
            }
            ButtonAction::LoadSlot(slot_id) => {
                let meta = self.save_slots.slot(slot_id);
                vec![MenuEffect::SlotLoaded {
                    slot_id: slot_id.clone(),
                    occupied: meta.occupied,
                    revision: meta.revision,
                }]
            }
            ButtonAction::DeleteSlot(slot_id) => {
                let was_occupied = self.save_slots.delete(slot_id);
                vec![MenuEffect::SlotDeleted { slot_id: slot_id.clone(), was_occupied }]
            }
        }
    }

    fn check_can_leave_current(&self) -> Result<(), MenuEffect> {
        let page = self.current_page();
        if page.require_valid_bindings_to_leave
            && let Err(blockers) = self.bindings.can_leave_page()
        {
            return Err(MenuEffect::LeaveBlocked { page_id: page.id.clone(), blockers });
        }
        Ok(())
    }

    fn open_page(&mut self, target_id: &str) -> Vec<MenuEffect> {
        if let Err(blocked) = self.check_can_leave_current() {
            return vec![blocked];
        }
        let from_page = self.current_frame().page_id.clone();
        if from_page == target_id {
            return Vec::new();
        }
        // If target is already earlier on the stack, unwind to it to prevent unbounded cycles.
        if let Some(pos) = self.stack.iter().position(|f| f.page_id == target_id) {
            self.stack.truncate(pos + 1);
            return vec![MenuEffect::PageOpened { from_page, to_page: target_id.to_owned() }];
        }
        let Some(target) = self.catalog.page(target_id) else {
            return Vec::new();
        };
        let Some((row, col)) = target.first_focus() else {
            return Vec::new();
        };
        self.stack.push(PageFrame { page_id: target_id.to_owned(), row, col });
        vec![MenuEffect::PageOpened { from_page, to_page: target_id.to_owned() }]
    }

    fn switch_root(&mut self, target_id: &str) -> Vec<MenuEffect> {
        if let Err(blocked) = self.check_can_leave_current() {
            return vec![blocked];
        }
        let from_page = self.current_frame().page_id.clone();
        let Some(target) = self.catalog.page(target_id) else {
            return Vec::new();
        };
        let Some((row, col)) = target.first_focus() else {
            return Vec::new();
        };
        self.stack.clear();
        self.stack.push(PageFrame { page_id: target_id.to_owned(), row, col });
        vec![MenuEffect::PageOpened { from_page, to_page: target_id.to_owned() }]
    }

    fn try_pop_page(&mut self) -> Vec<MenuEffect> {
        if let Err(blocked) = self.check_can_leave_current() {
            return vec![blocked];
        }
        let current = self.current_page();
        let from_page = current.id.clone();
        if self.stack.len() == 1 {
            return vec![MenuEffect::RootBack { page_id: from_page }];
        }
        if !current.allow_back {
            return vec![MenuEffect::BackDisallowed { page_id: from_page }];
        }
        self.stack.pop();
        let to_page = self.current_frame().page_id.clone();
        vec![MenuEffect::PageClosed { from_page, to_page }]
    }

    fn switch_tab(&mut self, dir: isize) -> Vec<MenuEffect> {
        let current = self.current_page();
        let Some(group) = current.tab_group.clone() else {
            return Vec::new();
        };
        let Some(pages) = self.catalog.tab_group_pages(&group) else {
            return Vec::new();
        };
        if pages.len() <= 1 {
            return Vec::new();
        }
        if let Err(blocked) = self.check_can_leave_current() {
            return vec![blocked];
        }
        let from_page = current.id.clone();
        let idx = pages.iter().position(|id| id == &from_page).unwrap_or(0) as isize;
        let next_idx = (idx + dir).rem_euclid(pages.len() as isize) as usize;
        let to_page = pages[next_idx].clone();
        let Some(target) = self.catalog.page(&to_page) else {
            return Vec::new();
        };
        let Some((row, col)) = target.first_focus() else {
            return Vec::new();
        };
        if let Some(top) = self.stack.last_mut() {
            top.page_id = to_page.clone();
            top.row = row;
            top.col = col;
        }
        vec![MenuEffect::PageSwitchedTab { from_page, to_page }]
    }
}
