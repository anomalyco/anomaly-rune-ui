//! The shell in every [`ShellStyle`], drawn headless: open and collapsed, wide and compact, in
//! both appearances, with the sidebar dragged to its bounds.

use rune::{App, AppSpec, Cx, El, ElementInfo, Env, Runtime, col, text};
use rune_theme_opencode::icons;

use super::*;
use crate::settings::shell_style::ISLAND_RADIUS;
use crate::settings::sidebar::{COLLAPSED_SLOT, SIDEBAR_MAX, SIDEBAR_MIN};
use crate::settings::{NavItem, nav_group};
use crate::theme::DensityProfile;

const WIDE: (f32, f32) = (980.0, 680.0);
const NARROW: (f32, f32) = (680.0, 580.0);

struct Host {
    style: ShellStyle,
    dark: bool,
    sidebar: SidebarState,
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let p = Paint::from_cx(cx, Some(s.dark), DensityProfile::Utility);
    let item = |key: &str, title: &str, on: bool| NavItem::new(key, &icons::INFO, title).selected(on).shell(s.style).build(p);
    let room = s.sidebar.room_in(p, s.style);
    SettingsShell::new("General", col().key("page").child(text("Body")))
        .style(s.style)
        .nav([nav_group(p, "group", "Settings"), item("nav-general", "General", true), item("nav-about", "About", false)])
        .foot(el().key("foot-probe").w(room).h(20.0))
        .compact_foot(el().key("compact-probe").w(40.0).h(20.0))
        .sidebar(&s.sidebar, |s: &mut Host| &mut s.sidebar)
        .build(p)
}

fn runtime(style: ShellStyle, dark: bool, open: bool, size: (f32, f32)) -> Runtime<Host> {
    let init = || Host { style: ShellStyle::default(), dark: false, sidebar: SidebarState::new(DensityProfile::Utility.metrics().sidebar_w) };
    let spec = AppSpec::new("shell", size, init, view);
    let mut rt = App::new(spec).headless_runtime(size, Env::new(dark, 2.0));
    rt.update(|s, _| {
        s.style = style;
        s.dark = dark;
        s.sidebar.open = open;
    });
    settle(&mut rt);
    rt
}

/// Runs the view and lands every spring.
fn settle(rt: &mut Runtime<Host>) {
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(3.0);
}

fn info(rt: &Runtime<Host>, key: &str) -> Option<ElementInfo> {
    rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn rect(rt: &Runtime<Host>, key: &str) -> [f32; 4] {
    match info(rt, key) {
        Some(found) => found.rect,
        None => panic!("no element keyed {key}"),
    }
}

fn every_case() -> impl Iterator<Item = (ShellStyle, bool, bool)> {
    ShellStyle::ALL.into_iter().flat_map(|style| [false, true].into_iter().flat_map(move |dark| [true, false].map(|open| (style, dark, open))))
}

#[test]
fn every_style_draws_its_own_frame_in_both_appearances_open_and_collapsed() {
    for (style, dark, open) in every_case() {
        let rt = runtime(style, dark, open, WIDE);
        let case = format!("{style:?} dark {dark} open {open}");
        assert!(info(&rt, "sidebar").is_some() && info(&rt, "topbar").is_none(), "{case}");
        assert!(info(&rt, "pane-title").is_some() && info(&rt, "sidebar-toggle").is_some(), "{case}");
        assert_eq!(info(&rt, "island").is_some(), style == ShellStyle::FloatingSidebar, "{case}");
        assert_eq!(info(&rt, "sidebar-seam").is_some(), style == ShellStyle::FlushHairline, "{case}");
        assert_eq!(info(&rt, "sidebar-resize").is_some(), open, "{case}: only an open sidebar resizes");
        let panel = rect(&rt, "panel");
        let full_bleed = style != ShellStyle::FloatingPanel;
        // The pane runs to the window's top, right and bottom edges unless it floats.
        let edge = if full_bleed { 0.0 } else { PANEL_INSET };
        assert_eq!(panel[1], edge, "{case}: top");
        assert_eq!(panel[0] + panel[2], WIDE.0 - edge, "{case}: right");
        assert_eq!(panel[1] + panel[3], WIDE.1 - edge, "{case}: bottom");
    }
}

#[test]
fn the_island_floats_inset_and_frames_the_lights_and_its_toggle() {
    for dark in [false, true] {
        let rt = runtime(ShellStyle::FloatingSidebar, dark, true, WIDE);
        let w = rt.state.sidebar.width;
        let island = rect(&rt, "island");
        assert_eq!(island, [ISLAND_INSET, ISLAND_INSET, w - ISLAND_INSET, WIDE.1 - 2.0 * ISLAND_INSET]);
        assert_eq!(info(&rt, "island").map(|e| e.radius), Some(ISLAND_RADIUS));
        // The lights (19..85 across, 25..39 down) sit inside, clear of every edge.
        assert!(island[0] < 19.0 - 8.0 && island[1] < 25.0 - 8.0);
        let toggle = rect(&rt, "sidebar-toggle");
        assert!(toggle[0] > TRAFFIC_LIGHTS_END && toggle[1] > island[1], "{toggle:?}");
        assert!(toggle[0] + toggle[2] <= island[0] + island[2] - 8.0, "{toggle:?} inside {island:?}");
        let probe = rect(&rt, "foot-probe");
        assert!(probe[0] >= island[0] + 8.0 && probe[0] + probe[2] <= island[0] + island[2] - 8.0, "{probe:?}");
        assert!(probe[1] + probe[3] <= island[1] + island[3] - 8.0, "the foot sits inside the island");
    }
}

#[test]
fn foot_controls_sized_to_room_never_cross_the_sidebars_edge() {
    for style in ShellStyle::ALL {
        for width in [SIDEBAR_MIN, SIDEBAR_MAX] {
            let mut rt = runtime(style, true, true, WIDE);
            rt.update(|s, _| s.sidebar.set_width(width));
            settle(&mut rt);
            let probe = rect(&rt, "foot-probe");
            let p = Paint::new(true, DensityProfile::Utility, 2.0);
            let (_, right) = style.sidebar_px(p);
            let drawn = width.max(style.sidebar_min(p));
            assert!((probe[0] + probe[2] - (drawn - right)).abs() < 0.01, "{style:?} at {width}: {probe:?}");
            let sidebar = rect(&rt, "sidebar");
            assert_eq!(sidebar[2], drawn, "{style:?}: drawn no narrower than its floor");
        }
    }
}

#[test]
fn the_collapsed_toggle_clears_the_lights_and_the_title_clears_it_in_every_style() {
    for (style, dark, _) in every_case() {
        let mut rt = runtime(style, dark, true, WIDE);
        rt.click("sidebar-toggle");
        settle(&mut rt);
        assert!(!rt.state.sidebar.open, "{style:?}: the toggle hides the sidebar");
        let toggle = rect(&rt, "sidebar-toggle");
        assert!(toggle[0] > TRAFFIC_LIGHTS_END && toggle[0] + toggle[2] <= 18.0 + COLLAPSED_SLOT, "{style:?}: {toggle:?}");
        let title = rect(&rt, "pane-title");
        assert!(title[0] >= toggle[0] + toggle[2] + 12.0, "{style:?}: title at {} past the toggle", title[0]);
        if let Some(island) = info(&rt, "island") {
            let right = island.rect[0] + island.rect[2];
            assert!(right <= 0.01 - ISLAND_CLEAR, "{style:?}: the island left with its shadow ({right})");
        }
        rt.click("sidebar-toggle");
        settle(&mut rt);
        assert!(rt.state.sidebar.open, "{style:?}: and shows it again");
    }
}

#[test]
fn dragging_the_seam_resizes_within_bounds_in_every_style() {
    for style in ShellStyle::ALL {
        let mut rt = runtime(style, true, true, WIDE);
        let w = rt.state.sidebar.width;
        let handle = rect(&rt, "sidebar-resize");
        let (x, y) = (handle[0] + handle[2] / 2.0, handle[1] + handle[3] / 2.0);
        assert!(x >= w - 0.01 - 4.0 && x <= w + PANEL_INSET, "{style:?}: the handle sits on the seam at {x}");
        rt.pointer_down(x, y);
        rt.frame(0.1);
        rt.pointer_move(x + 40.0, y);
        rt.frame(0.2);
        assert!((rt.state.sidebar.width - (w + 40.0)).abs() < 0.5, "{style:?}: follows 1:1");
        rt.pointer_move(x + 1_000.0, y);
        rt.frame(0.3);
        assert_eq!(rt.state.sidebar.width, SIDEBAR_MAX, "{style:?}");
        rt.pointer_move(x - 1_000.0, y);
        rt.frame(0.4);
        let floor = style.sidebar_min(Paint::new(true, DensityProfile::Utility, 2.0));
        assert_eq!(rt.state.sidebar.width, floor, "{style:?}");
        rt.pointer_up(x - 1_000.0, y);
        rt.frame(0.5);
        assert!(!rt.state.sidebar.is_dragging());
    }
}

#[test]
fn every_style_collapses_into_a_compact_top_bar_below_800() {
    for (style, dark, _) in every_case() {
        let rt = runtime(style, dark, true, NARROW);
        let case = format!("{style:?} dark {dark}");
        assert!(info(&rt, "topbar").is_some() && info(&rt, "sidebar").is_none(), "{case}");
        assert!(info(&rt, "nav-general").is_some() && info(&rt, "nav-about").is_some(), "{case}");
        assert_eq!(info(&rt, "topbar-seam").is_some(), style == ShellStyle::FlushHairline, "{case}");
        assert_eq!(info(&rt, "island").is_some(), style == ShellStyle::FloatingSidebar, "{case}");
        let bar = rect(&rt, "topbar");
        let panel = rect(&rt, "panel");
        assert!(panel[1] >= bar[1] + bar[3] - 0.01, "{case}: the pane sits under the bar");
        // The tools sit on the lights' line, past the zoom button.
        let tools = rect(&rt, "topbar-tools");
        assert!((tools[1] + tools[3] / 2.0 - (PANEL_INSET + HEADER_H / 2.0)).abs() < 0.01, "{case}: {tools:?}");
        let probe = rect(&rt, "compact-probe");
        assert!(probe[0] > TRAFFIC_LIGHTS_END, "{case}");
        if style == ShellStyle::FloatingSidebar {
            let island = rect(&rt, "island");
            assert_eq!((island[0], island[1]), (ISLAND_INSET, ISLAND_INSET), "{case}");
            assert!(probe[0] + probe[2] <= island[0] + island[2] - 8.0, "{case}: tools end inside the island");
        }
    }
}
