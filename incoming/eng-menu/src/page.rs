//! Data-driven menu page and control definitions loaded and validated from RON files.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::bindings::KeyBindings;
use crate::error::{MenuError, parse_ron_strict, to_ron_pretty};
use crate::settings::{SettingKind, SettingsSchema};

fn default_true() -> bool {
    true
}

/// Action executed when a [`ControlKind::Button`] is activated via `Accept`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ButtonAction {
    /// Push another page onto the navigation stack.
    OpenPage(String),
    /// Replace the navigation stack with another declared entry root page (e.g., Pause -> Main Menu).
    SwitchRoot(String),
    /// Pop the current page (identical to pressing `Back`).
    Back,
    /// Emit a generic host event identifier (e.g., `"start_session"`, `"resume"`, `"quit"`).
    EmitEvent(String),
    /// Reset every setting in the settings store back to its schema default.
    ResetSettings,
    /// Reset every key/gamepad binding back to its schema default.
    ResetBindings,
    /// Write state to a numbered/named save slot.
    SaveSlot(String),
    /// Load state from a numbered/named save slot.
    LoadSlot(String),
    /// Clear a numbered/named save slot.
    DeleteSlot(String),
}

/// Interactive behavior of a single control on a menu page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlKind {
    /// Pressable button with an optional confirmation dialog text key.
    Button {
        action: ButtonAction,
        #[serde(default)]
        confirm_key: Option<String>,
    },
    /// Boolean on/off switch bound to a `SettingKind::Bool` setting.
    Toggle { setting_id: String },
    /// Numeric range slider bound to a `SettingKind::Int` or `SettingKind::Float` setting.
    Slider { setting_id: String },
    /// Discrete selector bound to a `SettingKind::Choice` setting.
    Choice { setting_id: String },
    /// Interactive key/gamepad binding row bound to an action in [`KeyBindings`].
    KeyBind { action_id: String },
}

impl ControlKind {
    /// Returns `true` if `Left` and `Right` adjust this control's value instead of moving focus.
    pub fn consumes_horizontal_nav(&self) -> bool {
        matches!(self, Self::Slider { .. } | Self::Choice { .. })
    }
}

/// One focusable control definition inside a [`ControlRow`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlDef {
    pub id: String,
    pub label_key: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub kind: ControlKind,
}

/// A horizontal row containing one or more controls.
///
/// Single-control rows span full width and may hold any [`ControlKind`].
/// Multi-control rows form a horizontal focus strip navigated with `Left`/`Right`
/// and may not contain `Slider` or `Choice` controls (which consume `Left`/`Right`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlRow {
    pub controls: Vec<ControlDef>,
}

/// Complete declarative definition of one menu page, loaded from a RON file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageDef {
    pub id: String,
    pub title_key: String,
    #[serde(default)]
    pub subtitle_key: Option<String>,
    #[serde(default)]
    pub tab_group: Option<String>,
    #[serde(default = "default_true")]
    pub allow_back: bool,
    #[serde(default)]
    pub require_valid_bindings_to_leave: bool,
    pub rows: Vec<ControlRow>,
}

impl PageDef {
    /// Parses and validates a single [`PageDef`] from RON text.
    pub fn from_ron(text: &str) -> Result<Self, MenuError> {
        let page: Self = parse_ron_strict(text)?;
        page.validate_standalone()?;
        Ok(page)
    }

    /// Serializes this page definition to deterministic pretty RON text.
    pub fn to_ron(&self) -> Result<String, MenuError> {
        self.validate_standalone()?;
        to_ron_pretty(self)
    }

    /// Validates all local invariants of a single page (before cross-page link checks).
    pub fn validate_standalone(&self) -> Result<(), MenuError> {
        if self.id.trim().is_empty() || self.id.contains('\0') {
            return Err(MenuError::new("page id must be non-empty"));
        }
        if self.title_key.trim().is_empty() || self.title_key.contains('\0') {
            return Err(MenuError::new(format!("page '{}' has an empty title_key", self.id)));
        }
        if let Some(sub) = &self.subtitle_key
            && (sub.trim().is_empty() || sub.contains('\0'))
        {
            return Err(MenuError::new(format!("page '{}' has an empty subtitle_key", self.id)));
        }
        if let Some(group) = &self.tab_group
            && (group.trim().is_empty() || group.contains('\0'))
        {
            return Err(MenuError::new(format!("page '{}' has an empty tab_group", self.id)));
        }
        if self.rows.is_empty() {
            return Err(MenuError::new(format!("page '{}' must contain at least one row", self.id)));
        }

        let mut seen_controls = BTreeSet::new();
        let mut enabled_count = 0usize;
        let mut has_reset_bindings = false;

        for (row_idx, row) in self.rows.iter().enumerate() {
            if row.controls.is_empty() {
                return Err(MenuError::new(format!("page '{}' row {row_idx} contains no controls", self.id)));
            }
            for ctrl in &row.controls {
                if ctrl.id.trim().is_empty() || ctrl.id.contains('\0') {
                    return Err(MenuError::new(format!("page '{}' row {row_idx} has an empty control id", self.id)));
                }
                if ctrl.label_key.trim().is_empty() || ctrl.label_key.contains('\0') {
                    return Err(MenuError::new(format!(
                        "page '{}' control '{}' has an empty label_key",
                        self.id, ctrl.id
                    )));
                }
                if !seen_controls.insert(ctrl.id.as_str()) {
                    return Err(MenuError::new(format!(
                        "page '{}' contains duplicate control id '{}'",
                        self.id, ctrl.id
                    )));
                }
                if row.controls.len() > 1 && ctrl.kind.consumes_horizontal_nav() {
                    return Err(MenuError::new(format!(
                        "page '{}' control '{}' consumes Left/Right and cannot share a multi-control row",
                        self.id, ctrl.id
                    )));
                }
                if ctrl.enabled {
                    enabled_count += 1;
                }
                match &ctrl.kind {
                    ControlKind::Button { action, confirm_key } => {
                        if let Some(key) = confirm_key
                            && (key.trim().is_empty() || key.contains('\0'))
                        {
                            return Err(MenuError::new(format!(
                                "page '{}' button '{}' has an empty confirm_key",
                                self.id, ctrl.id
                            )));
                        }
                        match action {
                            ButtonAction::OpenPage(target) | ButtonAction::SwitchRoot(target) => {
                                if target.trim().is_empty() {
                                    return Err(MenuError::new(format!(
                                        "page '{}' button '{}' has an empty page target",
                                        self.id, ctrl.id
                                    )));
                                }
                            }
                            ButtonAction::EmitEvent(ev) => {
                                if ev.trim().is_empty() {
                                    return Err(MenuError::new(format!(
                                        "page '{}' button '{}' has an empty EmitEvent id",
                                        self.id, ctrl.id
                                    )));
                                }
                            }
                            ButtonAction::SaveSlot(slot)
                            | ButtonAction::LoadSlot(slot)
                            | ButtonAction::DeleteSlot(slot) => {
                                if slot.trim().is_empty() {
                                    return Err(MenuError::new(format!(
                                        "page '{}' button '{}' has an empty save slot id",
                                        self.id, ctrl.id
                                    )));
                                }
                            }
                            ButtonAction::ResetBindings => {
                                if ctrl.enabled {
                                    has_reset_bindings = true;
                                }
                            }
                            ButtonAction::Back | ButtonAction::ResetSettings => {}
                        }
                    }
                    ControlKind::Toggle { setting_id }
                    | ControlKind::Slider { setting_id }
                    | ControlKind::Choice { setting_id } => {
                        if setting_id.trim().is_empty() {
                            return Err(MenuError::new(format!(
                                "page '{}' control '{}' has an empty setting_id",
                                self.id, ctrl.id
                            )));
                        }
                    }
                    ControlKind::KeyBind { action_id } => {
                        if action_id.trim().is_empty() {
                            return Err(MenuError::new(format!(
                                "page '{}' control '{}' has an empty action_id",
                                self.id, ctrl.id
                            )));
                        }
                    }
                }
            }
        }

        if enabled_count == 0 {
            return Err(MenuError::new(format!("page '{}' must contain at least one enabled control", self.id)));
        }
        if self.require_valid_bindings_to_leave && !has_reset_bindings {
            return Err(MenuError::new(format!(
                "page '{}' requires valid bindings to leave and must include an enabled ResetBindings button",
                self.id
            )));
        }

        Ok(())
    }

    /// Returns the `(row_idx, col_idx)` of the first enabled control on this page.
    pub fn first_focus(&self) -> Option<(usize, usize)> {
        for (r, row) in self.rows.iter().enumerate() {
            for (c, ctrl) in row.controls.iter().enumerate() {
                if ctrl.enabled {
                    return Some((r, c));
                }
            }
        }
        None
    }

    /// Returns a reference to the control at `(row, col)`.
    pub fn control_at(&self, row: usize, col: usize) -> Option<&ControlDef> {
        self.rows.get(row).and_then(|r| r.controls.get(col))
    }

    /// Iterates over all `(row_idx, col_idx, &ControlDef)` in deterministic row-major order.
    pub fn iter_controls(&self) -> impl Iterator<Item = (usize, usize, &ControlDef)> {
        self.rows
            .iter()
            .enumerate()
            .flat_map(|(r, row)| row.controls.iter().enumerate().map(move |(c, ctrl)| (r, c, ctrl)))
    }
}

/// Validated collection of interconnected menu pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuCatalog {
    entry_pages: Vec<String>,
    page_order: Vec<String>,
    pages: BTreeMap<String, PageDef>,
    tab_groups: BTreeMap<String, Vec<String>>,
}

impl MenuCatalog {
    /// Builds a validated [`MenuCatalog`] from entry page IDs and parsed [`PageDef`]s.
    pub fn from_pages(entry_pages: Vec<String>, pages: Vec<PageDef>) -> Result<Self, MenuError> {
        if entry_pages.is_empty() {
            return Err(MenuError::new("menu catalog must specify at least one entry page"));
        }
        let mut page_order = Vec::with_capacity(pages.len());
        let mut page_map = BTreeMap::new();
        let mut tab_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for page in pages {
            page.validate_standalone()?;
            if page_map.contains_key(&page.id) {
                return Err(MenuError::new(format!("duplicate page id '{}' in menu catalog", page.id)));
            }
            if let Some(group) = &page.tab_group {
                tab_groups.entry(group.clone()).or_default().push(page.id.clone());
            }
            page_order.push(page.id.clone());
            page_map.insert(page.id.clone(), page);
        }

        let mut seen_entries = BTreeSet::new();
        for entry in &entry_pages {
            if !page_map.contains_key(entry) {
                return Err(MenuError::new(format!("entry page '{entry}' does not exist in catalog")));
            }
            if !seen_entries.insert(entry.as_str()) {
                return Err(MenuError::new(format!("duplicate entry page '{entry}' in catalog")));
            }
        }

        Ok(Self { entry_pages, page_order, pages: page_map, tab_groups })
    }

    /// Validates cross-references across all pages, settings schema, and key bindings.
    pub fn validate_links(&self, schema: &SettingsSchema, bindings: &KeyBindings) -> Result<(), MenuError> {
        for page in self.pages.values() {
            for (_, _, ctrl) in page.iter_controls() {
                match &ctrl.kind {
                    ControlKind::Button { action: ButtonAction::OpenPage(target), .. } => {
                        if !self.pages.contains_key(target) {
                            return Err(MenuError::new(format!(
                                "page '{}' button '{}' links to unknown page '{target}'",
                                page.id, ctrl.id
                            )));
                        }
                    }
                    ControlKind::Button { action: ButtonAction::SwitchRoot(target), .. } => {
                        if !self.entry_pages.iter().any(|e| e == target) {
                            return Err(MenuError::new(format!(
                                "page '{}' button '{}' SwitchRoot target '{target}' is not a declared entry page",
                                page.id, ctrl.id
                            )));
                        }
                    }
                    ControlKind::Button { .. } => {}
                    ControlKind::Toggle { setting_id } => match schema.spec(setting_id) {
                        Some(spec) if matches!(spec.kind, SettingKind::Bool { .. }) => {}
                        Some(_) => {
                            return Err(MenuError::new(format!(
                                "page '{}' toggle '{}' references non-bool setting '{setting_id}'",
                                page.id, ctrl.id
                            )));
                        }
                        None => {
                            return Err(MenuError::new(format!(
                                "page '{}' toggle '{}' references unknown setting '{setting_id}'",
                                page.id, ctrl.id
                            )));
                        }
                    },
                    ControlKind::Slider { setting_id } => match schema.spec(setting_id) {
                        Some(spec) if matches!(spec.kind, SettingKind::Int { .. } | SettingKind::Float { .. }) => {}
                        Some(_) => {
                            return Err(MenuError::new(format!(
                                "page '{}' slider '{}' references non-numeric setting '{setting_id}'",
                                page.id, ctrl.id
                            )));
                        }
                        None => {
                            return Err(MenuError::new(format!(
                                "page '{}' slider '{}' references unknown setting '{setting_id}'",
                                page.id, ctrl.id
                            )));
                        }
                    },
                    ControlKind::Choice { setting_id } => match schema.spec(setting_id) {
                        Some(spec) if matches!(spec.kind, SettingKind::Choice { .. }) => {}
                        Some(_) => {
                            return Err(MenuError::new(format!(
                                "page '{}' choice '{}' references non-choice setting '{setting_id}'",
                                page.id, ctrl.id
                            )));
                        }
                        None => {
                            return Err(MenuError::new(format!(
                                "page '{}' choice '{}' references unknown setting '{setting_id}'",
                                page.id, ctrl.id
                            )));
                        }
                    },
                    ControlKind::KeyBind { action_id } => {
                        if bindings.spec(action_id).is_none() {
                            return Err(MenuError::new(format!(
                                "page '{}' keybind '{}' references unknown binding action '{action_id}'",
                                page.id, ctrl.id
                            )));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn entry_pages(&self) -> &[String] {
        &self.entry_pages
    }

    pub fn page_ids(&self) -> &[String] {
        &self.page_order
    }

    pub fn page(&self, id: &str) -> Option<&PageDef> {
        self.pages.get(id)
    }

    pub fn pages(&self) -> &BTreeMap<String, PageDef> {
        &self.pages
    }

    /// Returns the ordered sibling page IDs belonging to `tab_group`, if any.
    pub fn tab_group_pages(&self, tab_group: &str) -> Option<&[String]> {
        self.tab_groups.get(tab_group).map(Vec::as_slice)
    }
}
