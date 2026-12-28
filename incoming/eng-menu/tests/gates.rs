//! Comprehensive gate tests and damaged-data negative tests for `eng-menu`.

use eng_menu::{
    BindingConflict, ButtonAction, ControlDef, ControlKind, ControlRow, InputCode, KeyBindings, LayoutStyle,
    LayoutViolation, LeaveBlocker, LocaleTable, MAX_RON_BYTES, MenuCatalog, MenuCommand, MenuEffect, MenuMode,
    MenuRuntime, PageDef, ProportionalTextMeasurer, RebindError, RebindPolicy, SettingValue, SettingsSchema,
    SettingsStore, TextMeasurer, TextMetrics, Viewport, WarningKind, collect_required_locale_keys, solve_page_layout,
    validate_layout, verify_navigation,
};

struct ExampleBundle {
    catalog: MenuCatalog,
    schema: SettingsSchema,
    settings: SettingsStore,
    bindings: KeyBindings,
    en: LocaleTable,
    de: LocaleTable,
}

const RAW_MAIN_MENU: &str = include_str!("../data/pages/main_menu.ron");
const RAW_PAUSE: &str = include_str!("../data/pages/pause.ron");
const RAW_GRAPHICS: &str = include_str!("../data/pages/graphics.ron");
const RAW_SOUND: &str = include_str!("../data/pages/sound.ron");
const RAW_CONTROLS: &str = include_str!("../data/pages/controls.ron");
const RAW_SAVE_LOAD: &str = include_str!("../data/pages/save_load.ron");
const RAW_SETTINGS_SCHEMA: &str = include_str!("../data/settings_schema.ron");
const RAW_SETTINGS_DEFAULT: &str = include_str!("../data/settings_default.ron");
const RAW_BINDINGS: &str = include_str!("../data/bindings.ron");
const RAW_LOCALE_EN: &str = include_str!("../data/locale_en.ron");
const RAW_LOCALE_DE: &str = include_str!("../data/locale_de.ron");

fn load_bundle() -> ExampleBundle {
    let pages = vec![
        PageDef::from_ron(RAW_MAIN_MENU).expect("main_menu.ron valid"),
        PageDef::from_ron(RAW_PAUSE).expect("pause.ron valid"),
        PageDef::from_ron(RAW_GRAPHICS).expect("graphics.ron valid"),
        PageDef::from_ron(RAW_SOUND).expect("sound.ron valid"),
        PageDef::from_ron(RAW_CONTROLS).expect("controls.ron valid"),
        PageDef::from_ron(RAW_SAVE_LOAD).expect("save_load.ron valid"),
    ];
    let catalog =
        MenuCatalog::from_pages(vec!["main_menu".to_owned(), "pause".to_owned()], pages).expect("catalog valid");
    let schema = SettingsSchema::from_ron(RAW_SETTINGS_SCHEMA).expect("settings schema valid");
    let (settings, warnings) = SettingsStore::load_from_ron(RAW_SETTINGS_DEFAULT, &schema);
    assert!(warnings.is_empty(), "default settings produced warnings: {warnings:?}");
    let bindings = KeyBindings::from_ron(RAW_BINDINGS).expect("bindings valid");
    let en = LocaleTable::from_ron(RAW_LOCALE_EN).expect("en locale valid");
    let de = LocaleTable::from_ron(RAW_LOCALE_DE).expect("de locale valid");
    catalog.validate_links(&schema, &bindings).expect("catalog links valid");
    ExampleBundle { catalog, schema, settings, bindings, en, de }
}

// ---------------------------------------------------------------------------
// Gate 1: Exhaustive 6-command walk + interactive behavior + negative tests
// ---------------------------------------------------------------------------

#[test]
fn gate_1_walk_all_example_pages_reaches_everything_with_zero_dead_ends() {
    let b = load_bundle();
    let report = verify_navigation(&b.catalog, &b.schema, &b.bindings).expect("walk succeeds");

    assert!(report.is_ok(), "navigation walk found issues: {report:?}");
    assert_eq!(report.visited_pages.len(), 6);
    for expected in ["main_menu", "pause", "graphics", "sound", "controls", "save_load"] {
        assert!(report.visited_pages.contains(expected), "missing page {expected}");
    }
    let total_controls: usize = report.visited_controls.values().map(std::collections::BTreeSet::len).sum();
    assert_eq!(total_controls, 56, "every single control across all 6 pages must be reached");
    assert!(report.dead_end_pages.is_empty());
    assert!(report.dead_end_controls.is_empty());
}

#[test]
fn gate_1_tabs_sliders_choices_and_save_slots_respond_to_commands() {
    let b = load_bundle();
    let mut rt = MenuRuntime::new("main_menu", b.catalog, b.schema, b.settings, b.bindings).expect("runtime");

    // Navigate main_menu -> graphics (row 3)
    for _ in 0..3 {
        rt.handle_command(MenuCommand::Down);
    }
    assert_eq!(rt.focused_control().id, "open_graphics");
    rt.handle_command(MenuCommand::Accept);
    assert_eq!(rt.current_page().id, "graphics");

    // Choice adjustment with Right/Left on display_mode
    assert_eq!(rt.settings().get("graphics.display_mode"), Some(&SettingValue::Choice("borderless".to_owned())));
    rt.handle_command(MenuCommand::Right);
    assert_eq!(rt.settings().get("graphics.display_mode"), Some(&SettingValue::Choice("fullscreen".to_owned())));
    rt.handle_command(MenuCommand::Left);
    assert_eq!(rt.settings().get("graphics.display_mode"), Some(&SettingValue::Choice("borderless".to_owned())));

    // NextPage / PrevPage tab cycling across settings group: graphics -> sound -> controls -> graphics
    rt.handle_command(MenuCommand::NextPage);
    assert_eq!(rt.current_page().id, "sound");
    rt.handle_command(MenuCommand::Right);
    assert_eq!(rt.settings().get("sound.master_volume"), Some(&SettingValue::Int(90)));

    rt.handle_command(MenuCommand::NextPage);
    assert_eq!(rt.current_page().id, "controls");
    rt.handle_command(MenuCommand::PrevPage);
    assert_eq!(rt.current_page().id, "sound");

    // Back returns to main_menu with remembered focus on open_graphics
    rt.handle_command(MenuCommand::Back);
    assert_eq!(rt.current_page().id, "main_menu");
    assert_eq!(rt.focused_control().id, "open_graphics");

    // Move Up to save_load (row 2), open it, use Right to reach Save and Delete on slot 1
    rt.handle_command(MenuCommand::Up);
    assert_eq!(rt.focused_control().id, "open_save_load");
    rt.handle_command(MenuCommand::Accept);
    assert_eq!(rt.current_page().id, "save_load");
    assert_eq!(rt.focused_control().id, "slot_1_load");

    rt.handle_command(MenuCommand::Right);
    assert_eq!(rt.focused_control().id, "slot_1_save");
    let save_eff = rt.handle_command(MenuCommand::Accept);
    assert_eq!(save_eff, vec![MenuEffect::SlotSaved { slot_id: "slot_1".to_owned(), revision: 1 }]);
    assert!(rt.save_slots().slot("slot_1").occupied);

    // Move Right to Delete (has confirmation modal), confirm it with Right + Accept
    rt.handle_command(MenuCommand::Right);
    assert_eq!(rt.focused_control().id, "slot_1_delete");
    let open_confirm = rt.handle_command(MenuCommand::Accept);
    assert!(matches!(open_confirm.as_slice(), [MenuEffect::ConfirmationOpened { .. }]));
    rt.handle_command(MenuCommand::Right); // focus Confirm
    let del_eff = rt.handle_command(MenuCommand::Accept);
    assert_eq!(del_eff, vec![MenuEffect::SlotDeleted { slot_id: "slot_1".to_owned(), was_occupied: true }]);
    assert!(!rt.save_slots().slot("slot_1").occupied);
}

#[test]
fn negative_gate_1_walk_catches_unreachable_page() {
    let b = load_bundle();
    let mut pages: Vec<PageDef> = b.catalog.pages().values().cloned().collect();
    pages.push(PageDef {
        id: "orphan_page".to_owned(),
        title_key: "page.main_menu.title".to_owned(),
        subtitle_key: None,
        tab_group: None,
        allow_back: true,
        require_valid_bindings_to_leave: false,
        rows: vec![ControlRow {
            controls: vec![ControlDef {
                id: "only_btn".to_owned(),
                label_key: "control.common.back".to_owned(),
                enabled: true,
                kind: ControlKind::Button { action: ButtonAction::Back, confirm_key: None },
            }],
        }],
    });
    let broken_catalog =
        MenuCatalog::from_pages(vec!["main_menu".to_owned(), "pause".to_owned()], pages).expect("catalog constructs");
    let report = verify_navigation(&broken_catalog, &b.schema, &b.bindings).expect("walk runs");
    assert!(!report.is_ok(), "broken catalog with orphan page MUST fail walk verification");
    assert_eq!(report.unreachable_pages, vec!["orphan_page".to_owned()]);
    assert!(report.unreachable_controls.contains(&("orphan_page".to_owned(), "only_btn".to_owned())));
}

#[test]
fn negative_gate_1_walk_catches_dead_end_page() {
    let b = load_bundle();
    let mut pages: Vec<PageDef> = b.catalog.pages().values().cloned().collect();
    // Add a link on main_menu to a trap page whose allow_back is false and has no exit link.
    for p in &mut pages {
        if p.id == "main_menu" {
            p.rows.push(ControlRow {
                controls: vec![ControlDef {
                    id: "enter_trap".to_owned(),
                    label_key: "control.main.start".to_owned(),
                    enabled: true,
                    kind: ControlKind::Button { action: ButtonAction::OpenPage("trap".to_owned()), confirm_key: None },
                }],
            });
        }
    }
    pages.push(PageDef {
        id: "trap".to_owned(),
        title_key: "page.pause.title".to_owned(),
        subtitle_key: None,
        tab_group: None,
        allow_back: false,
        require_valid_bindings_to_leave: false,
        rows: vec![ControlRow {
            controls: vec![ControlDef {
                id: "stuck_btn".to_owned(),
                label_key: "control.main.start".to_owned(),
                enabled: true,
                kind: ControlKind::Button { action: ButtonAction::EmitEvent("noop".to_owned()), confirm_key: None },
            }],
        }],
    });
    let broken_catalog =
        MenuCatalog::from_pages(vec!["main_menu".to_owned(), "pause".to_owned()], pages).expect("catalog constructs");
    let report = verify_navigation(&broken_catalog, &b.schema, &b.bindings).expect("walk runs");
    assert!(!report.is_ok(), "dead-end page MUST fail walk verification");
    assert_eq!(report.dead_end_pages, vec!["trap".to_owned()]);
    assert!(report.dead_end_controls.contains(&("trap".to_owned(), "stuck_btn".to_owned())));
}

#[test]
fn negative_page_and_catalog_validators_reject_broken_definitions() {
    let b = load_bundle();

    // 1. Page with all disabled controls
    let all_disabled = r#"(
        id: "broken",
        title_key: "page.main_menu.title",
        rows: [(controls: [(id: "x", label_key: "control.common.back", enabled: false, kind: Button(action: Back))])],
    )"#;
    assert!(PageDef::from_ron(all_disabled).is_err(), "page with zero enabled controls must fail");

    // 2. Slider placed in a multi-control row (ambiguous Left/Right)
    let ambiguous_row = r#"(
        id: "broken",
        title_key: "page.graphics.title",
        rows: [(controls: [
            (id: "s", label_key: "setting.graphics.fov_deg", kind: Slider(setting_id: "graphics.fov_deg")),
            (id: "b", label_key: "control.common.back", kind: Button(action: Back)),
        ])],
    )"#;
    assert!(PageDef::from_ron(ambiguous_row).is_err(), "slider in multi-control row must fail");

    // 3. Controls page with require_valid_bindings_to_leave: true but no ResetBindings button
    let no_reset = r#"(
        id: "broken_controls",
        title_key: "page.controls.title",
        require_valid_bindings_to_leave: true,
        rows: [(controls: [(id: "b", label_key: "control.common.back", kind: Button(action: Back))])],
    )"#;
    assert!(PageDef::from_ron(no_reset).is_err(), "controls page without ResetBindings must fail");

    // 4. Broken OpenPage target caught by validate_links
    let bad_link = PageDef::from_ron(
        r#"(
            id: "bad_link",
            title_key: "page.main_menu.title",
            rows: [(controls: [(id: "go", label_key: "control.nav.sound", kind: Button(action: OpenPage("ghost")))])],
        )"#,
    )
    .expect("standalone valid");
    let cat = MenuCatalog::from_pages(vec!["bad_link".to_owned()], vec![bad_link]).expect("catalog builds");
    assert!(cat.validate_links(&b.schema, &b.bindings).is_err(), "link to unknown page must fail");

    // 5. Slider bound to Bool setting caught by validate_links
    let bad_setting_type = PageDef::from_ron(
        r#"(
            id: "bad_type",
            title_key: "page.graphics.title",
            rows: [(controls: [(id: "s", label_key: "setting.graphics.vsync", kind: Slider(setting_id: "graphics.vsync"))])],
        )"#,
    )
    .expect("standalone valid");
    let cat2 = MenuCatalog::from_pages(vec!["bad_type".to_owned()], vec![bad_setting_type]).expect("catalog builds");
    assert!(cat2.validate_links(&b.schema, &b.bindings).is_err(), "slider bound to bool setting must fail");
}

// ---------------------------------------------------------------------------
// Gate 2: Key rebinding conflicts, leave-page guard, one-button reset + negatives
// ---------------------------------------------------------------------------

#[test]
fn gate_2_rebinding_surfaces_conflicts_blocks_unsafe_leave_and_restores_defaults() {
    let b = load_bundle();
    let mut rt = MenuRuntime::new("main_menu", b.catalog, b.schema, b.settings, b.bindings).expect("runtime");

    // Open controls page (row 5)
    for _ in 0..5 {
        rt.handle_command(MenuCommand::Down);
    }
    rt.handle_command(MenuCommand::Accept);
    assert_eq!(rt.current_page().id, "controls");

    // Start listening on menu.up, cancel with Back
    let listen = rt.handle_command(MenuCommand::Accept);
    assert_eq!(listen, vec![MenuEffect::BindingListenStarted { action_id: "menu.up".to_owned() }]);
    assert_eq!(rt.mode(), &MenuMode::ListeningForBinding { action_id: "menu.up".to_owned() });
    let cancel = rt.handle_command(MenuCommand::Back);
    assert_eq!(cancel, vec![MenuEffect::BindingListenCancelled { action_id: "menu.up".to_owned() }]);
    assert_eq!(rt.mode(), &MenuMode::Normal);

    // Move to menu.accept (row 4) and bind it to Escape (same as menu.back!)
    for _ in 0..4 {
        rt.handle_command(MenuCommand::Down);
    }
    assert_eq!(rt.focused_control().id, "bind_menu_accept");
    rt.handle_command(MenuCommand::Accept);
    let rebound = rt.submit_binding_input(InputCode::Key("Escape".to_owned()));
    assert_eq!(
        rebound,
        vec![MenuEffect::BindingChanged {
            action_id: "menu.accept".to_owned(),
            input: InputCode::Key("Escape".to_owned()),
            conflicts: vec![BindingConflict {
                input: InputCode::Key("Escape".to_owned()),
                actions: vec!["menu.accept".to_owned(), "menu.back".to_owned()],
            }],
        }]
    );

    // Leaving via Back OR NextPage MUST be blocked while Accept and Back conflict!
    let blocked_back = rt.handle_command(MenuCommand::Back);
    assert!(matches!(
        blocked_back.as_slice(),
        [MenuEffect::LeaveBlocked { page_id, blockers }]
            if page_id == "controls"
                && blockers.iter().any(|b| matches!(b, LeaveBlocker::ConflictingRequiredCommand { .. }))
    ));
    assert_eq!(rt.current_page().id, "controls");

    let blocked_tab = rt.handle_command(MenuCommand::NextPage);
    assert!(matches!(blocked_tab.as_slice(), [MenuEffect::LeaveBlocked { .. }]));
    assert_eq!(rt.current_page().id, "controls");

    // Move to bottom bar (row 14): [restore_defaults, back]
    for _ in 0..10 {
        rt.handle_command(MenuCommand::Down);
    }
    assert_eq!(rt.focused_control().id, "restore_defaults");

    // Even clicking the Back button on the page is blocked while conflict persists
    rt.handle_command(MenuCommand::Right);
    assert_eq!(rt.focused_control().id, "back");
    let blocked_btn = rt.handle_command(MenuCommand::Accept);
    assert!(matches!(blocked_btn.as_slice(), [MenuEffect::LeaveBlocked { .. }]));
    assert_eq!(rt.current_page().id, "controls");

    // Press Left -> Restore Default Bindings -> one button restores everything cleanly!
    rt.handle_command(MenuCommand::Left);
    assert_eq!(rt.focused_control().id, "restore_defaults");
    let reset = rt.handle_command(MenuCommand::Accept);
    assert_eq!(reset, vec![MenuEffect::BindingsReset]);
    assert!(rt.bindings().is_all_defaults());
    assert!(rt.bindings().conflicts().is_empty());
    assert!(rt.bindings().can_leave_page().is_ok());

    // Now Back cleanly leaves the controls page back to main_menu!
    let left = rt.handle_command(MenuCommand::Back);
    assert_eq!(
        left,
        vec![MenuEffect::PageClosed { from_page: "controls".to_owned(), to_page: "main_menu".to_owned() }]
    );
    assert_eq!(rt.current_page().id, "main_menu");
}

#[test]
fn negative_gate_2_cannot_unbind_or_steal_last_required_to_leave_key() {
    let mut bindings = KeyBindings::from_ron(RAW_BINDINGS).expect("bindings valid");

    // Removing secondary gamepad binding from menu.back succeeds (Escape still bound)
    bindings.unbind("menu.back", &InputCode::Gamepad("East".to_owned())).expect("still has Escape");
    assert_eq!(bindings.bindings_for("menu.back"), Some(&[InputCode::Key("Escape".to_owned())][..]));

    // Removing the LAST binding of menu.back MUST be rejected!
    let err = bindings.unbind("menu.back", &InputCode::Key("Escape".to_owned())).unwrap_err();
    assert_eq!(err, RebindError::RequiredActionWouldBeUnbound { action_id: "menu.back".to_owned() });

    // Clearing menu.accept MUST be rejected!
    let err_clear = bindings.clear_action("menu.accept").unwrap_err();
    assert_eq!(err_clear, RebindError::RequiredActionWouldBeUnbound { action_id: "menu.accept".to_owned() });

    // Stealing Escape from menu.back with UnbindConflicting MUST be rejected!
    let err_steal = bindings
        .rebind("action.interact", 0, InputCode::Key("Escape".to_owned()), RebindPolicy::UnbindConflicting)
        .unwrap_err();
    assert_eq!(err_steal, RebindError::RequiredActionWouldBeUnbound { action_id: "menu.back".to_owned() });
    assert_eq!(bindings.bindings_for("menu.back"), Some(&[InputCode::Key("Escape".to_owned())][..]));
}

#[test]
fn negative_gate_2_broken_binding_files_rejected_or_safely_recovered() {
    // Missing MenuCommand::Back action in schema -> strict load MUST reject
    let missing_back = r#"(
        version: 1,
        actions: [
            (id: "menu.accept", label_key: "binding.menu.accept", menu_command: Some(Accept), required_to_leave: true, defaults: [Key("Enter")]),
        ],
    )"#;
    assert!(KeyBindings::from_ron(missing_back).is_err());

    // Conflicting defaults in schema -> strict load MUST reject
    let conflicting_defaults = r#"(
        version: 1,
        actions: [
            (id: "menu.accept", label_key: "binding.menu.accept", menu_command: Some(Accept), required_to_leave: true, defaults: [Key("Enter")]),
            (id: "menu.back", label_key: "binding.menu.back", menu_command: Some(Back), required_to_leave: true, defaults: [Key("Enter")]),
        ],
    )"#;
    assert!(KeyBindings::from_ron(conflicting_defaults).is_err());

    // Damaged user override file attempting to empty menu.back -> falls back with warnings & preserves safety
    let mut bindings = KeyBindings::from_ron(RAW_BINDINGS).expect("valid");
    let damaged_overrides = r#"(
        version: 99,
        bindings: {
            "menu.back": [],
            "action.interact": [Key("")],
            "nonexistent.action": [Key("KeyZ")],
        },
    )"#;
    let warnings = bindings.load_overrides_from_ron(damaged_overrides);
    assert!(warnings.iter().any(|w| w.kind == WarningKind::VersionMismatch));
    assert!(warnings.iter().any(|w| w.kind == WarningKind::UnknownKey));
    assert!(warnings.iter().any(|w| w.kind == WarningKind::InvalidBinding));
    assert!(bindings.can_leave_page().is_ok());
    assert!(!bindings.bindings_for("menu.back").unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Gate 3: Layout geometry at 1280x800 and 3840x2160 across 100%..=200% + negatives
// ---------------------------------------------------------------------------

#[test]
fn gate_3_layout_all_pages_1280x800_and_3840x2160_scales_100_to_200_en_and_de() {
    let b = load_bundle();
    let measurer = ProportionalTextMeasurer;
    let style = LayoutStyle::default();
    let viewports = [Viewport::DECK_1280X800, Viewport::UHD_3840X2160];
    let scales = [1.0, 1.15, 1.25, 1.5, 1.75, 2.0];
    let locales = [&b.en, &b.de];

    let mut checked = 0usize;
    let mut saw_scrolled_page = false;

    for vp in viewports {
        for &scale in &scales {
            for loc in locales {
                for page_id in b.catalog.page_ids() {
                    let page = b.catalog.page(page_id).expect("page exists");
                    // Sweep focus through EVERY control on the page to verify all scroll positions.
                    for (r, c, ctrl) in page.iter_controls() {
                        if !ctrl.enabled {
                            continue;
                        }
                        let layout = solve_page_layout(
                            page,
                            &b.catalog,
                            &b.schema,
                            &b.settings,
                            &b.bindings,
                            loc,
                            &measurer,
                            vp,
                            scale,
                            (r, c),
                            None,
                            &loc.resolve("ui.footer_hint"),
                            &style,
                        );
                        if layout.scrollbar.is_some() {
                            saw_scrolled_page = true;
                        }
                        let violations = validate_layout(&layout);
                        assert!(
                            violations.is_empty(),
                            "layout violation on page={page_id} focus=({r},{c}) vp={}x{} scale={scale} lang={}: {violations:?}",
                            vp.width,
                            vp.height,
                            loc.language
                        );
                        checked += 1;
                    }
                }
            }
        }
    }

    assert!(checked > 1000, "expected exhaustive sweep across all controls, checked {checked}");
    assert!(saw_scrolled_page, "expected controls page at 1280x800 200% to exercise scroll viewport");
}

#[derive(Clone, Copy)]
struct ExtraWideMeasurer;

impl TextMeasurer for ExtraWideMeasurer {
    fn measure(&self, text: &str, font_px: f64) -> TextMetrics {
        let base = ProportionalTextMeasurer.measure(text, font_px);
        TextMetrics { width: base.width * 1.45, height: base.height }
    }
}

#[test]
fn gate_3_layout_adapts_cleanly_to_wider_font_metrics_via_wrapping_and_stacking() {
    let b = load_bundle();
    let style = LayoutStyle::default();
    for page_id in b.catalog.page_ids() {
        let page = b.catalog.page(page_id).expect("page");
        let layout = solve_page_layout(
            page,
            &b.catalog,
            &b.schema,
            &b.settings,
            &b.bindings,
            &b.de,
            &ExtraWideMeasurer,
            Viewport::DECK_1280X800,
            2.0,
            page.first_focus().unwrap_or((0, 0)),
            None,
            &b.de.resolve("ui.footer_leave_blocked"),
            &style,
        );
        let violations = validate_layout(&layout);
        assert!(violations.is_empty(), "wide font layout failed on {page_id}: {violations:?}");
    }
}

#[test]
fn negative_gate_3_layout_validator_catches_overlap_oob_text_overflow_and_tiny_viewport() {
    let b = load_bundle();
    let page = b.catalog.page("main_menu").expect("main_menu");
    let measurer = ProportionalTextMeasurer;
    let style = LayoutStyle::default();

    let base = solve_page_layout(
        page,
        &b.catalog,
        &b.schema,
        &b.settings,
        &b.bindings,
        &b.en,
        &measurer,
        Viewport::DECK_1280X800,
        1.0,
        (0, 0),
        None,
        &b.en.resolve("ui.footer_hint"),
        &style,
    );
    assert!(validate_layout(&base).is_empty());

    // 1. Inject overlap between two visible controls
    let mut overlapped = base.clone();
    overlapped.visible_controls[1].rect.y = overlapped.visible_controls[0].rect.y + 4.0;
    overlapped.visible_controls[1].label_rect.y = overlapped.visible_controls[1].rect.y + 2.0;
    let v_ov = validate_layout(&overlapped);
    assert!(
        v_ov.iter().any(|v| matches!(v, LayoutViolation::Overlap { .. })),
        "validator MUST detect overlapping controls, got {v_ov:?}"
    );

    // 2. Inject out-of-bounds right edge
    let mut oob = base.clone();
    oob.visible_controls[0].rect.x = oob.viewport.width - 10.0;
    let v_oob = validate_layout(&oob);
    assert!(
        v_oob.iter().any(|v| matches!(v, LayoutViolation::OutOfBounds { .. })),
        "validator MUST detect out-of-bounds control, got {v_oob:?}"
    );

    // 3. Inject text wider than its label box
    let mut overflow = base.clone();
    overflow.visible_controls[0].measured_label.width = overflow.visible_controls[0].label_rect.width + 50.0;
    let v_txt = validate_layout(&overflow);
    assert!(
        v_txt.iter().any(|v| matches!(v, LayoutViolation::TextOverflow { .. })),
        "validator MUST detect text overflow, got {v_txt:?}"
    );

    // 4. Impossibly tiny viewport (64x48) must NOT falsely validate as clean
    let tiny = solve_page_layout(
        page,
        &b.catalog,
        &b.schema,
        &b.settings,
        &b.bindings,
        &b.en,
        &measurer,
        Viewport { width: 64.0, height: 48.0 },
        2.0,
        (0, 0),
        None,
        &b.en.resolve("ui.footer_hint"),
        &style,
    );
    assert!(!validate_layout(&tiny).is_empty(), "impossibly tiny viewport MUST fail layout validation");
}

// ---------------------------------------------------------------------------
// Gate 4: Key-based localization + missing-key test + negative tests
// ---------------------------------------------------------------------------

#[test]
fn gate_4_localization_complete_for_en_and_de_and_switches_by_file() {
    let b = load_bundle();
    let required = collect_required_locale_keys(&b.catalog, &b.schema, &b.bindings);
    let req_refs: Vec<&str> = required.iter().map(String::as_str).collect();

    let en_audit = b.en.audit(req_refs.iter().copied());
    assert!(en_audit.is_complete(), "en missing keys: {:?}", en_audit.missing);
    assert!(en_audit.unused.is_empty(), "en unused keys: {:?}", en_audit.unused);

    let de_audit = b.de.audit(req_refs.iter().copied());
    assert!(de_audit.is_complete(), "de missing keys: {:?}", de_audit.missing);
    assert!(de_audit.unused.is_empty(), "de unused keys: {:?}", de_audit.unused);

    // Second language resolves different words for the exact same symbolic keys.
    assert_eq!(b.en.get("page.main_menu.title"), Some("Main Menu"));
    assert_eq!(b.de.get("page.main_menu.title"), Some("Hauptmenue"));
    assert_eq!(b.en.get("setting.graphics.vsync"), Some("Vertical Sync"));
    assert_eq!(b.de.get("setting.graphics.vsync"), Some("Vertikale Synchronisation"));
}

#[test]
fn negative_gate_4_missing_locale_keys_are_listed_and_invalid_locales_rejected() {
    let b = load_bundle();
    let required = collect_required_locale_keys(&b.catalog, &b.schema, &b.bindings);
    let req_refs: Vec<&str> = required.iter().map(String::as_str).collect();

    let mut incomplete = b.de.clone();
    incomplete.entries.remove("page.controls.title");
    incomplete.entries.remove("setting.sound.master_volume");
    incomplete.entries.remove("ui.footer_hint");

    let missing = incomplete.find_missing_keys(req_refs.iter().copied());
    assert_eq!(
        missing,
        vec!["page.controls.title".to_owned(), "setting.sound.master_volume".to_owned(), "ui.footer_hint".to_owned(),]
    );
    assert!(!incomplete.audit(req_refs).is_complete());

    // Resolve of missing key returns visible placeholder + warning instead of panicking.
    let (fallback, warn) = incomplete.resolve_or_warn("page.controls.title");
    assert_eq!(fallback, "[missing:page.controls.title]");
    assert_eq!(warn.expect("warning emitted").kind, WarningKind::MissingLocaleKey);

    // Empty language tag or empty value must be rejected.
    assert!(LocaleTable::from_ron(r#"(language: "", entries: {"a": "b"})"#).is_err());
    assert!(LocaleTable::from_ron(r#"(language: "en", entries: {})"#).is_err());
    assert!(LocaleTable::from_ron(r#"(language: "en", entries: {"a": "   "})"#).is_err());
}

// ---------------------------------------------------------------------------
// Settings typed limits, persistence, and damaged-value fallback warnings
// ---------------------------------------------------------------------------

#[test]
fn settings_roundtrip_limits_and_damaged_fallback_warnings() {
    let b = load_bundle();
    let mut store = b.settings.clone();

    // Round-trip clean save/load
    store.adjust("sound.master_volume", -3, &b.schema).expect("adjust master");
    assert_eq!(store.get("sound.master_volume"), Some(&SettingValue::Int(70)));
    store.adjust("graphics.resolution_scale", 50, &b.schema).expect("clamp max");
    assert_eq!(store.get("graphics.resolution_scale"), Some(&SettingValue::Float(2.0)));
    store.adjust("graphics.resolution_scale", -500, &b.schema).expect("clamp min");
    assert_eq!(store.get("graphics.resolution_scale"), Some(&SettingValue::Float(0.5)));

    let saved = store.save_to_ron().expect("save ron");
    let (reloaded, warnings) = SettingsStore::load_from_ron(&saved, &b.schema);
    assert!(warnings.is_empty(), "clean roundtrip produced warnings: {warnings:?}");
    assert_eq!(reloaded, store);

    // Damaged settings file: valid keys survive, damaged/unknown/missing fall back with warnings!
    let damaged = r#"(
        version: 42,
        extra_header: true,
        values: {
            "graphics.display_mode": "fullscreen",
            "graphics.quality": "hyper_mega",
            "graphics.resolution_scale": -9.5,
            "graphics.fov_deg": 999,
            "graphics.frame_limit": "sixty",
            "graphics.text_scale": NaN,
            "graphics.vsync": 123,
            "sound.master_volume": 45,
            "sound.effects_volume": 80,
            "sound.music_volume": 70,
            "sound.output_mode": "headphones",
            "sound.mute_unfocused": true,
            "unknown.future_knob": 999,
        },
    )"#;
    let (recovered, w) = SettingsStore::load_from_ron(damaged, &b.schema);
    // Valid overrides preserved:
    assert_eq!(recovered.get("graphics.display_mode"), Some(&SettingValue::Choice("fullscreen".to_owned())));
    assert_eq!(recovered.get("sound.master_volume"), Some(&SettingValue::Int(45)));
    assert_eq!(recovered.get("sound.output_mode"), Some(&SettingValue::Choice("headphones".to_owned())));
    assert_eq!(recovered.get("sound.mute_unfocused"), Some(&SettingValue::Bool(true)));
    // Damaged/missing keys fell back to exact schema defaults:
    assert_eq!(recovered.get("graphics.quality"), Some(&SettingValue::Choice("high".to_owned())));
    assert_eq!(recovered.get("graphics.resolution_scale"), Some(&SettingValue::Float(1.0)));
    assert_eq!(recovered.get("graphics.fov_deg"), Some(&SettingValue::Int(90)));
    assert_eq!(recovered.get("graphics.frame_limit"), Some(&SettingValue::Int(60)));
    assert_eq!(recovered.get("graphics.text_scale"), Some(&SettingValue::Float(1.0)));
    assert_eq!(recovered.get("graphics.vsync"), Some(&SettingValue::Bool(true)));
    assert_eq!(recovered.get("sound.voice_volume"), Some(&SettingValue::Int(100)));

    // Every failure category produced a specific human-readable warning:
    assert!(w.iter().any(|x| x.kind == WarningKind::VersionMismatch));
    assert!(w.iter().any(|x| x.kind == WarningKind::UnknownKey && x.key.as_deref() == Some("unknown.future_knob")));
    assert!(w.iter().any(|x| x.kind == WarningKind::MissingKey && x.key.as_deref() == Some("sound.voice_volume")));
    assert!(w.iter().any(|x| x.kind == WarningKind::InvalidChoice && x.key.as_deref() == Some("graphics.quality")));
    assert!(w.iter().any(|x| x.kind == WarningKind::OutOfRange && x.key.as_deref() == Some("graphics.fov_deg")));
    assert!(
        w.iter().any(|x| x.kind == WarningKind::OutOfRange && x.key.as_deref() == Some("graphics.text_scale")),
        "expected OutOfRange warning for graphics.text_scale, got: {w:?}"
    );
    assert!(w.iter().any(|x| x.kind == WarningKind::InvalidType && x.key.as_deref() == Some("graphics.vsync")));
}

#[test]
fn negative_settings_schema_rejects_invalid_bounds() {
    let cases = [
        r#"(version: 0, settings: [])"#,
        r#"(version: 1, settings: [(id: "a", label_key: "k", kind: Int(default: 5, min: 10, max: 1, step: 1))])"#,
        r#"(version: 1, settings: [(id: "a", label_key: "k", kind: Int(default: 5, min: 0, max: 10, step: 0))])"#,
        r#"(version: 1, settings: [(id: "a", label_key: "k", kind: Int(default: 99, min: 0, max: 10, step: 1))])"#,
        r#"(version: 1, settings: [(id: "a", label_key: "k", kind: Float(default: NaN, min: 0.0, max: 1.0, step: 0.1))])"#,
        r#"(version: 1, settings: [(id: "a", label_key: "k", kind: Float(default: 0.5, min: 0.0, max: inf, step: 0.1))])"#,
        r#"(version: 1, settings: [(id: "a", label_key: "k", kind: Choice(default: "x", options: []))])"#,
        r#"(version: 1, settings: [(id: "a", label_key: "k", kind: Choice(default: "missing", options: [(id: "a", label_key: "k")]))])"#,
    ];
    for (idx, bad) in cases.iter().enumerate() {
        assert!(SettingsSchema::from_ron(bad).is_err(), "broken schema case {idx} must be rejected");
    }
}

// ---------------------------------------------------------------------------
// Gate 5: 10,000 random mutations of example RON files never panic
// ---------------------------------------------------------------------------

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, upper: usize) -> usize {
        if upper == 0 { 0 } else { (self.next_u64() as usize) % upper }
    }
}

fn mutate_ron(src: &str, rng: &mut SplitMix64) -> String {
    let mut bytes = src.as_bytes().to_vec();
    let ops = 1 + rng.range(4);
    const TOKENS: [&[u8]; 12] = [
        b"NaN",
        b"inf",
        b"-inf",
        b"\"\"",
        b"-99999999999999999999",
        b"(((((((((((",
        b")))))))))))",
        b"\0",
        b"[]",
        b"{}",
        b"true",
        b"/*unclosed",
    ];
    for _ in 0..ops {
        let op = rng.range(7);
        match op {
            0 if !bytes.is_empty() => {
                // Random byte overwrite
                let pos = rng.range(bytes.len());
                bytes[pos] = (rng.next_u64() & 0x7F) as u8;
            }
            1 if bytes.len() > 1 => {
                // Delete random slice
                let a = rng.range(bytes.len());
                let len = 1 + rng.range((bytes.len() - a).min(32));
                bytes.drain(a..(a + len));
            }
            2 => {
                // Insert adversarial token
                let pos = rng.range(bytes.len() + 1);
                let tok = TOKENS[rng.range(TOKENS.len())];
                bytes.splice(pos..pos, tok.iter().copied());
            }
            3 if !bytes.is_empty() => {
                // Truncate at random point
                let cut = rng.range(bytes.len());
                bytes.truncate(cut);
            }
            4 if bytes.len() > 4 => {
                // Duplicate a random substring
                let a = rng.range(bytes.len());
                let len = 1 + rng.range((bytes.len() - a).min(24));
                let slice = bytes[a..(a + len)].to_vec();
                let dst = rng.range(bytes.len() + 1);
                bytes.splice(dst..dst, slice);
            }
            5 if bytes.len() > 2 => {
                // Swap two random bytes
                let a = rng.range(bytes.len());
                let b = rng.range(bytes.len());
                bytes.swap(a, b);
            }
            _ => {
                // Insert random non-ASCII valid UTF-8 sequence
                let pos = rng.range(bytes.len() + 1);
                bytes.splice(pos..pos, "äöüß✓".as_bytes().iter().copied());
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn gate_5_ten_thousand_random_mutations_never_panic() {
    let b = load_bundle();
    let corpus: [(&str, u8); 11] = [
        (RAW_MAIN_MENU, 0),
        (RAW_PAUSE, 0),
        (RAW_GRAPHICS, 0),
        (RAW_SOUND, 0),
        (RAW_CONTROLS, 0),
        (RAW_SAVE_LOAD, 0),
        (RAW_SETTINGS_SCHEMA, 1),
        (RAW_SETTINGS_DEFAULT, 2),
        (RAW_BINDINGS, 3),
        (RAW_LOCALE_EN, 4),
        (RAW_LOCALE_DE, 4),
    ];

    let mut rng = SplitMix64(0x5EED_0014_CAFE_BABE);
    let mut errors_or_warnings = 0usize;

    for iter in 0..10_000usize {
        let (raw, kind) = corpus[iter % corpus.len()];
        let mutated = mutate_ron(raw, &mut rng);

        match kind {
            0 => match PageDef::from_ron(&mutated) {
                Ok(page) => {
                    assert!(page.validate_standalone().is_ok());
                    let _ = page.to_ron();
                }
                Err(_) => errors_or_warnings += 1,
            },
            1 => match SettingsSchema::from_ron(&mutated) {
                Ok(schema) => {
                    assert!(schema.validate().is_ok());
                    let _ = SettingsStore::defaults(&schema).save_to_ron();
                }
                Err(_) => errors_or_warnings += 1,
            },
            2 => {
                let (store, warnings) = SettingsStore::load_from_ron(&mutated, &b.schema);
                if !warnings.is_empty() {
                    errors_or_warnings += 1;
                }
                // Fallback guarantee: every stored value MUST still satisfy schema limits!
                for spec in &b.schema.settings {
                    let val = store.get(&spec.id).expect("every schema key present after fallback");
                    assert!(spec.validate_value(val).is_ok(), "fallback value violated schema: {val:?}");
                }
            }
            3 => {
                if KeyBindings::from_ron(&mutated).is_err() {
                    errors_or_warnings += 1;
                }
                let mut kb = b.bindings.clone();
                let w = kb.load_overrides_from_ron(&mutated);
                if !w.is_empty() {
                    errors_or_warnings += 1;
                }
                assert!(kb.can_leave_page().is_ok(), "fallback bindings must always leave page safely");
            }
            _ => match LocaleTable::from_ron(&mutated) {
                Ok(loc) => {
                    assert!(loc.validate().is_ok());
                }
                Err(_) => errors_or_warnings += 1,
            },
        }
    }

    assert!(errors_or_warnings > 8_000, "mutations should actually damage inputs (got {errors_or_warnings})");

    // Explicit guard tests: oversized file and deep recursion must fail cleanly without stack overflow.
    let huge = " ".repeat(MAX_RON_BYTES + 16);
    assert!(PageDef::from_ron(&huge).is_err());
    let (_, huge_w) = SettingsStore::load_from_ron(&huge, &b.schema);
    assert_eq!(huge_w[0].kind, WarningKind::SyntaxFallback);

    let deep = format!("{}{}", "(".repeat(400), ")".repeat(400));
    assert!(PageDef::from_ron(&deep).is_err());
    let (_, deep_w) = SettingsStore::load_from_ron(&deep, &b.schema);
    assert_eq!(deep_w[0].kind, WarningKind::SyntaxFallback);
}

// ---------------------------------------------------------------------------
// Determinism: bit-exact identical runs
// ---------------------------------------------------------------------------

#[test]
fn determinism_identical_command_scripts_yield_bit_exact_outputs() {
    let run_once = || {
        let b = load_bundle();
        let mut rt = MenuRuntime::new("pause", b.catalog, b.schema, b.settings, b.bindings).expect("rt");
        let cmds = [
            MenuCommand::Down,
            MenuCommand::Accept, // open save_load
            MenuCommand::Right,
            MenuCommand::Accept, // save slot_1
            MenuCommand::Back,
            MenuCommand::Down,
            MenuCommand::Accept, // open graphics
            MenuCommand::Right,  // display_mode
            MenuCommand::Down,
            MenuCommand::Down,
            MenuCommand::Right, // resolution_scale
            MenuCommand::NextPage,
            MenuCommand::Left, // master_volume
            MenuCommand::NextPage,
            MenuCommand::Down,
        ];
        for cmd in cmds {
            rt.handle_command(cmd);
        }
        let layout = rt.layout_current_page(
            Viewport::DECK_1280X800,
            1.75,
            &b.de,
            &ProportionalTextMeasurer,
            &LayoutStyle::default(),
        );
        let settings_ron = rt.settings().save_to_ron().expect("settings ron");
        let bindings_ron = rt.bindings().save_overrides_to_ron().expect("bindings ron");
        let bits: Vec<u64> = layout
            .visible_controls
            .iter()
            .flat_map(|c| [c.rect.x.to_bits(), c.rect.y.to_bits(), c.rect.width.to_bits(), c.rect.height.to_bits()])
            .collect();
        (settings_ron, bindings_ron, bits)
    };

    let a = run_once();
    let b = run_once();
    assert_eq!(a, b);
}

#[test]
fn gate_2_swap_policy_and_keyboard_gamepad_command_resolution() {
    let mut bindings = KeyBindings::from_ron(RAW_BINDINGS).expect("valid bindings");

    // Keyboard & gamepad both resolve cleanly to the 8 MenuCommands.
    assert_eq!(bindings.resolve_menu_commands(&InputCode::Key("Escape".to_owned())), vec![MenuCommand::Back]);
    assert_eq!(bindings.resolve_menu_commands(&InputCode::Gamepad("East".to_owned())), vec![MenuCommand::Back]);
    assert_eq!(bindings.resolve_menu_commands(&InputCode::Key("Enter".to_owned())), vec![MenuCommand::Accept]);
    assert_eq!(bindings.resolve_menu_commands(&InputCode::Gamepad("South".to_owned())), vec![MenuCommand::Accept]);
    assert_eq!(
        bindings.resolve_menu_commands(&InputCode::Gamepad("RightShoulder".to_owned())),
        vec![MenuCommand::NextPage]
    );

    // SwapWithConflicting exchanges bindings cleanly without conflicts.
    let outcome = bindings
        .rebind("action.move_forward", 0, InputCode::Key("KeyS".to_owned()), RebindPolicy::SwapWithConflicting)
        .expect("swap succeeds");
    assert!(outcome.conflicts.is_empty());
    assert_eq!(bindings.bindings_for("action.move_forward"), Some(&[InputCode::Key("KeyS".to_owned())][..]));
    assert_eq!(bindings.bindings_for("action.move_back"), Some(&[InputCode::Key("KeyW".to_owned())][..]));

    // Swapping from an empty slot onto the sole binding of menu.back MUST be rejected!
    bindings.clear_action("action.interact").expect("non-required action can be cleared");
    bindings.unbind("menu.back", &InputCode::Gamepad("East".to_owned())).expect("still has Escape");
    let err = bindings
        .rebind("action.interact", 0, InputCode::Key("Escape".to_owned()), RebindPolicy::SwapWithConflicting)
        .unwrap_err();
    assert_eq!(err, RebindError::RequiredActionWouldBeUnbound { action_id: "menu.back".to_owned() });
}

#[test]
fn confirmation_modal_cancel_and_confirm_flows() {
    let b = load_bundle();
    let mut rt = MenuRuntime::new("pause", b.catalog, b.schema, b.settings, b.bindings).expect("rt");

    // Move to return_main_menu (row 5), open confirmation modal
    for _ in 0..5 {
        rt.handle_command(MenuCommand::Down);
    }
    assert_eq!(rt.focused_control().id, "return_main_menu");
    let opened = rt.handle_command(MenuCommand::Accept);
    assert_eq!(opened, vec![MenuEffect::ConfirmationOpened { prompt_key: "confirm.return_main".to_owned() }]);

    // Default focus in confirmation is Cancel: pressing Accept cancels cleanly.
    let cancelled = rt.handle_command(MenuCommand::Accept);
    assert_eq!(cancelled, vec![MenuEffect::ConfirmationCancelled]);
    assert_eq!(rt.current_page().id, "pause");

    // Open again, toggle to Confirm with Right, then Accept -> switches root to main_menu!
    rt.handle_command(MenuCommand::Accept);
    rt.handle_command(MenuCommand::Right);
    let confirmed = rt.handle_command(MenuCommand::Accept);
    assert_eq!(
        confirmed,
        vec![MenuEffect::PageOpened { from_page: "pause".to_owned(), to_page: "main_menu".to_owned() }]
    );
    assert_eq!(rt.current_page().id, "main_menu");
    assert!(rt.is_at_root());
}
