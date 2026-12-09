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
