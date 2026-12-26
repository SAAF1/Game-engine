//! Key-based text lookup so adding a language is just adding one RON file.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{MenuError, MenuWarning, WarningKind, parse_ron_strict, to_ron_pretty};

/// Result of auditing a [`LocaleTable`] against a set of required text keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocaleAudit {
    /// Required keys that were absent from the locale table, sorted deterministically.
    pub missing: Vec<String>,
    /// Keys present in the locale table that were not in the required set, sorted deterministically.
    pub unused: Vec<String>,
}

impl LocaleAudit {
    /// Returns `true` when every required key has a translation.
    pub fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }
}

/// Validated translation table mapping symbolic text keys to display strings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocaleTable {
    pub language: String,
    pub entries: BTreeMap<String, String>,
}

impl LocaleTable {
    /// Loads and validates a locale table from RON text.
    pub fn from_ron(text: &str) -> Result<Self, MenuError> {
        let table: Self = parse_ron_strict(text)?;
        table.validate()?;
        Ok(table)
    }

    /// Serializes this locale table to deterministic pretty RON text.
    pub fn to_ron(&self) -> Result<String, MenuError> {
        self.validate()?;
        to_ron_pretty(self)
    }

    /// Validates that the language tag, keys, and strings are non-empty and free of NUL bytes.
    pub fn validate(&self) -> Result<(), MenuError> {
        if self.language.trim().is_empty() || self.language.contains('\0') {
            return Err(MenuError::new("locale language tag must be non-empty and valid"));
        }
        if self.entries.is_empty() {
            return Err(MenuError::new(format!("locale '{}' contains no entries", self.language)));
        }
        for (key, value) in &self.entries {
            if key.trim().is_empty() || key.contains('\0') {
                return Err(MenuError::new(format!("locale '{}' contains an empty or invalid key", self.language)));
            }
            if value.trim().is_empty() || value.contains('\0') {
                return Err(MenuError::new(format!(
                    "locale '{}' has empty or invalid text for key '{key}'",
                    self.language
                )));
            }
        }
        Ok(())
    }

    /// Looks up a localized string by exact key name.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Resolves a key to its localized text, returning a visible placeholder if missing.
    pub fn resolve(&self, key: &str) -> String {
        match self.entries.get(key) {
            Some(text) => text.clone(),
            None => format!("[missing:{key}]"),
        }
    }

    /// Resolves a key and emits a [`MenuWarning`] if the key is missing.
    pub fn resolve_or_warn(&self, key: &str) -> (String, Option<MenuWarning>) {
        match self.entries.get(key) {
            Some(text) => (text.clone(), None),
            None => (
                format!("[missing:{key}]"),
                Some(MenuWarning::new(
                    WarningKind::MissingLocaleKey,
                    Some(key.to_owned()),
                    format!("missing text key '{key}' in locale '{}'", self.language),
                )),
            ),
        }
    }

    /// Returns a sorted, deduplicated list of keys in `required_keys` missing from this table.
    pub fn find_missing_keys<'a>(&self, required_keys: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut missing = BTreeSet::new();
        for key in required_keys {
            if !self.entries.contains_key(key) {
                missing.insert(key.to_owned());
            }
        }
        missing.into_iter().collect()
    }

    /// Audits this table against a required set of keys, reporting both missing and unused keys.
    pub fn audit<'a>(&self, required_keys: impl IntoIterator<Item = &'a str>) -> LocaleAudit {
        let required: BTreeSet<String> = required_keys.into_iter().map(str::to_owned).collect();
        let missing = required.iter().filter(|k| !self.entries.contains_key(*k)).cloned().collect();
        let unused = self.entries.keys().filter(|k| !required.contains(*k)).cloned().collect();
        LocaleAudit { missing, unused }
    }
}
