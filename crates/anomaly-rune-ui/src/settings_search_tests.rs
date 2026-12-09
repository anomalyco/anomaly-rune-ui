use super::*;

fn sample_entries() -> Vec<SettingEntry> {
    vec![
        SettingEntry::new("general", "General", "login", "Launch at login")
            .description("Start Anomaly Studio when you log in.")
            .keywords(&["startup", "boot"]),
        SettingEntry::new("general", "General", "crash-reports", "Share crash reports")
            .description("Reports never include your files or dictation.")
            .keywords(&["privacy", "diagnostics"]),
        SettingEntry::new("shortcuts", "Shortcuts", "dictation", "Toggle dictation")
            .description("Works in every app.")
            .keywords(&["hotkey", "mic"]),
        SettingEntry::new("permissions", "Permissions", "microphone", "Microphone")
            .description("Hear dictation and meeting audio."),
    ]
}

#[test]
fn filters_by_title_keyword_and_pane() {
    let entries = sample_entries();
    let hits = filter_settings(&entries, "crash");
    assert_eq!(hits.len(), 1);
    assert_eq!(entries[hits[0].index].row_key, "crash-reports");
    assert!(!hits[0].indices.is_empty());

    let kw = filter_settings(&entries, "boot");
    assert_eq!(entries[kw[0].index].row_key, "login");

    assert!(filter_settings(&entries, "   ").is_empty());
}

#[test]
fn arrival_flash_highlights_and_expires_on_tick() {
    let mut state = SettingsSearchState { flash: Some(("crash-reports".into(), 5.0)), ..Default::default() };
    assert!(state.is_highlighted("crash-reports"));
    assert!(!state.is_highlighted("login"));
    assert!(!state.tick(4.9));
    assert!(state.is_highlighted("crash-reports"));
    assert!(state.tick(5.0));
    assert!(!state.is_highlighted("crash-reports"));
}

#[test]
fn step_wraps_and_clear_resets_query() {
    let mut state = SettingsSearchState::default();
    state.set_query("a");
    assert_eq!(state.step(1, 3), Some(1));
    assert_eq!(state.step(2, 3), Some(0));
    assert_eq!(state.step(-1, 3), Some(2));
    state.clear();
    assert!(!state.is_active());
    assert_eq!(state.selected(3), Some(0));
}

fn paint(dark: bool) -> Paint {
    Paint::new(dark, crate::DensityProfile::Utility, 2.0)
}

fn mount(p: Paint, query: &str) -> Vec<El> {
    let mut state = SettingsSearchState::default();
    state.set_query(query);
    let mut layer = Vec::new();
    SettingsSearch::new("search", &state, sample_entries(), |s: &mut SettingsSearchState| s, |_, _, _, _| {})
        .quick_jump(&["⌘", "K"], |_: &mut SettingsSearchState, _| {})
        .build(p, &mut layer);
    layer
}

#[test]
fn results_float_only_while_searching_in_both_appearances() {
    for dark in [false, true] {
        assert!(mount(paint(dark), "").is_empty(), "dark: {dark}");
        assert_eq!(mount(paint(dark), "crash").len(), 1, "dark: {dark}");
        assert_eq!(mount(paint(dark), "zzzz").len(), 1, "an empty result still says so");
    }
}

#[test]
fn results_grow_out_of_the_field_like_a_picker_list() {
    let t = motion::popover(paint(true), RESULTS_SIDE, RESULTS_ALIGN);
    assert_eq!(t.springs, motion::SNAP);
    assert_eq!(t.insertion.scale, motion::ENTER_SCALE);
    assert_eq!(t.insertion.anchor.y, 0.0, "from the top edge, under the field");
    assert!(t.insertion.anchor.x < 0.5, "from the leading side");
    assert!(t.insertion.offset.y < 0.0, "glides down, away from the field");

    let reduced = motion::popover(paint(true).with_reduced_motion(true), RESULTS_SIDE, RESULTS_ALIGN);
    assert_eq!(reduced.insertion.scale, 1.0);
    assert_eq!(reduced.insertion.offset, rune::Vec2::new(0.0, 0.0));
}

#[test]
fn the_field_lights_a_step_while_its_results_are_open() {
    for dark in [false, true] {
        let p = paint(dark);
        let ((rest, contact), (open, open_contact)) = (shell(p, false), shell(p, true));
        assert_ne!(rest, open, "dark: {dark}");
        assert_eq!(contact, open_contact, "the contact line holds");
        let seen = |c: Color| crate::color::lightness(rune_kit::over(c, p.k.c.bg_base));
        // Open reads as lit: brighter in dark, a hover wash over paper in light.
        if dark {
            assert!(seen(open) > seen(rest));
        } else {
            assert!(seen(open) < seen(rest));
        }
    }
}
