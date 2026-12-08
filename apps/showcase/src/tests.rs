use anomaly_rune_ui::{DensityProfile, PermissionStatus, ScrimBounds, UpdateStatus};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::*;

fn runtime() -> Runtime<Studio> {
    let mut rt = app().headless_runtime(WINDOW.size, Env::new(false, 2.0));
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

#[test]
fn quick_jump_runs_the_highlighted_command() {
    let mut rt = runtime();
    rt.update(|s, _| s.palette.open());
    rt.frame(0.1);
    rt.update(|s, _| {
        s.palette.query = rune::TextEdit::new("permis");
        s.palette.query.focused = true;
        s.palette.query_changed();
    });
    rt.frame(0.2);
    let items = commands::items(&rt.state, true);
    let first = rt.state.palette.hits(&items).first().map(|h| items[h.item].id.clone());
    assert_eq!(first.as_deref(), Some("go-permissions"));
    rt.update(|s, tx| {
        commands::run(s, "go-permissions", tx);
        s.palette.ran("go-permissions");
    });
    rt.frame(0.3);
    assert_eq!(rt.state.pane, Pane::Permissions);
    assert!(!rt.state.palette.is_open());
    assert_eq!(rt.state.palette.recents(), ["go-permissions"]);
}

#[test]
fn quick_jump_takes_typing_arrows_and_enter_through_its_focused_search() {
    let mut rt = runtime();
    rt.key(primary('k'));
    rt.frame(0.1);
    rt.frame(0.2);
    rt.key(plain(Key::Text("perm".into())));
    rt.frame(0.3);
    assert_eq!(rt.state.palette.query.text, "perm", "typing lands in the search");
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
        for (kind, key) in [(ModalKind::Confirm, "confirm-modal"), (ModalKind::Form, "form-modal"), (ModalKind::Reference, "reference-modal")] {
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
    assert!(!rt.state.tick(until - 0.1));
    assert!(rt.state.tick(until));
    assert_eq!(rt.state.about.update, UpdateStatus::Available { version: "0.5.0".into() });
    rt.update(|s, tx| s.update_action(tx));
    assert_eq!(rt.state.about.version, "0.5.0");
    assert_eq!(rt.state.about.update, UpdateStatus::UpToDate);
}

#[test]
fn every_command_runs_without_leaving_the_palette_open() {
    let mut rt = runtime();
    let ids: Vec<String> = commands::items(&rt.state, true).into_iter().map(|i| i.id).collect();
    assert!(ids.len() >= 20, "{} commands", ids.len());
    for id in ids {
        rt.update(|s, tx| {
            s.palette.open();
            s.palette.ran(&id);
            commands::run(s, &id, tx);
            s.modal = None;
        });
        rt.frame(1.0);
        assert!(!rt.state.palette.is_open(), "{id}");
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
            let width = chrome::sidebar_room(p);
            assert!(chrome::density_control(profile, width).labels_fit(p.k), "density labels cut at {profile:?} ({width} pt)");
        }
    }
}
