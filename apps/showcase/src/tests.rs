use anomaly_rune_ui::{
    ARMED_SECS, COPY_DURATION, DensityProfile, FLASH_SECS, PermissionStatus, ScrimBounds, Toast, UpdateStatus,
};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::*;

fn runtime() -> Runtime<Studio> {
    runtime_sized(WINDOW.size)
}

fn runtime_sized(size: (f32, f32)) -> Runtime<Studio> {
    let mut rt = app().headless_runtime(size, Env::new(false, 2.0));
    rt.frame(0.0);
    rt
}

fn primary(c: char) -> KeyEvent {
    KeyEvent { key: Key::Command(c), mods: Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), ..Mods::default() } }
}

fn plain(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

#[test]
fn every_pane_renders_in_both_appearances_and_every_density() {
    let mut rt = runtime();
    for dark in [false, true] {
        for profile in DensityProfile::ALL {
            for pane in Pane::ALL {
                rt.update(|s, _| {
                    s.dark = Some(dark);
                    s.profile = profile;
                    s.go(pane);
                });
                rt.frame(1.0);
                assert!(rt.find(&format!("pane-{}", pane.key())).is_some(), "{pane:?} dark {dark} {profile:?}");
                assert!(rt.find(&format!("nav-{}", pane.key())).is_some());
            }
        }
    }
}

#[test]
fn responsive_shell_collapses_below_800_and_stacks_rows_below_520() {
    let mut wide = runtime_sized((980.0, 680.0));
    wide.frame(0.1);
    assert!(wide.find("sidebar").is_some(), "full sidebar at 980pt");
    assert!(wide.find("topbar").is_none());

    let mut narrow = runtime_sized((680.0, 580.0));
    narrow.frame(0.1);
    assert!(narrow.find("topbar").is_some(), "topbar at 680pt");
    assert!(narrow.find("sidebar").is_none());
    assert!(narrow.find("stacked-controls").is_none(), "rows stay horizontal at 680pt");

    let mut compact = runtime_sized((520.0, 580.0));
    compact.frame(0.1);
    assert!(compact.find("topbar").is_some(), "topbar at 520pt");
    assert!(compact.find("stacked-controls").is_some(), "rows stack controls below 520pt");
}

#[test]
fn primary_k_opens_quick_jump_from_any_pane_and_escape_closes_it() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.1);
    rt.key(primary('k'));
    rt.frame(0.2);
    assert!(rt.state.palette.is_open());
    assert!(rt.find("palette").is_some());
    rt.key(plain(Key::Escape));
    rt.frame(0.3);
    assert!(!rt.state.palette.is_open());
}

/// Every element of Quick Jump on screen now: the scrim, and everything inside its layer.
fn palette_parts(rt: &Runtime<Studio>) -> Vec<(String, f32)> {
    rt.elements()
        .into_iter()
        .filter(|e| {
            e.key.as_deref() == Some("palette-scrim") || e.path.split('/').any(|segment| segment == "palette-layer")
        })
        .map(|e| (e.key.unwrap_or_default(), e.opacity))
        .collect()
}

#[test]
fn quick_jump_opens_and_closes_whole_in_one_frame_with_no_fade() {
    let mut rt = runtime();
    let open_whole = |rt: &Runtime<Studio>, how: &str| {
        let parts = palette_parts(rt);
        for key in ["palette-scrim", "palette", "palette-head", "palette-rows", "palette-foot", "palette-row-go-general"] {
            assert!(parts.iter().any(|(k, _)| k == key), "{how}: {key} is up in the first frame");
        }
        for (key, opacity) in parts {
            assert!(opacity >= 0.999, "{how}: {key} is whole in the first frame, not fading in ({opacity})");
        }
    };
    let closed = |rt: &Runtime<Studio>, how: &str| {
        for (key, opacity) in palette_parts(rt) {
            assert!(opacity <= 0.001, "{how}: {key} is gone in the frame it closed ({opacity})");
        }
    };

    rt.key(primary('k'));
    rt.frame(0.016);
    assert!(rt.state.palette.is_open());
    open_whole(&rt, "⌘K");
    rt.key(plain(Key::Escape));
    rt.frame(0.016);
    assert!(!rt.state.palette.is_open());
    closed(&rt, "Escape");

    rt.key(primary('k'));
    rt.frame(0.016);
    rt.key(primary('k'));
    rt.frame(0.016);
    assert!(!rt.state.palette.is_open());
    closed(&rt, "⌘K again");

    rt.click("quick-jump");
    rt.frame(0.016);
    assert!(rt.state.palette.is_open(), "the sidebar's pill opens Quick Jump");
    open_whole(&rt, "the pill");
}

#[test]
fn quick_jump_takes_typing_arrows_and_enter_through_its_focused_search() {
    let mut rt = runtime();
    rt.key(primary('k'));
    rt.frame(0.1);
    rt.frame(0.2);
    rt.key(plain(Key::Text("perm".into())));
    rt.frame(0.3);
    assert_eq!(rt.state.palette.query().text, "perm", "typing lands in the search");
    rt.key(plain(Key::Down));
    rt.frame(0.4);
    rt.key(plain(Key::Up));
    rt.frame(0.5);
    rt.key(plain(Key::Enter));
    rt.frame(0.6);
    assert!(!rt.state.palette.is_open());
    assert_eq!(rt.state.pane, Pane::Permissions);
}

#[test]
fn quick_jump_drills_into_density_submenu_and_applies_choice() {
    let mut rt = runtime();
    rt.key(primary('k'));
    rt.frame(0.1);
    rt.frame(0.2);
    rt.key(plain(Key::Text("Switch density".into())));
    rt.frame(0.3);
    rt.key(plain(Key::Enter));
    rt.frame(0.4);
    assert!(rt.state.palette.is_open(), "drill-down keeps palette open");
    assert_eq!(rt.state.palette.breadcrumbs().len(), 1);
    assert!(rt.find("palette-crumb-0").is_some());

    rt.key(plain(Key::Text("vault".into())));
    rt.frame(0.5);
    rt.key(plain(Key::Enter));
    rt.frame(0.6);
    assert!(!rt.state.palette.is_open());
    assert_eq!(rt.state.profile, DensityProfile::Vault);
    assert!(!rt.state.toasts.is_empty(), "switching density fires a confirmation toast");
}

#[test]
fn primary_digits_switch_panes() {
    let mut rt = runtime();
    rt.key(primary('4'));
    rt.frame(0.1);
    assert_eq!(rt.state.pane, Pane::Permissions);
    rt.key(primary('6'));
    rt.frame(0.2);
    assert_eq!(rt.state.pane, Pane::About);
}

#[test]
fn modals_open_over_either_scrim_and_escape_closes_them() {
    let mut rt = runtime();
    for scrim in [ScrimBounds::ContentInset, ScrimBounds::Window] {
        for (kind, key) in [
            (ModalKind::Confirm, "confirm-modal"),
            (ModalKind::Form, "form-modal"),
            (ModalKind::Reference, "reference-modal"),
        ] {
            rt.update(|s, _| {
                s.scrim = scrim;
                s.open_modal(kind);
            });
            rt.frame(1.0);
            assert!(rt.find(key).is_some(), "{key} over {scrim:?}");
            rt.key(plain(Key::Escape));
            rt.frame(2.0);
            assert_eq!(rt.state.modal, None, "Escape closes {key}");
        }
    }
}

#[test]
fn sonner_toasts_stack_pulse_pause_and_run_undo_action() {
    let mut rt = runtime();
    rt.update(|s, tx| {
        s.grant_all();
        s.toast(Toast::success("All permissions granted").action("undo-permissions", "Undo"), tx);
    });
    rt.frame(0.1);
    assert!(rt.find("toast-region").is_some());
    assert!(rt.state.permissions.iter().all(|p| p.is_granted()));

    // Triggering the Undo action restores prior permissions.
    rt.update(|s, tx| s.handle_toast_action("undo-permissions", tx));
    rt.frame(0.2);
    assert!(rt.state.permissions.contains(&PermissionStatus::Required));
}

#[test]
fn inline_settings_search_jumps_and_highlights_target_row() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.go(Pane::About);
        s.search.set_query("crash");
    });
    rt.frame(0.1);
    assert!(rt.find("settings-search-results").is_some());

    let entries = state::searchable_settings();
    let hits = rt.state.search.hits(&entries);
    assert_eq!(entries[hits[0].index].row_key, "crash-reports");

    rt.update(|s, tx| {
        s.search.clear();
        s.search.flash_row("crash-reports", tx);
        s.go(Pane::General);
    });
    rt.frame(0.2);
    assert_eq!(rt.state.pane, Pane::General);
    assert!(rt.state.search.is_highlighted("crash-reports"));
    let mut tx = rune::Tx::default();
    assert!(rt.state.tick(0.2 + FLASH_SECS, &mut tx));
    assert!(!rt.state.search.is_highlighted("crash-reports"));
}

#[test]
fn feathered_disclosure_toggles_advanced_sync_rows() {
    let mut rt = runtime();
    assert!(rt.find("sync-interval").is_none());
    rt.update(|s, _| s.general.sync_advanced_open = true);
    rt.frame(0.2);
    assert!(rt.find("sync-interval").is_some());
    assert!(rt.find("conflict-policy").is_some());
}

#[test]
fn copy_button_state_reverts_after_1_2_seconds() {
    let mut rt = runtime();
    rt.update(|s, tx| s.copy_path.trigger_tx(COPY_DURATION, tx));
    assert!(rt.state.copy_path.is_copied());
    let mut tx = rune::Tx::default();
    assert!(!rt.state.tick(0.5, &mut tx));
    assert!(rt.state.copy_path.is_copied());
    assert!(rt.state.tick(COPY_DURATION + 0.05, &mut tx));
    assert!(!rt.state.copy_path.is_copied());
}

#[test]
fn permissions_walk_required_to_granted_through_a_relaunch_where_macos_needs_one() {
    let mut s = Studio::default();
    s.reset_permissions();
    s.advance_permission(0);
    assert_eq!(s.permissions[0], PermissionStatus::Granted, "the microphone needs no relaunch");
    s.advance_permission(2);
    assert_eq!(s.permissions[2], PermissionStatus::NeedsRestart);
    s.advance_permission(2);
    assert_eq!(s.permissions[2], PermissionStatus::Granted);
    s.grant_all();
    assert!(s.permissions.iter().all(|p| p.is_granted()));
}

#[test]
fn the_update_check_finds_installs_and_settles() {
    let mut rt = runtime();
    rt.update(|s, tx| s.update_action(tx));
    assert_eq!(rt.state.about.update, UpdateStatus::Checking);
    let until = rt.state.about.check_until.expect("a check is timed");
    let mut tx = rune::Tx::default();
    assert!(!rt.state.tick(until - 0.1, &mut tx));
    assert!(rt.state.tick(until, &mut tx));
    assert_eq!(rt.state.about.update, UpdateStatus::Available { version: "0.5.0".into() });
    rt.update(|s, tx| s.update_action(tx));
    assert_eq!(rt.state.about.version, "0.5.0");
    assert_eq!(rt.state.about.update, UpdateStatus::UpToDate);
}

#[test]
fn every_leaf_command_runs_without_leaving_the_palette_open() {
    let mut rt = runtime();
    let all = commands::items(&rt.state, true);
    for item in all {
        if item.submenu {
            continue;
        }
        rt.update(|s, tx| {
            s.palette.open();
            s.palette.ran(&item.id);
            commands::run(s, &item.id, tx);
            s.modal = None;
        });
        rt.frame(1.0);
        assert!(!rt.state.palette.is_open(), "{}", item.id);
    }
}

#[test]
fn next_version_bumps_the_minor() {
    assert_eq!(state::next_version("0.4.2"), "0.5.0");
    assert_eq!(state::next_version("1"), "1.1.0");
}

#[test]
fn the_sidebar_switches_read_whole_at_every_density() {
    for dark in [false, true] {
        for profile in DensityProfile::ALL {
            let p = anomaly_rune_ui::Paint::new(dark, profile, 1.0);
            let sidebar = anomaly_rune_ui::SidebarState::new(profile.metrics().sidebar_w);
            let width = chrome::sidebar_room(p, &sidebar, anomaly_rune_ui::ShellStyle::default());
            assert!(
                chrome::density_control(p, profile, width).labels_fit(p),
                "density labels cut at {profile:?} ({width} pt)"
            );
        }
    }
}

#[test]
fn primary_backslash_and_b_toggle_the_sidebar_and_its_controls_follow() {
    let mut rt = runtime();
    assert!(rt.state.sidebar.open);
    assert!(rt.find("sidebar-resize").is_some(), "an open sidebar has its resize handle");
    assert!(rt.find("sidebar-toggle").is_some());
    rt.key(primary('\\'));
    rt.frame(0.1);
    assert!(!rt.state.sidebar.open, "⌘\\ hides the sidebar");
    assert!(rt.find("sidebar-resize").is_none(), "a closed sidebar has nothing to resize");
    assert!(rt.find("sidebar-toggle").is_some(), "the toggle stays, past the traffic lights");
    rt.key(primary('b'));
    rt.frame(0.2);
    assert!(rt.state.sidebar.open, "⌘B shows it again");
}

#[test]
fn the_sidebar_resizes_within_its_bounds_and_density_resets_it() {
    let mut s = Studio::default();
    s.sidebar.set_width(10.0);
    assert_eq!(s.sidebar.width, anomaly_rune_ui::SIDEBAR_MIN);
    s.sidebar.set_width(10_000.0);
    assert_eq!(s.sidebar.width, anomaly_rune_ui::SIDEBAR_MAX);
    s.set_profile(DensityProfile::Workspace);
    assert_eq!(s.sidebar.width, DensityProfile::Workspace.metrics().sidebar_w);
}

#[test]
fn quick_jump_opens_and_closes_on_the_next_frame() {
    let mut rt = runtime();
    rt.key(primary('k'));
    rt.frame(0.016);
    assert!(rt.find("palette").is_some(), "the palette is up on the next frame");
    rt.key(plain(Key::Escape));
    rt.frame(0.032);
    assert!(rt.find("palette").is_none(), "and gone on the next frame");
}

#[test]
fn callouts_are_anomalys_own() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.1);
    for key in ["callout-info", "callout-warning", "callout-success", "callout-danger"] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    rt.update(|s, _| s.go(Pane::Permissions));
    rt.frame(0.2);
    assert!(rt.find("permissions-note").is_some());
}

#[test]
fn the_language_picker_opens_navigates_by_keyboard_and_chooses() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::General));
    rt.frame(0.5);
    assert!(rt.find("language-trigger").is_some());
    assert!(rt.find("language-listbox").is_none());

    rt.update(|s, _| {
        let options = panes::general::language_options();
        s.general.language_picker.open_from_keyboard(&options, Some("en"));
    });
    rt.frame(1.0);
    assert!(rt.find("language-listbox").is_some(), "the listbox mounts while open");
    rt.key(plain(Key::Down));
    rt.frame(1.1);
    assert_eq!(rt.state.general.language_picker.highlighted(), 1);
    rt.key(plain(Key::Enter));
    rt.frame(2.0);
    assert_eq!(rt.state.general.language, 1, "Enter chooses Deutsch");
    assert!(!rt.state.general.language_picker.is_open());
    assert!(rt.find("language-listbox").is_none(), "it closes after choosing");
}

#[test]
fn the_form_modal_picker_closes_on_escape_without_closing_the_modal() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.open_modal(ModalKind::Form);
        s.form.visibility_picker.open_from_keyboard(&panes::modals::visibility_options(), Some("team"));
    });
    rt.frame(1.0);
    assert!(rt.find("visibility-listbox").is_some());
    rt.key(plain(Key::End));
    rt.frame(1.1);
    assert_eq!(rt.state.form.visibility_picker.highlighted(), 2, "End skips the disabled last option");
    rt.key(plain(Key::Escape));
    rt.frame(2.0);
    assert!(!rt.state.form.visibility_picker.is_open());
    assert_eq!(rt.state.modal, Some(ModalKind::Form), "Escape closed only the picker");
}
#[test]
fn appearance_controls_change_state_live() {
    let mut rt = runtime_sized((860.0, 2400.0));
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.1);
    for key in ["button-contrast", "button-disabled", "control-switch", "control-segmented", "scale-slider", "control-checkbox"] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    let before = rt.state.controls.clone();
    rt.click("control-switch-title");
    assert_eq!(rt.state.controls.switch, before.switch, "the switch row's title is inert");
    rt.click("control-switch");
    assert_eq!(rt.state.controls.switch, before.switch, "so is the row around the switch");
    rt.click("control-switch/switch");
    assert_ne!(rt.state.controls.switch, before.switch, "the switch itself flips");
    rt.click("control-checkbox");
    assert_ne!(rt.state.controls.checked, before.checked, "the checkbox flips");
}

#[test]
fn grant_all_ends_on_the_row_buttons_rail() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::Permissions));
    rt.frame(0.1);
    let (ghost, _) = rt.presented("permissions-accessory").expect("Grant all is drawn");
    // The first row's own button: Microphone starts granted, so it is Accessibility's Allow….
    let (action, _) = rt.presented("action-btn").expect("a row button");
    let padding = anomaly_rune_ui::ButtonSize::Small.padding_x();
    let label_end = ghost[0] + ghost[2] - padding;
    let rail = action[0] + action[2];
    assert!((label_end - rail).abs() < 0.5, "Grant all's label ends at {label_end}, the row buttons at {rail}");
}

#[test]
fn the_general_header_menu_opens_chooses_and_answers_with_a_toast() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::General));
    rt.frame(0.1);
    assert!(rt.find(actions::MORE_KEY).is_some(), "General has a header menu button");
    assert!(rt.find("general-actions-menu").is_none());

    rt.click(actions::MORE_KEY);
    rt.frame(0.2);
    assert!(rt.state.general_menu.is_open());
    assert!(rt.find("general-actions-menu").is_some(), "the menu mounts while open");
    rt.key(plain(Key::Down));
    rt.key(plain(Key::Enter));
    rt.frame(0.3);
    assert!(!rt.state.general_menu.is_open(), "choosing closes the menu");
    assert_eq!(rt.state.toasts.len(), 1, "Export settings answers with a toast");

    rt.update(|s, _| s.general.sync = false);
    rt.update(|s, tx| actions::run(s, actions::RESET, tx));
    assert!(rt.state.general.sync, "Reset puts General back to its defaults");
    rt.update(|s, tx| s.handle_toast_action("undo-general", tx));
    assert!(!rt.state.general.sync, "Undo restores what Reset replaced");

    rt.update(|s, _| s.go(Pane::About));
    rt.frame(0.4);
    assert!(rt.find(actions::MORE_KEY).is_none(), "the menu belongs to General's header");
}

#[test]
fn shift_primary_e_exports_from_anywhere() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::Shortcuts));
    rt.frame(0.1);
    let mut ev = primary('e');
    ev.mods.shift = true;
    rt.key(ev);
    rt.frame(0.2);
    assert_eq!(rt.state.toasts.len(), 1);
}

#[test]
fn every_library_component_is_on_screen() {
    let mut rt = runtime_sized((860.0, 2400.0));
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.1);
    for key in ["pill-connected", "pill-syncing", "pill-required", "pill-offline", "pill-beta", "empty-workspaces", "empty-create"] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    assert!(rt.find("count").is_some(), "the sidebar's Permissions count is a status pill");
}

#[test]
fn delete_asks_once_in_place_then_answers_with_a_toast() {
    let mut rt = runtime_sized((860.0, 2400.0));
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.1);
    assert!(rt.find("button-delete").is_some());
    rt.click("button-delete");
    rt.frame(0.2);
    assert!(rt.state.controls.delete_confirm.is_armed(), "the first press arms it");
    assert!(rt.state.toasts.is_empty(), "and deletes nothing yet");
    rt.click("button-delete");
    rt.frame(0.3);
    assert!(!rt.state.controls.delete_confirm.is_armed(), "the second press confirms and rests it");
    assert_eq!(rt.state.toasts.len(), 1, "Item deleted");
}

#[test]
fn an_armed_delete_relaxes_on_its_own_and_idles_without_frames() {
    let mut rt = runtime_sized((860.0, 2400.0));
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.1);
    rt.click("button-delete");
    let mut tx = rune::Tx::default();
    let anomaly_rune_ui::ConfirmState::Armed { until } = rt.state.controls.delete_confirm else {
        panic!("the first press arms it");
    };
    assert!(!rt.state.tick(until - ARMED_SECS / 2.0, &mut tx), "armed and waiting asks for nothing");
    assert!(rt.state.tick(until, &mut tx), "running out relaxes it");
    assert!(!rt.state.controls.delete_confirm.is_armed());
    assert!(!rt.state.tick(until + 1.0, &mut tx), "and then the window idles");
    assert!(rt.state.toasts.is_empty(), "nothing was deleted");
}

#[test]
fn renaming_to_nothing_keeps_the_form_open_and_says_why_under_the_field() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.open_modal(ModalKind::Form);
        s.form.name = rune::TextEdit::new("   ");
    });
    rt.frame(1.0);
    assert!(rt.find("name-error").is_some(), "the error's slot sits under the field");
    assert!(rt.find("message").is_none(), "and shows nothing while untouched");
    rt.click("save");
    rt.frame(1.5);
    assert_eq!(rt.state.modal, Some(ModalKind::Form), "an empty name doesn't close the form");
    assert_eq!(rt.state.form.name_error, Some(panes::modals::NAME_REQUIRED));
    assert!(rt.find("message").is_some(), "the error folds open under the name");
    assert!(rt.state.toasts.is_empty());

    rt.update(|s, _| {
        s.form.name = rune::TextEdit::new("Atlas 2");
        s.form_name_edited();
    });
    rt.frame(2.0);
    assert_eq!(rt.state.form.name_error, None, "a name clears the error as it's typed");
    rt.click("save");
    rt.frame(2.5);
    assert_eq!(rt.state.modal, None, "a named workspace saves and closes");
    assert_eq!(rt.state.toasts.len(), 1);
}

#[test]
fn typing_into_the_empty_name_field_clears_its_error() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.open_modal(ModalKind::Form);
        s.form.name = rune::TextEdit::new("");
        s.form.name_error = Some(panes::modals::NAME_REQUIRED);
    });
    rt.frame(1.0);
    rt.update(|_, tx| tx.focus("name-field", true));
    rt.frame(1.1);
    rt.key(plain(Key::Text("A".into())));
    rt.frame(1.2);
    assert_eq!(rt.state.form.name.text, "A");
    assert_eq!(rt.state.form.name_error, None, "the field's own edit clears the error");
}

#[test]
fn clicking_a_control_never_lights_a_focus_ring_but_tab_does() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::Modals));
    rt.frame(0.1);
    assert_eq!(rt.state.scrim, ScrimBounds::Window, "a modal dims the whole window by default");
    rt.click("scrim-control-0");
    rt.frame(0.2);
    assert_eq!(rt.state.scrim, ScrimBounds::ContentInset, "the click picks");
    assert!(!rt.has_focus(), "but takes no focus, so no ring flashes");
    rt.key(plain(Key::Tab));
    rt.frame(0.3);
    assert!(rt.has_focus(), "Tab still walks focus");
}

#[test]
fn the_pane_header_rule_appears_once_the_body_scrolls() {
    let mut rt = runtime();
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.0);
    let rule = |rt: &Runtime<Studio>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("header-rule")).map(|e| e.opacity);
    assert_eq!(rule(&rt), Some(0.0), "at rest the header and body are one sheet");
    rt.update(|_, tx| tx.scroll_to_y("body", 240.0));
    for at in 1..=30 {
        rt.frame(at as f64 / 60.0);
    }
    assert_eq!(rule(&rt), Some(1.0), "scrolled, a hairline separates the header");
}

/// One 60 Hz frame.
const TICK: f64 = 1.0 / 60.0;

/// A tall window, so every section of a pane is on screen and drawn.
fn tall_runtime() -> Runtime<Studio> {
    runtime_sized((WINDOW.size.0, 1600.0))
}

/// The drawn rect and opacity of the element keyed `part` inside the row keyed `row`, exiting
/// or not.
fn part_of(rt: &Runtime<Studio>, row: &str, part: &str) -> Option<([f32; 4], f32)> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(part) && e.path.split('/').any(|segment| segment == row))
        .map(|e| (e.rect, e.opacity))
}

#[test]
fn grant_all_and_reset_land_every_row_in_the_frame_they_are_pressed() {
    let mut rt = tall_runtime();
    rt.update(|s, _| {
        s.go(Pane::Permissions);
        s.reset_permissions();
    });
    rt.settle_all();
    rt.frame(TICK);
    let rows = ["microphone", "accessibility", "screen", "notifications"];
    let right = |r: [f32; 4]| r[0] + r[2];
    // Whole, or gone (a part that left may linger one frame, invisible and inert).
    let whole = |rt: &Runtime<Studio>, row: &str, part: &str| {
        let (rect, opacity) = part_of(rt, row, part).unwrap_or_else(|| panic!("{row}/{part} is drawn"));
        assert!(opacity >= 0.999, "{row}/{part} is whole at once, not fading ({opacity})");
        rect
    };
    let gone = |rt: &Runtime<Studio>, row: &str, part: &str| {
        let left = part_of(rt, row, part).map_or(0.0, |(_, opacity)| opacity);
        assert!(left <= 0.001, "{row}/{part} is gone at once, not fading ({left})");
    };

    let mut rail = None;
    for row in rows {
        // The pending status reads with the row's name, just after its title.
        let title = whole(&rt, row, &format!("{row}-title"));
        let status = whole(&rt, row, "pending-status");
        let gap = status[0] - right(title);
        assert!((gap - 8.0).abs() <= 0.5, "{row}: status sits 8 pt after the title, not {gap}");
        assert!((status[1] + status[3] / 2.0 - (title[1] + title[3] / 2.0)).abs() <= 1.0, "{row}: on the title's line");
        // The right rail holds only the action, every row ending on one edge.
        let col = right(whole(&rt, row, "action-col"));
        assert!((right(whole(&rt, row, "action-btn")) - col).abs() <= 1.0, "{row}: the button ends on the rail");
        let rail = *rail.get_or_insert(col);
        assert!((col - rail).abs() <= 0.5, "{row}: one rail down the card ({col} vs {rail})");
    }
    let rail = rail.unwrap_or_default();

    rt.click("permissions-accessory");
    assert!(rt.state.permissions.iter().all(|p| p.is_granted()), "Grant all grants everything");
    rt.frame(TICK);
    for row in rows {
        let mark = whole(&rt, row, "granted-mark");
        for part in ["granted-check", "granted-label"] {
            whole(&rt, row, part);
        }
        assert!((right(mark) - rail).abs() <= 1.0, "{row}'s check ends on the rail");
        gone(&rt, row, "pending-status");
        gone(&rt, row, "action-btn");
    }

    rt.click("permissions-accessory");
    assert!(rt.state.permissions.iter().all(|p| !p.is_granted()), "Reset takes them all back");
    rt.frame(TICK);
    for row in rows {
        for part in ["pending-status", "status-label", "action-btn", "label"] {
            whole(&rt, row, part);
        }
        gone(&rt, row, "granted-mark");
    }
}

#[test]
fn the_update_status_dissolves_in_place_through_a_whole_check() {
    let mut rt = tall_runtime();
    rt.update(|s, _| s.go(Pane::About));
    rt.settle_all();
    rt.frame(TICK);
    let rect = |rt: &Runtime<Studio>, key: &str| rt.presented(key).map(|(r, _)| r).unwrap_or_else(|| panic!("{key} is drawn"));
    let slot = rect(&rt, "about-update-status-slot");
    let title = rect(&rt, "update-status-title");
    let links = rect(&rt, "links/card");
    assert!(rt.find("status-up-to-date").is_some());

    let check = |rt: &mut Runtime<Studio>, from: &str, to: &str| {
        let mut crossed = false;
        for _ in 0..30 {
            rt.frame(TICK);
            for key in ["about-update-status-slot", "update-status-title", "links/card"] {
                let now = rect(rt, key);
                let was = match key {
                    "about-update-status-slot" => slot,
                    "update-status-title" => title,
                    _ => links,
                };
                assert!(now[0] == was[0] && (now[1] - was[1]).abs() < 0.1 && (now[3] - was[3]).abs() < 0.1, "{key} moved: {was:?} → {now:?}");
            }
            for key in [from, to] {
                // Its leading edge and its middle line stay put; only the blur-replace's slight
                // breath about that edge changes its size.
                if let Some((r, _)) = rt.presented(key) {
                    let middle = (r[1] + r[3] / 2.0) - (slot[1] + slot[3] / 2.0);
                    assert!((r[0] - slot[0]).abs() < 0.5 && middle.abs() < 0.5, "{key} left the slot: {r:?} vs {slot:?}");
                }
            }
            let old = rt.presented(from).map_or(0.0, |(_, o)| o);
            let new = rt.presented(to).map_or(0.0, |(_, o)| o);
            crossed |= old > 0.0 && old < 1.0 && new > 0.0 && new < 1.0;
        }
        assert!(crossed, "{from} dissolves into {to}");
        assert!(rt.find(from).is_none() && rt.find(to).is_some(), "{to} is left standing");
    };

    rt.click("update-action");
    assert_eq!(rt.state.about.update, UpdateStatus::Checking);
    check(&mut rt, "status-up-to-date", "status-checking");

    // The check's timer, animated as a wake that means its motion.
    rt.update(|s, tx| {
        tx.animated();
        let until = s.about.check_until.expect("a check is timed");
        s.tick(until, tx);
    });
    assert!(matches!(rt.state.about.update, UpdateStatus::Available { .. }));
    check(&mut rt, "status-checking", "status-ready");

    rt.click("update-action");
    assert_eq!(rt.state.about.update, UpdateStatus::UpToDate);
    check(&mut rt, "status-ready", "status-up-to-date");
}

#[test]
fn whats_new_folds_open_and_shut_with_the_card_and_links_in_lockstep() {
    let mut rt = tall_runtime();
    rt.update(|s, _| s.go(Pane::About));
    rt.settle_all();
    rt.frame(TICK);
    let rect = |rt: &Runtime<Studio>, key: &str| rt.presented(key).map(|(r, _)| r).unwrap_or_else(|| panic!("{key} is drawn"));
    let measure = |rt: &Runtime<Studio>| {
        let card = rect(rt, "updates/card");
        let fold = rect(rt, "whats-new-fold");
        (card[1] + card[3], rect(rt, "links/card")[1], fold[1] + fold[3])
    };
    let (bottom0, links0, _) = measure(&rt);
    let gap = links0 - bottom0;

    let run = |rt: &mut Runtime<Studio>, opening: bool| {
        rt.click("whats-new-trigger");
        assert_eq!(rt.state.about.release_notes_open, opening);
        assert!(!rt.has_focus(), "a click lights no focus ring");
        let (mut bottom, mut links, _) = measure(rt);
        let start = links;
        for frame in 0..30 {
            rt.frame(TICK);
            let (b, l, fold) = measure(rt);
            let step = if opening { l - links } else { links - l };
            assert!(step >= -0.1, "frame {frame}: Links turned back ({links} → {l})");
            assert!(((l - b) - gap).abs() < 0.5, "frame {frame}: the card's bottom and Links drifted apart ({b}, {l})");
            assert!(fold <= b + 0.5, "frame {frame}: the fold ({fold}) shows below its card ({b})");
            let card_step = if opening { b - bottom } else { bottom - b };
            assert!(card_step >= -0.1, "frame {frame}: the card's bottom turned back ({bottom} → {b})");
            (bottom, links) = (b, l);
        }
        let travel = (links - start).abs();
        assert!(travel > 40.0, "the fold moved Links by {travel}");
        rt.settle_all();
        rt.frame(TICK);
    };
    run(&mut rt, true);
    assert!(rt.find("note-toasts").is_some(), "the notes are open");
    run(&mut rt, false);
    assert!(rt.find("note-toasts").is_none(), "and shut again");
    let (bottom, links, _) = measure(&rt);
    assert!((bottom - bottom0).abs() < 0.5 && (links - links0).abs() < 0.5, "closing lands where it began");
}