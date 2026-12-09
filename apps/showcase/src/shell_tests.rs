//! Anomaly Studio in every shell: each pane in both appearances, the sidebar open and collapsed,
//! the compact top bar, and the live switches in the Appearance pane and ⌘K.

use anomaly_rune_ui::{DensityProfile, Paint, SIDEBAR_MAX, SIDEBAR_MIN, ShellStyle};
use rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};

use super::*;

fn runtime_sized(size: (f32, f32)) -> Runtime<Studio> {
    let mut rt = app().headless_runtime(size, Env::new(false, 2.0));
    rt.frame(0.0);
    rt
}

fn settle(rt: &mut Runtime<Studio>) {
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(3.0);
}

fn info(rt: &Runtime<Studio>, key: &str) -> Option<ElementInfo> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn rect(rt: &Runtime<Studio>, key: &str) -> [f32; 4] {
    match info(rt, key) {
        Some(found) => found.rect,
        None => panic!("no element keyed {key}"),
    }
}

fn primary(c: char) -> KeyEvent {
    KeyEvent { key: Key::Command(c), mods: Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), ..Mods::default() } }
}

fn plain(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

#[test]
fn every_pane_renders_in_every_shell_both_appearances_open_and_collapsed() {
    let mut rt = runtime_sized(WINDOW.size);
    for style in ShellStyle::ALL {
        for dark in [false, true] {
            for open in [true, false] {
                for pane in Pane::ALL {
                    rt.update(|s, _| {
                        s.shell = style;
                        s.dark = Some(dark);
                        s.sidebar.open = open;
                        s.go(pane);
                    });
                    rt.frame(0.5);
                    let case = format!("{style:?} dark {dark} open {open} {pane:?}");
                    assert!(info(&rt, &format!("pane-{}", pane.key())).is_some(), "{case}");
                    assert!(info(&rt, "sidebar-toggle").is_some(), "{case}");
                    assert_eq!(info(&rt, "sidebar-resize").is_some(), open, "{case}");
                    assert_eq!(info(&rt, "island").is_some(), style == ShellStyle::FloatingSidebar, "{case}");
                    assert_eq!(info(&rt, "sidebar-seam").is_some(), style == ShellStyle::FlushHairline, "{case}");
                }
            }
        }
    }
}

#[test]
fn the_sidebar_foot_sits_under_the_list_and_inside_the_window_in_every_shell() {
    for style in ShellStyle::ALL {
        for profile in DensityProfile::ALL {
            let mut rt = runtime_sized(WINDOW.size);
            rt.update(|s, _| {
                s.shell = style;
                s.set_profile(profile);
            });
            settle(&mut rt);
            let last = rect(&rt, "nav-about");
            let foot = rect(&rt, "switches");
            let version = rect(&rt, "version");
            let case = format!("{style:?} {profile:?}");
            assert!(foot[1] >= last[1] + last[3] - 0.01, "{case}: the foot clears the list ({foot:?} under {last:?})");
            assert!(version[1] + version[3] <= WINDOW.size.1 - 8.0, "{case}: the version sits inside the window");
            let room = rt.state.sidebar.room_in(Paint::new(false, profile, 2.0), style);
            let density = rect(&rt, "density-switch");
            assert!((density[2] - room).abs() < 0.01, "{case}: the density switch takes the sidebar's room");
        }
    }
}

#[test]
fn every_shell_folds_into_the_compact_top_bar_below_800() {
    for size in [(680.0, 580.0), (520.0, 580.0)] {
        let mut rt = runtime_sized(size);
        for style in ShellStyle::ALL {
            for dark in [false, true] {
                rt.update(|s, _| {
                    s.shell = style;
                    s.dark = Some(dark);
                });
                rt.frame(0.5);
                let case = format!("{style:?} dark {dark} at {size:?}");
                assert!(info(&rt, "topbar").is_some() && info(&rt, "sidebar").is_none(), "{case}");
                // Rows stack once the pane's body, not the window, is under 520 pt.
                let stacked = rect(&rt, "body")[2] < 520.0;
                assert_eq!(info(&rt, "stacked-controls").is_some(), stacked, "{case}");
                assert_eq!(info(&rt, "island").is_some(), style == ShellStyle::FloatingSidebar, "{case}");
                assert_eq!(info(&rt, "topbar-seam").is_some(), style == ShellStyle::FlushHairline, "{case}");
                assert!(info(&rt, "compact-appearance").is_some(), "{case}");
            }
        }
    }
}

#[test]
fn the_sidebar_drags_to_its_bounds_and_toggles_in_every_shell() {
    for style in ShellStyle::ALL {
        let mut rt = runtime_sized(WINDOW.size);
        rt.update(|s, _| s.shell = style);
        settle(&mut rt);
        let handle = rect(&rt, "sidebar-resize");
        let (x, y) = (handle[0] + handle[2] / 2.0, handle[1] + handle[3] / 2.0);
        rt.pointer_down(x, y);
        rt.frame(0.05);
        rt.pointer_move(x + 1_000.0, y);
        rt.frame(0.05);
        assert_eq!(rt.state.sidebar.width, SIDEBAR_MAX, "{style:?}");
        rt.pointer_move(x - 1_000.0, y);
        rt.frame(0.05);
        let floor = style.sidebar_min(Paint::new(false, rt.state.profile, 2.0));
        assert_eq!(rt.state.sidebar.width, floor, "{style:?}");
        assert!(floor >= SIDEBAR_MIN);
        rt.pointer_up(x - 1_000.0, y);
        settle(&mut rt);
        rt.key(primary('\\'));
        settle(&mut rt);
        assert!(!rt.state.sidebar.open, "{style:?}: ⌘\\ hides the sidebar");
        let toggle = rect(&rt, "sidebar-toggle");
        let title = rect(&rt, "pane-title");
        assert!(toggle[0] > anomaly_rune_ui::settings::TRAFFIC_LIGHTS_END, "{style:?}: the toggle clears the lights");
        assert!(title[0] >= toggle[0] + toggle[2] + 12.0, "{style:?}: the title clears the toggle");
        rt.key(primary('b'));
        settle(&mut rt);
        assert!(rt.state.sidebar.open, "{style:?}: ⌘B shows it again");
    }
}

#[test]
fn the_appearance_panes_shell_switch_picks_live() {
    let mut rt = runtime_sized(WINDOW.size);
    rt.update(|s, _| s.go(Pane::Appearance));
    rt.frame(0.1);
    assert_eq!(rt.state.shell, ShellStyle::FloatingPanel, "the showcase opens on the floating panel");
    for style in [ShellStyle::FloatingSidebar, ShellStyle::FlushHairline, ShellStyle::FloatingPanel] {
        rt.click(&format!("shell-switch-{}", style.index()));
        rt.frame(0.1);
        assert_eq!(rt.state.shell, style);
        assert_eq!(info(&rt, "island").is_some(), style == ShellStyle::FloatingSidebar);
    }
}

#[test]
fn quick_jump_drills_into_switch_shell_and_applies_each_choice() {
    let mut rt = runtime_sized(WINDOW.size);
    for (query, style) in [("island", ShellStyle::FloatingSidebar), ("hairline", ShellStyle::FlushHairline), ("panel", ShellStyle::FloatingPanel)] {
        rt.key(primary('k'));
        rt.frame(0.1);
        rt.key(plain(Key::Text("Switch shell".into())));
        rt.frame(0.1);
        rt.key(plain(Key::Enter));
        rt.frame(0.1);
        assert!(rt.state.palette.is_open(), "the drill-down keeps the palette open");
        assert_eq!(rt.state.palette.breadcrumbs().len(), 1);
        rt.key(plain(Key::Text(query.into())));
        rt.frame(0.1);
        rt.key(plain(Key::Enter));
        rt.frame(0.1);
        assert!(!rt.state.palette.is_open(), "{query}: choosing closes the palette");
        assert_eq!(rt.state.shell, style, "{query}");
        assert!(!rt.state.toasts.is_empty(), "{query}: a toast confirms it");
    }
}

#[test]
fn the_shell_step_lists_every_shell_and_marks_the_current_one() {
    for current in ShellStyle::ALL {
        let step = commands::shell_step(current);
        assert_eq!(step.items.len(), ShellStyle::ALL.len());
        for (item, style) in step.items.iter().zip(ShellStyle::ALL) {
            assert_eq!(item.id, commands::shell_id(style));
            assert_eq!(item.subtitle.as_deref() == Some("Current"), style == current, "{}", item.id);
        }
    }
}
