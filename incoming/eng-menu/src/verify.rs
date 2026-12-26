//! Exhaustive 6-command navigation graph verifier and locale key completeness collector.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::bindings::KeyBindings;
use crate::command::MenuCommand;
use crate::error::MenuError;
use crate::page::{ControlKind, MenuCatalog};
use crate::runtime::{MenuMode, MenuRuntime};
use crate::settings::{SettingKind, SettingsSchema, SettingsStore};

/// Standard UI text keys resolved by the runtime and layout engine.
pub const STANDARD_UI_KEYS: [&str; 10] = [
    "ui.on",
    "ui.off",
    "ui.unbound",
    "ui.listening",
    "ui.conflict",
    "ui.confirm",
    "ui.cancel",
    "ui.footer_hint",
    "ui.footer_conflict",
    "ui.footer_leave_blocked",
];

/// Result of running an exhaustive walk over a [`MenuCatalog`] using only
/// `Up`, `Down`, `Left`, `Right`, `Accept`, and `Back`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavigationReport {
    pub states_explored: usize,
    pub visited_pages: BTreeSet<String>,
    pub visited_controls: BTreeMap<String, BTreeSet<String>>,
    pub unreachable_pages: Vec<String>,
    pub unreachable_controls: Vec<(String, String)>,
    pub dead_end_pages: Vec<String>,
    pub dead_end_controls: Vec<(String, String)>,
}

impl NavigationReport {
    /// Returns `true` when every page and enabled control is reachable and zero dead ends exist.
    pub fn is_ok(&self) -> bool {
        self.unreachable_pages.is_empty()
            && self.unreachable_controls.is_empty()
            && self.dead_end_pages.is_empty()
            && self.dead_end_controls.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ModeTag {
    Normal,
    Listening(String),
    Confirming(String, bool),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct NavNode {
    stack: Vec<String>,
    row: usize,
    col: usize,
    mode: ModeTag,
}

impl NavNode {
    fn from_runtime(rt: &MenuRuntime) -> Self {
        let stack = rt.stack().iter().map(|f| f.page_id.clone()).collect();
        let (row, col) = rt.focus_coords();
        let mode = match rt.mode() {
            MenuMode::Normal => ModeTag::Normal,
            MenuMode::ListeningForBinding { action_id } => ModeTag::Listening(action_id.clone()),
            MenuMode::Confirming { prompt_key, confirm_focused, .. } => {
                ModeTag::Confirming(prompt_key.clone(), *confirm_focused)
            }
        };
        Self { stack, row, col, mode }
    }

    fn is_entry_root(&self) -> bool {
        self.stack.len() == 1 && self.mode == ModeTag::Normal
    }

    fn current_page_id(&self) -> &str {
        self.stack.last().map(String::as_str).unwrap_or("")
    }
}

/// Exhaustively explores the real [`MenuRuntime`] state graph from every entry page using ONLY
/// the six core commands (`Up`, `Down`, `Left`, `Right`, `Accept`, `Back`), proving:
///
/// 1. Every page in `catalog` is visited.
/// 2. Every enabled control on every page is focused.
/// 3. From every reachable state (including nested pages, key-listen states, and confirmation modals),
///    a path using only those six commands returns cleanly to an entry root (zero dead ends).
pub fn verify_navigation(
    catalog: &MenuCatalog,
    schema: &SettingsSchema,
    bindings: &KeyBindings,
) -> Result<NavigationReport, MenuError> {
    catalog.validate_links(schema, bindings)?;

    let mut nodes: BTreeMap<NavNode, MenuRuntime> = BTreeMap::new();
    let mut reverse_edges: BTreeMap<NavNode, BTreeSet<NavNode>> = BTreeMap::new();
    let mut queue: VecDeque<NavNode> = VecDeque::new();

    for entry in catalog.entry_pages() {
        let rt = MenuRuntime::new(
            entry,
            catalog.clone(),
            schema.clone(),
            SettingsStore::defaults(schema),
            bindings.clone(),
        )?;
        let root_node = NavNode::from_runtime(&rt);
        if !nodes.contains_key(&root_node) {
            nodes.insert(root_node.clone(), rt);
            queue.push_back(root_node);
        }
    }

    while let Some(current_node) = queue.pop_front() {
        let current_rt = nodes.get(&current_node).expect("queued node exists").clone();
        for cmd in MenuCommand::CORE_WALK {
            let mut next_rt = current_rt.clone();
            let _ = next_rt.handle_command(cmd);
            let next_node = NavNode::from_runtime(&next_rt);
            reverse_edges.entry(next_node.clone()).or_default().insert(current_node.clone());
            if !nodes.contains_key(&next_node) {
                nodes.insert(next_node.clone(), next_rt);
                queue.push_back(next_node);
            }
        }
    }

    // Collect visited pages and controls.
    let mut visited_pages = BTreeSet::new();
    let mut visited_controls: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for node in nodes.keys() {
        let page_id = node.current_page_id();
        visited_pages.insert(page_id.to_owned());
        if let Some(page) = catalog.page(page_id)
            && let Some(ctrl) = page.control_at(node.row, node.col)
        {
            visited_controls.entry(page_id.to_owned()).or_default().insert(ctrl.id.clone());
        }
    }

    // Reverse BFS from all entry root states to find any state that cannot return to root.
    let mut can_return: BTreeSet<NavNode> = BTreeSet::new();
    let mut rev_queue: VecDeque<NavNode> = VecDeque::new();
    for node in nodes.keys() {
        if node.is_entry_root() {
            can_return.insert(node.clone());
            rev_queue.push_back(node.clone());
        }
    }
    while let Some(target) = rev_queue.pop_front() {
        if let Some(preds) = reverse_edges.get(&target) {
            for pred in preds {
                if can_return.insert(pred.clone()) {
                    rev_queue.push_back(pred.clone());
                }
            }
        }
    }

    let mut unreachable_pages = Vec::new();
    let mut unreachable_controls = Vec::new();
    for page_id in catalog.page_ids() {
        if !visited_pages.contains(page_id) {
            unreachable_pages.push(page_id.clone());
        }
        if let Some(page) = catalog.page(page_id) {
            let seen_on_page = visited_controls.get(page_id);
            for (_, _, ctrl) in page.iter_controls() {
                if ctrl.enabled && !seen_on_page.is_some_and(|s| s.contains(&ctrl.id)) {
                    unreachable_controls.push((page_id.clone(), ctrl.id.clone()));
                }
            }
        }
    }

    let mut dead_pages_set = BTreeSet::new();
    let mut dead_controls_set = BTreeSet::new();
    for node in nodes.keys() {
        if !can_return.contains(node) {
            let page_id = node.current_page_id().to_owned();
            dead_pages_set.insert(page_id.clone());
            if let Some(page) = catalog.page(&page_id)
                && let Some(ctrl) = page.control_at(node.row, node.col)
            {
                dead_controls_set.insert((page_id, ctrl.id.clone()));
            }
        }
    }

    Ok(NavigationReport {
        states_explored: nodes.len(),
        visited_pages,
        visited_controls,
        unreachable_pages,
        unreachable_controls,
        dead_end_pages: dead_pages_set.into_iter().collect(),
        dead_end_controls: dead_controls_set.into_iter().collect(),
    })
}

/// Collects every symbolic text key referenced by `catalog`, `schema`, `bindings`, and runtime UI labels.
pub fn collect_required_locale_keys(
    catalog: &MenuCatalog,
    schema: &SettingsSchema,
    bindings: &KeyBindings,
) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();

    for key in STANDARD_UI_KEYS {
        keys.insert(key.to_owned());
    }

    for page in catalog.pages().values() {
        keys.insert(page.title_key.clone());
        if let Some(sub) = &page.subtitle_key {
            keys.insert(sub.clone());
        }
        for (_, _, ctrl) in page.iter_controls() {
            keys.insert(ctrl.label_key.clone());
            if let ControlKind::Button { confirm_key: Some(ck), .. } = &ctrl.kind {
                keys.insert(ck.clone());
            }
        }
    }

    for spec in &schema.settings {
        keys.insert(spec.label_key.clone());
        if let SettingKind::Choice { options, .. } = &spec.kind {
            for opt in options {
                keys.insert(opt.label_key.clone());
            }
        }
    }

    for spec in bindings.specs().values() {
        keys.insert(spec.label_key.clone());
    }

    keys
}
