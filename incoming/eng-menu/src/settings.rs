//! Schema-driven typed settings with limits, RON persistence, and per-key fallback warnings.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{MenuError, MenuWarning, WarningKind, parse_ron_strict, parse_ron_value, to_ron_pretty};
use crate::locale::LocaleTable;

/// Current on-disk format version for serialized settings files.
pub const SETTINGS_FORMAT_VERSION: u32 = 1;

/// One selectable option in a [`SettingKind::Choice`] setting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceOption {
    pub id: String,
    pub label_key: String,
}

/// Type, default value, and legal limits of a single setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SettingKind {
    Bool {
        default: bool,
    },
    Int {
        default: i64,
        min: i64,
        max: i64,
        step: i64,
        #[serde(default)]
        unit_suffix: Option<String>,
    },
    Float {
        default: f64,
        min: f64,
        max: f64,
        step: f64,
        #[serde(default)]
        decimals: u8,
        #[serde(default)]
        unit_suffix: Option<String>,
    },
    Choice {
        default: String,
        options: Vec<ChoiceOption>,
    },
}

/// Complete schema entry for one typed setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSpec {
    pub id: String,
    pub label_key: String,
    pub kind: SettingKind,
}

impl SettingSpec {
    /// Returns the schema-defined default value for this setting.
    pub fn default_value(&self) -> SettingValue {
        match &self.kind {
            SettingKind::Bool { default } => SettingValue::Bool(*default),
            SettingKind::Int { default, .. } => SettingValue::Int(*default),
            SettingKind::Float { default, .. } => SettingValue::Float(*default),
            SettingKind::Choice { default, .. } => SettingValue::Choice(default.clone()),
        }
    }

    /// Validates this setting's identifier, label key, default value, and bounds.
    pub fn validate(&self) -> Result<(), MenuError> {
        if self.id.trim().is_empty() || self.id.contains('\0') {
            return Err(MenuError::new("setting id must be non-empty"));
        }
        if self.label_key.trim().is_empty() || self.label_key.contains('\0') {
            return Err(MenuError::new(format!("setting '{}' has an empty label_key", self.id)));
        }
        match &self.kind {
            SettingKind::Bool { .. } => Ok(()),
            SettingKind::Int { default, min, max, step, .. } => {
                if min > max {
                    return Err(MenuError::new(format!("setting '{}' has min ({min}) > max ({max})", self.id)));
                }
                if *step <= 0 {
                    return Err(MenuError::new(format!("setting '{}' must have step > 0 (got {step})", self.id)));
                }
                if default < min || default > max {
                    return Err(MenuError::new(format!(
                        "setting '{}' default ({default}) is outside [{min}, {max}]",
                        self.id
                    )));
                }
                Ok(())
            }
            SettingKind::Float { default, min, max, step, decimals, .. } => {
                if !min.is_finite() || !max.is_finite() || !default.is_finite() || !step.is_finite() {
                    return Err(MenuError::new(format!(
                        "setting '{}' contains non-finite float bounds or default",
                        self.id
                    )));
                }
                if min > max {
                    return Err(MenuError::new(format!("setting '{}' has min ({min}) > max ({max})", self.id)));
                }
                if *step <= 0.0 {
                    return Err(MenuError::new(format!("setting '{}' must have step > 0.0 (got {step})", self.id)));
                }
                if default < min || default > max {
                    return Err(MenuError::new(format!(
                        "setting '{}' default ({default}) is outside [{min}, {max}]",
                        self.id
                    )));
                }
                if *decimals > 6 {
                    return Err(MenuError::new(format!(
                        "setting '{}' decimals ({decimals}) exceeds maximum of 6",
                        self.id
                    )));
                }
                Ok(())
            }
            SettingKind::Choice { default, options } => {
                if options.is_empty() {
                    return Err(MenuError::new(format!("choice setting '{}' must have at least one option", self.id)));
                }
                let mut seen = BTreeSet::new();
                for opt in options {
                    if opt.id.trim().is_empty() || opt.id.contains('\0') {
                        return Err(MenuError::new(format!("choice setting '{}' has an empty option id", self.id)));
                    }
                    if opt.label_key.trim().is_empty() || opt.label_key.contains('\0') {
                        return Err(MenuError::new(format!(
                            "choice setting '{}' option '{}' has an empty label_key",
                            self.id, opt.id
                        )));
                    }
                    if !seen.insert(opt.id.as_str()) {
                        return Err(MenuError::new(format!(
                            "choice setting '{}' has duplicate option id '{}'",
                            self.id, opt.id
                        )));
                    }
                }
                if !seen.contains(default.as_str()) {
                    return Err(MenuError::new(format!(
                        "choice setting '{}' default '{}' is not in options",
                        self.id, default
                    )));
                }
                Ok(())
            }
        }
    }

    /// Validates a candidate value against this spec's type and limits.
    pub fn validate_value(&self, value: &SettingValue) -> Result<(), MenuError> {
        match (&self.kind, value) {
            (SettingKind::Bool { .. }, SettingValue::Bool(_)) => Ok(()),
            (SettingKind::Int { min, max, .. }, SettingValue::Int(v)) => {
                if v < min || v > max {
                    Err(MenuError::new(format!("setting '{}' value {v} is outside [{min}, {max}]", self.id)))
                } else {
                    Ok(())
                }
            }
            (SettingKind::Float { min, max, .. }, SettingValue::Float(v)) => {
                if !v.is_finite() {
                    Err(MenuError::new(format!("setting '{}' value {v} is not finite", self.id)))
                } else if v < min || v > max {
                    Err(MenuError::new(format!("setting '{}' value {v} is outside [{min}, {max}]", self.id)))
                } else {
                    Ok(())
                }
            }
            (SettingKind::Choice { options, .. }, SettingValue::Choice(choice_id)) => {
                if options.iter().any(|o| o.id == *choice_id) {
                    Ok(())
                } else {
                    Err(MenuError::new(format!("setting '{}' has unknown choice '{choice_id}'", self.id)))
                }
            }
            _ => Err(MenuError::new(format!("setting '{}' received value of mismatched type", self.id))),
        }
    }
}

/// Validated collection of all setting specifications, loaded from RON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsSchema {
    pub version: u32,
    pub settings: Vec<SettingSpec>,
}

impl SettingsSchema {
    /// Parses and validates a [`SettingsSchema`] from RON text.
    pub fn from_ron(text: &str) -> Result<Self, MenuError> {
        let schema: Self = parse_ron_strict(text)?;
        schema.validate()?;
        Ok(schema)
    }

    /// Validates schema version, uniqueness of setting IDs, and all setting specs.
    pub fn validate(&self) -> Result<(), MenuError> {
        if self.version == 0 {
            return Err(MenuError::new("settings schema version must be >= 1"));
        }
        let mut seen = BTreeSet::new();
        for spec in &self.settings {
            spec.validate()?;
            if !seen.insert(spec.id.as_str()) {
                return Err(MenuError::new(format!("duplicate setting id '{}' in schema", spec.id)));
            }
        }
        Ok(())
    }

    /// Looks up a setting specification by ID.
    pub fn spec(&self, id: &str) -> Option<&SettingSpec> {
        self.settings.iter().find(|s| s.id == id)
    }
}

/// Runtime typed value for a setting.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Choice(String),
}

impl SettingValue {
    /// Formats this value for display using the setting's formatting rules and locale table.
    pub fn format_display(&self, spec: &SettingSpec, locale: &LocaleTable) -> String {
        match (self, &spec.kind) {
            (Self::Bool(b), _) => {
                if *b {
                    locale.resolve("ui.on")
                } else {
                    locale.resolve("ui.off")
                }
            }
            (Self::Int(v), SettingKind::Int { unit_suffix, .. }) => match unit_suffix {
                Some(suffix) => format!("{v}{suffix}"),
                None => format!("{v}"),
            },
            (Self::Float(v), SettingKind::Float { decimals, unit_suffix, .. }) => {
                let prec = usize::from(*decimals);
                match unit_suffix {
                    Some(suffix) => format!("{v:.prec$}{suffix}"),
                    None => format!("{v:.prec$}"),
                }
            }
            (Self::Choice(id), SettingKind::Choice { options, .. }) => match options.iter().find(|o| o.id == *id) {
                Some(opt) => locale.resolve(&opt.label_key),
                None => id.clone(),
            },
            _ => format!("{self}"),
        }
    }
}

impl fmt::Display for SettingValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(b) => write!(f, "{b}"),
            Self::Int(v) => write!(f, "{v}"),
            Self::Float(v) => write!(f, "{v}"),
            Self::Choice(s) => write!(f, "{s}"),
        }
    }
}

/// Wire representation for human-readable untagged RON settings values.
#[derive(Serialize)]
#[serde(untagged)]
enum WireSettingValue<'a> {
    Bool(bool),
    Int(i64),
    Float(f64),
    Choice(&'a str),
}

#[derive(Serialize)]
struct WireSettingsFile<'a> {
    version: u32,
    values: BTreeMap<&'a str, WireSettingValue<'a>>,
}

/// Validated runtime store of setting values backed by deterministic `BTreeMap` storage.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsStore {
    pub version: u32,
    values: BTreeMap<String, SettingValue>,
}

impl SettingsStore {
    /// Builds a store populated with every default value from `schema`.
    pub fn defaults(schema: &SettingsSchema) -> Self {
        let mut values = BTreeMap::new();
        for spec in &schema.settings {
            values.insert(spec.id.clone(), spec.default_value());
        }
        Self { version: schema.version, values }
    }

    /// Loads settings from RON text, falling back cleanly to defaults for any unknown,
    /// missing, wrong-type, or out-of-range values while collecting human-readable warnings.
    ///
    /// Never panics on damaged or hostile input.
    pub fn load_from_ron(text: &str, schema: &SettingsSchema) -> (Self, Vec<MenuWarning>) {
        let mut store = Self::defaults(schema);
        let mut warnings = Vec::new();

        let root = match parse_ron_value(text) {
            Ok(v) => v,
            Err(err) => {
                warnings.push(MenuWarning::new(
                    WarningKind::SyntaxFallback,
                    None,
                    format!("could not parse settings RON ({err}); falling back to all defaults"),
                ));
                return (store, warnings);
            }
        };

        let root_map = match root {
            ron::Value::Map(map) => map,
            other => {
                warnings.push(MenuWarning::new(
                    WarningKind::SyntaxFallback,
                    None,
                    format!(
                        "settings root must be a struct/map, found {}; falling back to all defaults",
                        ron_value_kind(&other)
                    ),
                ));
                return (store, warnings);
            }
        };

        let mut raw_values_map: Option<&ron::Map> = None;
        let mut saw_version = false;

        for (k, v) in root_map.iter() {
            let Some(field_name) = ron_key_str(k) else {
                warnings.push(MenuWarning::new(
                    WarningKind::UnknownKey,
                    None,
                    "ignoring non-string top-level key in settings file",
                ));
                continue;
            };
            match field_name {
                "version" => {
                    saw_version = true;
                    match ron_value_as_i64(v) {
                        Some(ver) if ver == i64::from(schema.version) => {}
                        Some(ver) => {
                            warnings.push(MenuWarning::new(
                                WarningKind::VersionMismatch,
                                Some("version".to_owned()),
                                format!(
                                    "settings file version {ver} does not match expected {}; migrating known fields",
                                    schema.version
                                ),
                            ));
                        }
                        None => {
                            warnings.push(MenuWarning::new(
                                WarningKind::InvalidType,
                                Some("version".to_owned()),
                                format!("settings version must be an integer, found {}", ron_value_kind(v)),
                            ));
                        }
                    }
                }
                "values" => match v {
                    ron::Value::Map(m) => raw_values_map = Some(m),
                    other => {
                        warnings.push(MenuWarning::new(
                            WarningKind::InvalidType,
                            Some("values".to_owned()),
                            format!(
                                "settings 'values' field must be a map, found {}; falling back to defaults",
                                ron_value_kind(other)
                            ),
                        ));
                    }
                },
                unknown => {
                    warnings.push(MenuWarning::new(
                        WarningKind::UnknownKey,
                        Some(unknown.to_owned()),
                        format!("unknown top-level field '{unknown}' ignored"),
                    ));
                }
            }
        }

        if !saw_version {
            warnings.push(MenuWarning::new(
                WarningKind::MissingKey,
                Some("version".to_owned()),
                format!("settings file is missing 'version'; assuming version {}", schema.version),
            ));
        }

        let Some(values_map) = raw_values_map else {
            warnings.push(MenuWarning::new(
                WarningKind::MissingKey,
                Some("values".to_owned()),
                "settings file is missing 'values' map; using defaults for all settings",
            ));
            return (store, warnings);
        };

        let mut present_keys = BTreeSet::new();
        for (raw_key, raw_val) in values_map.iter() {
            let Some(key) = ron_key_str(raw_key) else {
                warnings.push(MenuWarning::new(
                    WarningKind::UnknownKey,
                    None,
                    "ignoring non-string key inside settings 'values' map",
                ));
                continue;
            };
            let Some(spec) = schema.spec(key) else {
                warnings.push(MenuWarning::new(
                    WarningKind::UnknownKey,
                    Some(key.to_owned()),
                    format!("unknown setting '{key}' ignored"),
                ));
                continue;
            };
            present_keys.insert(key.to_owned());
            match decode_setting_value(spec, raw_val) {
                Ok(parsed) => {
                    store.values.insert(key.to_owned(), parsed);
                }
                Err(warning) => {
                    store.values.insert(key.to_owned(), spec.default_value());
                    warnings.push(warning);
                }
            }
        }

        for spec in &schema.settings {
            if !present_keys.contains(&spec.id) {
                let def = spec.default_value();
                warnings.push(MenuWarning::new(
                    WarningKind::MissingKey,
                    Some(spec.id.clone()),
                    format!("setting '{}' missing from file; using default ({def})", spec.id),
                ));
            }
        }

        (store, warnings)
    }

    /// Serializes all settings to deterministic pretty RON text.
    pub fn save_to_ron(&self) -> Result<String, MenuError> {
        let mut wire_values = BTreeMap::new();
        for (k, v) in &self.values {
            let wv = match v {
                SettingValue::Bool(b) => WireSettingValue::Bool(*b),
                SettingValue::Int(i) => WireSettingValue::Int(*i),
                SettingValue::Float(f) => {
                    if !f.is_finite() {
                        return Err(MenuError::new(format!("cannot serialize non-finite float for setting '{k}'")));
                    }
                    WireSettingValue::Float(*f)
                }
                SettingValue::Choice(s) => WireSettingValue::Choice(s.as_str()),
            };
            wire_values.insert(k.as_str(), wv);
        }
        to_ron_pretty(&WireSettingsFile { version: self.version, values: wire_values })
    }

    /// Reads the current value of setting `id`.
    pub fn get(&self, id: &str) -> Option<&SettingValue> {
        self.values.get(id)
    }

    /// Returns all current values in deterministic key order.
    pub fn values(&self) -> &BTreeMap<String, SettingValue> {
        &self.values
    }

    /// Sets `id` to `value` after validating against `schema`.
    pub fn set(&mut self, id: &str, value: SettingValue, schema: &SettingsSchema) -> Result<(), MenuError> {
        let spec = schema.spec(id).ok_or_else(|| MenuError::new(format!("unknown setting '{id}'")))?;
        spec.validate_value(&value)?;
        self.values.insert(id.to_owned(), value);
        Ok(())
    }

    /// Steps a numeric slider, cycles a choice, or toggles a boolean by `delta_steps`.
    pub fn adjust(&mut self, id: &str, delta_steps: i32, schema: &SettingsSchema) -> Result<SettingValue, MenuError> {
        let spec = schema.spec(id).ok_or_else(|| MenuError::new(format!("unknown setting '{id}'")))?;
        let current = self.values.get(id).cloned().unwrap_or_else(|| spec.default_value());
        let next = match (&spec.kind, current) {
            (SettingKind::Bool { .. }, SettingValue::Bool(b)) => {
                if delta_steps == 0 {
                    SettingValue::Bool(b)
                } else {
                    SettingValue::Bool(!b)
                }
            }
            (SettingKind::Int { min, max, step, .. }, SettingValue::Int(v)) => {
                let delta = i128::from(*step) * i128::from(delta_steps);
                let sum = (i128::from(v) + delta).clamp(i128::from(*min), i128::from(*max));
                SettingValue::Int(sum as i64)
            }
            (SettingKind::Float { min, max, step, decimals, .. }, SettingValue::Float(v)) => {
                let raw = v + (*step) * f64::from(delta_steps);
                let snapped = snap_decimals(raw, *decimals).clamp(*min, *max);
                SettingValue::Float(snapped)
            }
            (SettingKind::Choice { options, .. }, SettingValue::Choice(cur)) => {
                let len = options.len() as isize;
                let idx = options.iter().position(|o| o.id == cur).unwrap_or(0) as isize;
                let next_idx = (idx + delta_steps as isize).rem_euclid(len) as usize;
                SettingValue::Choice(options[next_idx].id.clone())
            }
            _ => spec.default_value(),
        };
        spec.validate_value(&next)?;
        self.values.insert(id.to_owned(), next.clone());
        Ok(next)
    }

    /// Resets every setting back to its schema default.
    pub fn reset_all(&mut self, schema: &SettingsSchema) {
        *self = Self::defaults(schema);
    }

    /// Returns `true` if every setting in `schema` currently holds its default value.
    pub fn is_all_defaults(&self, schema: &SettingsSchema) -> bool {
        schema.settings.iter().all(|spec| self.values.get(&spec.id) == Some(&spec.default_value()))
    }
}

fn snap_decimals(value: f64, decimals: u8) -> f64 {
    let mut scale = 1.0_f64;
    for _ in 0..decimals {
        scale *= 10.0;
    }
    let scaled = value * scale;
    let rounded = if scaled >= 0.0 { (scaled + 0.5) as i64 as f64 } else { (scaled - 0.5) as i64 as f64 };
    rounded / scale
}

fn ron_key_str(val: &ron::Value) -> Option<&str> {
    match val {
        ron::Value::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn ron_value_kind(val: &ron::Value) -> &'static str {
    match val {
        ron::Value::Bool(_) => "bool",
        ron::Value::Char(_) => "char",
        ron::Value::Map(_) => "map",
        ron::Value::Number(_) => "number",
        ron::Value::Option(_) => "option",
        ron::Value::String(_) => "string",
        ron::Value::Bytes(_) => "bytes",
        ron::Value::Seq(_) => "sequence",
        ron::Value::Unit => "unit",
    }
}

fn ron_value_as_i64(val: &ron::Value) -> Option<i64> {
    match val {
        ron::Value::Number(_) => val.clone().into_rust::<i64>().ok(),
        _ => None,
    }
}

fn ron_value_as_f64(val: &ron::Value) -> Option<f64> {
    match val {
        ron::Value::Number(_) => val.clone().into_rust::<f64>().ok(),
        _ => None,
    }
}

fn decode_setting_value(spec: &SettingSpec, raw: &ron::Value) -> Result<SettingValue, MenuWarning> {
    let def = spec.default_value();
    match &spec.kind {
        SettingKind::Bool { .. } => match raw {
            ron::Value::Bool(b) => Ok(SettingValue::Bool(*b)),
            other => Err(MenuWarning::new(
                WarningKind::InvalidType,
                Some(spec.id.clone()),
                format!(
                    "setting '{}' expects bool, found {}; falling back to default ({def})",
                    spec.id,
                    ron_value_kind(other)
                ),
            )),
        },
        SettingKind::Int { min, max, .. } => match ron_value_as_i64(raw) {
            Some(v) if v >= *min && v <= *max => Ok(SettingValue::Int(v)),
            Some(v) => Err(MenuWarning::new(
                WarningKind::OutOfRange,
                Some(spec.id.clone()),
                format!("setting '{}' value {v} is outside [{min}, {max}]; falling back to default ({def})", spec.id),
            )),
            None => Err(MenuWarning::new(
                WarningKind::InvalidType,
                Some(spec.id.clone()),
                format!(
                    "setting '{}' expects integer in [{min}, {max}], found {}; falling back to default ({def})",
                    spec.id,
                    ron_value_kind(raw)
                ),
            )),
        },
        SettingKind::Float { min, max, .. } => match ron_value_as_f64(raw) {
            Some(v) if v.is_finite() && v >= *min && v <= *max => Ok(SettingValue::Float(v)),
            Some(v) if !v.is_finite() => Err(MenuWarning::new(
                WarningKind::OutOfRange,
                Some(spec.id.clone()),
                format!("setting '{}' value {v} is not finite; falling back to default ({def})", spec.id),
            )),
            Some(v) => Err(MenuWarning::new(
                WarningKind::OutOfRange,
                Some(spec.id.clone()),
                format!("setting '{}' value {v} is outside [{min}, {max}]; falling back to default ({def})", spec.id),
            )),
            None => Err(MenuWarning::new(
                WarningKind::InvalidType,
                Some(spec.id.clone()),
                format!(
                    "setting '{}' expects number in [{min}, {max}], found {}; falling back to default ({def})",
                    spec.id,
                    ron_value_kind(raw)
                ),
            )),
        },
        SettingKind::Choice { options, .. } => match raw {
            ron::Value::String(s) => {
                if options.iter().any(|o| o.id == *s) {
                    Ok(SettingValue::Choice(s.clone()))
                } else {
                    Err(MenuWarning::new(
                        WarningKind::InvalidChoice,
                        Some(spec.id.clone()),
                        format!("setting '{}' has unknown choice '{s}'; falling back to default ({def})", spec.id),
                    ))
                }
            }
            other => Err(MenuWarning::new(
                WarningKind::InvalidType,
                Some(spec.id.clone()),
                format!(
                    "setting '{}' expects choice string, found {}; falling back to default ({def})",
                    spec.id,
                    ron_value_kind(other)
                ),
            )),
        },
    }
}
