//! Runnable demo and release micro-benchmark for `eng-menu`.

use std::time::Instant;

use eng_menu::{
    InputCode, KeyBindings, LayoutStyle, LocaleTable, MenuCatalog, MenuCommand, MenuRuntime, PageDef,
    ProportionalTextMeasurer, SettingsSchema, SettingsStore, Viewport, collect_required_locale_keys, validate_layout,
    verify_navigation,
};

fn load_example_bundle() -> (MenuCatalog, SettingsSchema, SettingsStore, KeyBindings, LocaleTable, LocaleTable) {
    let pages = vec![
        PageDef::from_ron(include_str!("../data/pages/main_menu.ron")).expect("main_menu.ron"),
        PageDef::from_ron(include_str!("../data/pages/pause.ron")).expect("pause.ron"),
        PageDef::from_ron(include_str!("../data/pages/graphics.ron")).expect("graphics.ron"),
        PageDef::from_ron(include_str!("../data/pages/sound.ron")).expect("sound.ron"),
        PageDef::from_ron(include_str!("../data/pages/controls.ron")).expect("controls.ron"),
        PageDef::from_ron(include_str!("../data/pages/save_load.ron")).expect("save_load.ron"),
    ];
    let catalog = MenuCatalog::from_pages(vec!["main_menu".to_owned(), "pause".to_owned()], pages)
        .expect("valid example catalog");
    let schema = SettingsSchema::from_ron(include_str!("../data/settings_schema.ron")).expect("settings_schema.ron");
    let (settings, warnings) = SettingsStore::load_from_ron(include_str!("../data/settings_default.ron"), &schema);
    assert!(warnings.is_empty(), "default settings should load cleanly: {warnings:?}");
    let bindings = KeyBindings::from_ron(include_str!("../data/bindings.ron")).expect("bindings.ron");
    let en = LocaleTable::from_ron(include_str!("../data/locale_en.ron")).expect("locale_en.ron");
    let de = LocaleTable::from_ron(include_str!("../data/locale_de.ron")).expect("locale_de.ron");
    (catalog, schema, settings, bindings, en, de)
}

fn main() {
    let (catalog, schema, settings, bindings, en, de) = load_example_bundle();

    // 1. Exhaustive 6-command navigation walk verification
    let t0 = Instant::now();
    let nav_report = verify_navigation(&catalog, &schema, &bindings).expect("navigation verify");
    let walk_us = t0.elapsed().as_secs_f64() * 1e6;
    assert!(nav_report.is_ok(), "navigation walk failed: {nav_report:?}");
    let total_controls: usize = nav_report.visited_controls.values().map(std::collections::BTreeSet::len).sum();
    println!(
        "[Gate 1] Navigation walk: {} pages, {} controls, {} states explored, 0 dead ends ({walk_us:.1} us)",
        nav_report.visited_pages.len(),
        total_controls,
        nav_report.states_explored
    );

    // 2. Key rebinding conflict, leave guard, and one-button reset
    let mut rt = MenuRuntime::new("main_menu", catalog.clone(), schema.clone(), settings.clone(), bindings.clone())
        .expect("runtime");
    // Move to Controls button on main_menu (row 5) and open it
    for _ in 0..5 {
        rt.handle_command(MenuCommand::Down);
    }
    rt.handle_command(MenuCommand::Accept);
    assert_eq!(rt.current_page().id, "controls");
    // Focus menu.accept (row 4), start listening, bind to Escape (conflicts with menu.back)
    for _ in 0..4 {
        rt.handle_command(MenuCommand::Down);
    }
    rt.handle_command(MenuCommand::Accept);
    let effects = rt.submit_binding_input(InputCode::Key("Escape".to_owned()));
    let leave_effects = rt.handle_command(MenuCommand::Back);
    println!("[Gate 2] Rebind conflict surfaced: {:?}; Back blocked on controls: {:?}", effects, leave_effects);
    // Navigate to Restore Default Bindings (row 14, col 0) and restore all defaults
    for _ in 0..10 {
        rt.handle_command(MenuCommand::Down);
    }
    rt.handle_command(MenuCommand::Accept);
    rt.handle_command(MenuCommand::Back);
    assert_eq!(rt.current_page().id, "main_menu");
    println!("[Gate 2] One-button Restore Defaults cleared conflict and unlocked Back -> main_menu");

    // 3. Responsive numeric layout across 1280x800 and 3840x2160, 100%..=200%, EN & DE
    let measurer = ProportionalTextMeasurer;
    let style = LayoutStyle::default();
    let viewports = [Viewport::DECK_1280X800, Viewport::UHD_3840X2160];
    let scales = [1.0, 1.25, 1.5, 1.75, 2.0];
    let locales = [&en, &de];

    let t1 = Instant::now();
    let mut layout_checks = 0usize;
    for vp in viewports {
        for &scale in &scales {
            for loc in locales {
                for page_id in catalog.page_ids() {
                    let page = catalog.page(page_id).expect("page");
                    let layout = eng_menu::solve_page_layout(
                        page,
                        &catalog,
                        &schema,
                        &settings,
                        &bindings,
                        loc,
                        &measurer,
                        vp,
                        scale,
                        page.first_focus().unwrap_or((0, 0)),
                        None,
                        &loc.resolve("ui.footer_hint"),
                        &style,
                    );
                    let violations = validate_layout(&layout);
                    assert!(
                        violations.is_empty(),
                        "layout violation on {page_id} @ {}x{} scale={scale} lang={}: {violations:?}",
                        vp.width,
                        vp.height,
                        loc.language
                    );
                    layout_checks += 1;
                }
            }
        }
    }
    let layout_us = t1.elapsed().as_secs_f64() * 1e6;
    println!(
        "[Gate 3] Layout verified: {layout_checks} page/viewport/scale/locale combinations, 0 violations ({layout_us:.1} us total, {:.2} us/layout)",
        layout_us / (layout_checks as f64)
    );

    // 4. Localization audit across EN and DE
    let required = collect_required_locale_keys(&catalog, &schema, &bindings);
    let req_refs: Vec<&str> = required.iter().map(String::as_str).collect();
    let en_audit = en.audit(req_refs.iter().copied());
    let de_audit = de.audit(req_refs.iter().copied());
    assert!(en_audit.is_complete() && de_audit.is_complete());
    println!(
        "[Gate 4] Locale audit: {} required keys; en missing={}, de missing={}",
        required.len(),
        en_audit.missing.len(),
        de_audit.missing.len()
    );

    // 5. Micro-benchmark: 10,000 menu command steps + 1,000 layout solves
    let mut bench_rt = MenuRuntime::new("main_menu", catalog, schema, settings, bindings).expect("bench runtime");
    let script = [
        MenuCommand::Down,
        MenuCommand::Down,
        MenuCommand::Down,
        MenuCommand::Accept,
        MenuCommand::Right,
        MenuCommand::Down,
        MenuCommand::Left,
        MenuCommand::NextPage,
        MenuCommand::Right,
        MenuCommand::Back,
    ];
    let t2 = Instant::now();
    for i in 0..10_000usize {
        let _ = bench_rt.handle_command(script[i % script.len()]);
    }
    let step_ns = t2.elapsed().as_secs_f64() * 1e9 / 10_000.0;

    let t3 = Instant::now();
    let mut sink = 0usize;
    for _ in 0..1_000usize {
        let layout = bench_rt.layout_current_page(Viewport::DECK_1280X800, 1.5, &de, &measurer, &style);
        sink = sink.wrapping_add(layout.visible_controls.len());
    }
    let solve_us = t3.elapsed().as_secs_f64() * 1e6 / 1_000.0;
    println!(
        "[Bench] handle_command: {step_ns:.1} ns/cmd | layout_current_page (1280x800 @ 150% DE): {solve_us:.2} us/solve (visible={sink})"
    );
}
