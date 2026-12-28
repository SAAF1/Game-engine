//! Key, mouse, and gamepad rebinding with conflict detection, leave-page guards, and one-button reset.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::command::MenuCommand;
use crate::error::{MenuError, MenuWarning, WarningKind, parse_ron_strict, parse_ron_value, to_ron_pretty};

/// Device-independent physical input identifier (no OS or engine window dependency).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum InputCode {
    Key(String),
    Mouse(String),
    Gamepad(String),
}

impl InputCode {
    /// Validates that the code string is non-empty and free of NUL bytes.
    pub fn validate(&self) -> Result<(), MenuError> {
        let raw = match self {
            Self::Key(s) | Self::Mouse(s) | Self::Gamepad(s) => s,
        };
        if raw.trim().is_empty() || raw.contains('\0') {
            return Err(MenuError::new("input code identifier must be non-empty"));
        }
        Ok(())
    }

    /// Deterministic compact display label for numeric layout measurement.
    pub fn display_label(&self) -> String {
        match self {
            Self::Key(s) => s.clone(),
            Self::Mouse(s) => format!("Mouse {s}"),
            Self::Gamepad(s) => format!("Pad {s}"),
        }
    }
}

impl fmt::Display for InputCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_label())
    }
}

/// Static specification for one rebindable action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindingActionSpec {
    pub id: String,
    pub label_key: String,
    #[serde(default)]
    pub menu_command: Option<MenuCommand>,
    #[serde(default)]
    pub required_to_leave: bool,
    pub defaults: Vec<InputCode>,
}

impl BindingActionSpec {
    /// Returns `true` if leaving a menu page requires this action to remain bound and unambiguous.
    pub fn is_required_to_leave(&self) -> bool {
        self.required_to_leave || self.menu_command.is_some_and(MenuCommand::is_required_to_leave)
    }
}

/// Two or more actions currently bound to the exact same physical input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingConflict {
    pub input: InputCode,
    pub actions: Vec<String>,
}

/// Reason a user cannot leave the controls page in its current binding state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeaveBlocker {
    /// A required-to-leave action (such as `Back` or `Accept`) currently has zero bindings.
    UnboundRequiredAction { action_id: String, command: Option<MenuCommand> },
    /// A required-to-leave action shares a physical input with another menu navigation command.
    ConflictingRequiredCommand { input: InputCode, actions: Vec<String> },
}

/// Policy used when assigning an input that is already bound to another action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebindPolicy {
    /// Keep the input on both actions and surface the conflict for the user to inspect/resolve.
    KeepBothAndSurfaceConflict,
    /// Remove the input from conflicting actions unless doing so would unbind a required-to-leave action.
    UnbindConflicting,
    /// Swap the binding with a conflicting action if that leaves all required actions bound.
    SwapWithConflicting,
}

/// Result returned when a rebind succeeds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RebindOutcome {
    pub action_id: String,
    pub bound: InputCode,
    pub conflicts: Vec<BindingConflict>,
    pub leave_blockers: Vec<LeaveBlocker>,
}

/// Error returned when a binding edit is rejected to protect navigation invariants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RebindError {
    UnknownAction(String),
    InvalidInput(String),
    RequiredActionWouldBeUnbound { action_id: String },
}

impl fmt::Display for RebindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAction(id) => write!(f, "unknown bindable action '{id}'"),
            Self::InvalidInput(msg) => write!(f, "invalid input code: {msg}"),
            Self::RequiredActionWouldBeUnbound { action_id } => {
                write!(f, "cannot remove the last binding for required action '{action_id}'")
            }
        }
    }
}

impl std::error::Error for RebindError {}

/// On-disk definition file for default key/gamepad bindings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindingSchemaFile {
    pub version: u32,
    pub actions: Vec<BindingActionSpec>,
}

/// Serialized user override file for bindings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct BindingOverridesWire {
    version: u32,
    bindings: BTreeMap<String, Vec<InputCode>>,
}

/// Runtime key/gamepad binding table with schema defaults, conflict queries, and leave-page safety.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyBindings {
    version: u32,
    order: Vec<String>,
    specs: BTreeMap<String, BindingActionSpec>,
    current: BTreeMap<String, Vec<InputCode>>,
}

impl KeyBindings {
    /// Parses and validates a complete binding definition RON file.
    pub fn from_ron(text: &str) -> Result<Self, MenuError> {
        let file: BindingSchemaFile = parse_ron_strict(text)?;
        Self::from_schema(file)
    }

    /// Builds and validates a [`KeyBindings`] table from a parsed schema file.
    pub fn from_schema(file: BindingSchemaFile) -> Result<Self, MenuError> {
        if file.version == 0 {
            return Err(MenuError::new("binding schema version must be >= 1"));
        }
        let mut order = Vec::with_capacity(file.actions.len());
        let mut specs = BTreeMap::new();
        let mut current = BTreeMap::new();
        let mut has_accept = false;
        let mut has_back = false;

        for spec in file.actions {
            if spec.id.trim().is_empty() || spec.id.contains('\0') {
                return Err(MenuError::new("binding action id must be non-empty"));
            }
            if spec.label_key.trim().is_empty() || spec.label_key.contains('\0') {
                return Err(MenuError::new(format!("binding action '{}' has an empty label_key", spec.id)));
            }
            if specs.contains_key(&spec.id) {
                return Err(MenuError::new(format!("duplicate binding action id '{}'", spec.id)));
            }
            let mut deduped = Vec::new();
            let mut seen_inputs = BTreeSet::new();
            for input in &spec.defaults {
                input.validate()?;
                if seen_inputs.insert(input.clone()) {
                    deduped.push(input.clone());
                }
            }
            if spec.is_required_to_leave() && deduped.is_empty() {
                return Err(MenuError::new(format!(
                    "required-to-leave action '{}' must define at least one default binding",
                    spec.id
                )));
            }
            if spec.menu_command == Some(MenuCommand::Accept) {
                has_accept = true;
                if !spec.required_to_leave {
                    return Err(MenuError::new(format!(
                        "action '{}' mapped to MenuCommand::Accept must set required_to_leave: true",
                        spec.id
                    )));
                }
            }
            if spec.menu_command == Some(MenuCommand::Back) {
                has_back = true;
                if !spec.required_to_leave {
                    return Err(MenuError::new(format!(
                        "action '{}' mapped to MenuCommand::Back must set required_to_leave: true",
                        spec.id
                    )));
                }
            }

            let mut normalized_spec = spec;
            normalized_spec.defaults = deduped.clone();
            order.push(normalized_spec.id.clone());
            current.insert(normalized_spec.id.clone(), deduped);
            specs.insert(normalized_spec.id.clone(), normalized_spec);
        }

        if !has_accept || !has_back {
            return Err(MenuError::new(
                "binding schema must define actions mapped to both MenuCommand::Accept and MenuCommand::Back",
            ));
        }

        let table = Self { version: file.version, order, specs, current };
        let default_conflicts = table.conflicts();
        if !default_conflicts.is_empty() {
            let first = &default_conflicts[0];
            return Err(MenuError::new(format!(
                "default bindings contain a conflict on {} between {}",
                first.input,
                first.actions.join(", ")
            )));
        }
        Ok(table)
    }

    /// Returns action specs in deterministic declaration order.
    pub fn action_ids(&self) -> &[String] {
        &self.order
    }

    /// Looks up an action spec by ID.
    pub fn spec(&self, action_id: &str) -> Option<&BindingActionSpec> {
        self.specs.get(action_id)
    }

    /// Returns all specs map.
    pub fn specs(&self) -> &BTreeMap<String, BindingActionSpec> {
        &self.specs
    }

    /// Returns the currently active input codes for `action_id`.
    pub fn bindings_for(&self, action_id: &str) -> Option<&[InputCode]> {
        self.current.get(action_id).map(Vec::as_slice)
    }

    /// Formats the active bindings of an action as a readable string (e.g., `"Escape / Pad East"`).
    pub fn format_bindings(&self, action_id: &str, unbound_label: &str) -> String {
        match self.current.get(action_id) {
            Some(list) if !list.is_empty() => list.iter().map(InputCode::display_label).collect::<Vec<_>>().join(" / "),
            _ => unbound_label.to_owned(),
        }
    }

    /// Resolves a physical [`InputCode`] to all [`MenuCommand`]s currently bound to it.
    pub fn resolve_menu_commands(&self, input: &InputCode) -> Vec<MenuCommand> {
        let mut cmds = Vec::new();
        for id in &self.order {
            let Some(spec) = self.specs.get(id) else { continue };
            let Some(cmd) = spec.menu_command else { continue };
            if self.current.get(id).is_some_and(|list| list.contains(input)) && !cmds.contains(&cmd) {
                cmds.push(cmd);
            }
        }
        cmds
    }

    /// Rebinds `action_id` at slot index `slot` (0 = primary, 1 = secondary, ...) to `new_input`.
    pub fn rebind(
        &mut self,
        action_id: &str,
        slot: usize,
        new_input: InputCode,
        policy: RebindPolicy,
    ) -> Result<RebindOutcome, RebindError> {
        if let Err(err) = new_input.validate() {
            return Err(RebindError::InvalidInput(err.message));
        }
        if !self.specs.contains_key(action_id) {
            return Err(RebindError::UnknownAction(action_id.to_owned()));
        }

        let old_slot_input = self.current.get(action_id).and_then(|list| list.get(slot)).cloned();

        // Find other actions currently holding `new_input`.
        let conflicting_others: Vec<String> = self
            .order
            .iter()
            .filter(|id| id.as_str() != action_id)
            .filter(|id| self.current.get(*id).is_some_and(|list| list.contains(&new_input)))
            .cloned()
            .collect();

        match policy {
            RebindPolicy::KeepBothAndSurfaceConflict => {}
            RebindPolicy::UnbindConflicting => {
                // Pre-check: never leave any required-to-leave action with zero bindings.
                for other_id in &conflicting_others {
                    let is_req = self.specs.get(other_id).is_some_and(BindingActionSpec::is_required_to_leave);
                    let remaining = self
                        .current
                        .get(other_id)
                        .map(|list| list.iter().filter(|c| **c != new_input).count())
                        .unwrap_or(0);
                    if is_req && remaining == 0 {
                        return Err(RebindError::RequiredActionWouldBeUnbound { action_id: other_id.clone() });
                    }
                }
                for other_id in &conflicting_others {
                    if let Some(list) = self.current.get_mut(other_id) {
                        list.retain(|c| *c != new_input);
                    }
                }
            }
            RebindPolicy::SwapWithConflicting => {
                // Pre-check: if old_slot_input is None, swapping acts like unbinding the other action.
                if old_slot_input.is_none() {
                    for other_id in &conflicting_others {
                        let is_req = self.specs.get(other_id).is_some_and(BindingActionSpec::is_required_to_leave);
                        let remaining = self
                            .current
                            .get(other_id)
                            .map(|list| list.iter().filter(|c| **c != new_input).count())
                            .unwrap_or(0);
                        if is_req && remaining == 0 {
                            return Err(RebindError::RequiredActionWouldBeUnbound { action_id: other_id.clone() });
                        }
                    }
                }
                for other_id in &conflicting_others {
                    if let Some(list) = self.current.get_mut(other_id) {
                        for code in list.iter_mut() {
                            if *code == new_input
                                && let Some(ref replacement) = old_slot_input
                            {
                                *code = replacement.clone();
                            }
                        }
                        if old_slot_input.is_none() {
                            list.retain(|c| *c != new_input);
                        }
                        dedup_preserve_order(list);
                    }
                }
            }
        }

        if let Some(list) = self.current.get_mut(action_id) {
            if slot < list.len() {
                list[slot] = new_input.clone();
            } else {
                list.push(new_input.clone());
            }
            dedup_preserve_order(list);
        }

        let conflicts = self.conflicts();
        let leave_blockers = self.can_leave_page().err().unwrap_or_default();
        Ok(RebindOutcome { action_id: action_id.to_owned(), bound: new_input, conflicts, leave_blockers })
    }

    /// Removes one physical input from `action_id`, refusing if it is the last binding of a required-to-leave action.
    pub fn unbind(&mut self, action_id: &str, input: &InputCode) -> Result<(), RebindError> {
        let Some(spec) = self.specs.get(action_id) else {
            return Err(RebindError::UnknownAction(action_id.to_owned()));
        };
        let is_req = spec.is_required_to_leave();
        let list = self.current.get_mut(action_id).ok_or_else(|| RebindError::UnknownAction(action_id.to_owned()))?;
        let remaining = list.iter().filter(|c| *c != input).count();
        if is_req && remaining == 0 {
            return Err(RebindError::RequiredActionWouldBeUnbound { action_id: action_id.to_owned() });
        }
        list.retain(|c| c != input);
        Ok(())
    }

    /// Clears all bindings of `action_id`, refusing if `action_id` is required to leave a page.
    pub fn clear_action(&mut self, action_id: &str) -> Result<(), RebindError> {
        let Some(spec) = self.specs.get(action_id) else {
            return Err(RebindError::UnknownAction(action_id.to_owned()));
        };
        if spec.is_required_to_leave() {
            return Err(RebindError::RequiredActionWouldBeUnbound { action_id: action_id.to_owned() });
        }
        if let Some(list) = self.current.get_mut(action_id) {
            list.clear();
        }
        Ok(())
    }

    /// Returns every physical input currently bound to two or more actions, sorted deterministically.
    pub fn conflicts(&self) -> Vec<BindingConflict> {
        let mut by_input: BTreeMap<InputCode, Vec<String>> = BTreeMap::new();
        for id in &self.order {
            if let Some(list) = self.current.get(id) {
                for code in list {
                    by_input.entry(code.clone()).or_default().push(id.clone());
                }
            }
        }
        by_input
            .into_iter()
            .filter(|(_, actions)| actions.len() > 1)
            .map(|(input, actions)| BindingConflict { input, actions })
            .collect()
    }

    /// Returns all active conflicts involving `action_id`.
    pub fn conflicts_for_action(&self, action_id: &str) -> Vec<BindingConflict> {
        self.conflicts().into_iter().filter(|c| c.actions.iter().any(|a| a == action_id)).collect()
    }

    /// Checks whether the user may safely leave the controls page.
    ///
    /// Leaving is blocked if:
    /// 1. Any `required_to_leave` action (including `MenuCommand::Back` and `MenuCommand::Accept`)
    ///    has zero active bindings, OR
    /// 2. Any `required_to_leave` action shares a physical input with another menu navigation command,
    ///    making leaving or confirming ambiguous.
    pub fn can_leave_page(&self) -> Result<(), Vec<LeaveBlocker>> {
        let mut blockers = Vec::new();

        for id in &self.order {
            let Some(spec) = self.specs.get(id) else { continue };
            if spec.is_required_to_leave() {
                let bound_count = self.current.get(id).map(Vec::len).unwrap_or(0);
                if bound_count == 0 {
                    blockers.push(LeaveBlocker::UnboundRequiredAction {
                        action_id: id.clone(),
                        command: spec.menu_command,
                    });
                }
            }
        }

        for conflict in self.conflicts() {
            let has_required = conflict
                .actions
                .iter()
                .any(|id| self.specs.get(id).is_some_and(BindingActionSpec::is_required_to_leave));
            let menu_cmd_count =
                conflict.actions.iter().filter(|id| self.specs.get(*id).and_then(|s| s.menu_command).is_some()).count();
            if has_required && menu_cmd_count >= 2 {
                blockers.push(LeaveBlocker::ConflictingRequiredCommand {
                    input: conflict.input,
                    actions: conflict.actions,
                });
            }
        }

        if blockers.is_empty() { Ok(()) } else { Err(blockers) }
    }

    /// One-button reset: restores every action to its schema default bindings.
    pub fn restore_defaults(&mut self) {
        for (id, spec) in &self.specs {
            self.current.insert(id.clone(), spec.defaults.clone());
        }
    }

    /// Returns `true` if every action currently matches its default bindings.
    pub fn is_all_defaults(&self) -> bool {
        self.specs.iter().all(|(id, spec)| self.current.get(id) == Some(&spec.defaults))
    }

    /// Serializes current bindings as a deterministic RON override document.
    pub fn save_overrides_to_ron(&self) -> Result<String, MenuError> {
        let wire = BindingOverridesWire { version: self.version, bindings: self.current.clone() };
        to_ron_pretty(&wire)
    }

    /// Loads saved binding overrides from RON, falling back per-action to defaults with warnings
    /// whenever an entry is damaged, unknown, or would leave a required-to-leave action unbound.
    pub fn load_overrides_from_ron(&mut self, text: &str) -> Vec<MenuWarning> {
        self.restore_defaults();
        let mut warnings = Vec::new();

        let root = match parse_ron_value(text) {
            Ok(v) => v,
            Err(err) => {
                warnings.push(MenuWarning::new(
                    WarningKind::SyntaxFallback,
                    None,
                    format!("could not parse bindings RON ({err}); falling back to default bindings"),
                ));
                return warnings;
            }
        };

        let ron::Value::Map(root_map) = root else {
            warnings.push(MenuWarning::new(
                WarningKind::SyntaxFallback,
                None,
                "bindings file root must be a struct/map; falling back to default bindings",
            ));
            return warnings;
        };

        let mut raw_bindings: Option<&ron::Map> = None;
        for (k, v) in root_map.iter() {
            let ron::Value::String(field) = k else { continue };
            match field.as_str() {
                "version" => {
                    if let ron::Value::Number(_) = v {
                        if v.clone().into_rust::<i64>().ok() != Some(i64::from(self.version)) {
                            warnings.push(MenuWarning::new(
                                WarningKind::VersionMismatch,
                                Some("version".to_owned()),
                                format!("bindings file version mismatch; expected {}", self.version),
                            ));
                        }
                    } else {
                        warnings.push(MenuWarning::new(
                            WarningKind::InvalidType,
                            Some("version".to_owned()),
                            "bindings 'version' must be an integer",
                        ));
                    }
                }
                "bindings" => match v {
                    ron::Value::Map(m) => raw_bindings = Some(m),
                    _ => warnings.push(MenuWarning::new(
                        WarningKind::InvalidType,
                        Some("bindings".to_owned()),
                        "bindings field must be a map; keeping default bindings",
                    )),
                },
                other => warnings.push(MenuWarning::new(
                    WarningKind::UnknownKey,
                    Some(other.to_owned()),
                    format!("unknown top-level field '{other}' in bindings file ignored"),
                )),
            }
        }

        let Some(bindings_map) = raw_bindings else {
            warnings.push(MenuWarning::new(
                WarningKind::MissingKey,
                Some("bindings".to_owned()),
                "missing 'bindings' map; using default bindings",
            ));
            return warnings;
        };

        for (raw_key, raw_val) in bindings_map.iter() {
            let ron::Value::String(action_id) = raw_key else {
                warnings.push(MenuWarning::new(
                    WarningKind::UnknownKey,
                    None,
                    "ignoring non-string action key in bindings file",
                ));
                continue;
            };
            let Some(spec) = self.specs.get(action_id).cloned() else {
                warnings.push(MenuWarning::new(
                    WarningKind::UnknownKey,
                    Some(action_id.clone()),
                    format!("unknown binding action '{action_id}' ignored"),
                ));
                continue;
            };

            let parsed: Result<Vec<InputCode>, _> = raw_val.clone().into_rust();
            match parsed {
                Ok(mut codes) => {
                    let mut invalid = false;
                    for code in &codes {
                        if code.validate().is_err() {
                            invalid = true;
                            break;
                        }
                    }
                    dedup_preserve_order(&mut codes);
                    if invalid {
                        warnings.push(MenuWarning::new(
                            WarningKind::InvalidBinding,
                            Some(action_id.clone()),
                            format!("action '{action_id}' contains an empty/invalid input code; restoring default"),
                        ));
                    } else if spec.is_required_to_leave() && codes.is_empty() {
                        warnings.push(MenuWarning::new(
                            WarningKind::InvalidBinding,
                            Some(action_id.clone()),
                            format!("required-to-leave action '{action_id}' cannot be empty; restoring default"),
                        ));
                    } else {
                        self.current.insert(action_id.clone(), codes);
                    }
                }
                Err(_) => {
                    warnings.push(MenuWarning::new(
                        WarningKind::InvalidType,
                        Some(action_id.clone()),
                        format!("invalid binding list for action '{action_id}'; restoring default"),
                    ));
                }
            }
        }

        if let Err(blockers) = self.can_leave_page() {
            warnings.push(MenuWarning::new(
                WarningKind::InvalidBinding,
                None,
                format!(
                    "loaded bindings had {} navigation safety blocker(s); restoring default bindings",
                    blockers.len()
                ),
            ));
            self.restore_defaults();
        }

        warnings
    }
}

fn dedup_preserve_order(list: &mut Vec<InputCode>) {
    let mut seen = BTreeSet::new();
    list.retain(|item| seen.insert(item.clone()));
}
