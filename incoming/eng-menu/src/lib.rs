//! Headless, data-driven menu pages, typed settings with limits, key rebinding,
//! key-based localization, and numeric layout verification.
//!
//! Pure Rust (`serde` and `ron` only): zero Bevy, zero OS dependencies, zero `unsafe`,
//! and zero game-specific terminology.

#![forbid(unsafe_code)]

mod bindings;
mod command;
mod error;
mod layout;
mod locale;
mod page;
mod runtime;
mod settings;
mod verify;

pub use bindings::{
    BindingActionSpec, BindingConflict, BindingSchemaFile, InputCode, KeyBindings, LeaveBlocker, RebindError,
    RebindOutcome, RebindPolicy,
};
pub use command::MenuCommand;
pub use error::{MAX_RON_BYTES, MAX_RON_DEPTH, MenuError, MenuWarning, WarningKind};
pub use layout::{
    LayoutStyle, LayoutViolation, PageLayout, PlacedControl, PlacedHeader, PlacedScrollbar, PlacedTab,
    ProportionalTextMeasurer, Rect, TextMeasurer, TextMetrics, Viewport, WrappedText, solve_page_layout,
    validate_layout, wrap_text,
};
pub use locale::{LocaleAudit, LocaleTable};
pub use page::{ButtonAction, ControlDef, ControlKind, ControlRow, MenuCatalog, PageDef};
pub use runtime::{MenuEffect, MenuMode, MenuRuntime, PageFrame, SaveSlotMeta, SaveSlotStore};
pub use settings::{
    ChoiceOption, SETTINGS_FORMAT_VERSION, SettingKind, SettingSpec, SettingValue, SettingsSchema, SettingsStore,
};
pub use verify::{NavigationReport, STANDARD_UI_KEYS, collect_required_locale_keys, verify_navigation};
