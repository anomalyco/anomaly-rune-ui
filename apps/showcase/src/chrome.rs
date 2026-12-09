//! The window: responsive SettingsShell (sidebar >= 800pt, compact top bar < 800pt) with one
//! combined inline Settings search + ⌘K Quick Jump row, grouped nav, appearance/density switches,
//! modals, ⌘K drill-down palette, and Sonner ToastOverlay.

use std::sync::OnceLock;

use anomaly_rune_ui::{
    CommandPalette, DensityProfile, NavItem, Paint, PermissionStatus, SettingsSearch, SettingsShell,
    SidebarState, StatusPill, ToastOverlay, Tone, app_mark, nav_group,
};
use rune::{Cx, El, Tx, col, row, text};
use rune_kit::{Kit, SegmentedControl, SegmentedMetrics};

use crate::state::{PRIMARY, Pane, Studio, searchable_settings};
use crate::{actions, commands, panes};

pub fn view(s: &Studio, cx: &mut Cx<Studio>) -> El {
    let p = Paint::from_cx(cx, s.dark, s.profile);
    let dark = p.dark();
    let mut layer = Vec::new();
    let body = panes::body(s, p, &mut layer);
    let search_bar = search_and_jump(s, p, &mut layer);

    let mut shell = SettingsShell::new(s.pane.title(), body);
    if s.pane == Pane::General {
        shell = shell.action(actions::header_button(s, p, &mut layer));
    }
    let shell = shell
        .head(identity(p))
        .head(search_bar.clone().mb(6.0))
        .compact_head(search_and_jump_compact(s, p, &mut layer))
        .nav(nav(s, p))
        .foot(switches(s, p, dark))
        .compact_foot(compact_appearance(dark, p))
        .sidebar(&s.sidebar, |s: &mut Studio| &mut s.sidebar);

    let window = shell.build(p);
    panes::modals::mount(s, p, &mut layer);
    if s.palette.is_open() {
        CommandPalette::new(
            &s.palette,
            commands::items(s, dark),
            |s: &mut Studio| &mut s.palette,
            commands::run,
        )
        .placeholder("Jump to a pane or run a command…")
        .focus_return("quick-jump")
        .mount(p, &mut layer);
    }
    ToastOverlay::new(&s.toasts, |s: &mut Studio| &mut s.toasts)
        .on_action(|s: &mut Studio, _id, action_id, tx: &mut Tx| s.handle_toast_action(action_id, tx))
        .mount(p, cx, &mut layer);

    rune_kit::root(window, layer)
}

fn identity(p: Paint) -> El {
    row()
        .key("identity")
        .px(p.m.sidebar_px)
        .pb(10.0)
        .gap(10.0)
        .center_y()
        .child(app_mark(p, 24.0))
        .child(
            col()
                .key("names")
                .child(text("Anomaly Studio").key("app-name").font(p.strong()).color(p.text()))
                .child(text("Shared UI showcase").key("app-tagline").font(p.meta()).color(p.faint())),
        )
}

fn search_and_jump(s: &Studio, p: Paint, layer: &mut Vec<El>) -> El {
    if p.layout.compact_nav {
        return rune::el().key("sidebar-search-unused");
    }
    SettingsSearch::new(
        "settings-search",
        &s.search,
        searchable_settings(),
        |s: &mut Studio| &mut s.search,
        |s: &mut Studio, pane_key, _row_key, _tx| {
            if let Some(pane) = Pane::from_key(pane_key) {
                s.go(pane);
            }
        },
    )
    .placeholder("Filter…")
    .quick_jump(&[PRIMARY, "K"], |s: &mut Studio, _tx| s.palette.open())
    .build(p, layer)
}

fn search_and_jump_compact(s: &Studio, p: Paint, layer: &mut Vec<El>) -> El {
    if !p.layout.compact_nav {
        return rune::el().key("compact-search-unused");
    }
    SettingsSearch::new(
        "settings-search",
        &s.search,
        searchable_settings(),
        |s: &mut Studio| &mut s.search,
        |s: &mut Studio, pane_key, _row_key, _tx| {
            if let Some(pane) = Pane::from_key(pane_key) {
                s.go(pane);
            }
        },
    )
    .placeholder("Filter settings…")
    .fluid(140.0, 240.0)
    .quick_jump(&[PRIMARY, "K"], |s: &mut Studio, _tx| s.palette.open())
    .build(p, layer)
}

fn nav(s: &Studio, p: Paint) -> Vec<El> {
    let required = s.permissions.iter().filter(|status| **status != PermissionStatus::Granted).count();
    let item = |pane: Pane| {
        let mut item = NavItem::new(format!("nav-{}", pane.key()), pane.icon(), pane.title())
            .selected(s.pane == pane)
            .on_press(move |s: &mut Studio| s.go(pane));
        if pane == Pane::Permissions && required > 0 {
            let count = StatusPill::new(required.to_string()).key("count").tone(Tone::Warning).tabular(true).compact(true);
            item = item.trailing(count.build(p));
        }
        item.build(p)
    };
    vec![
        nav_group(p, "group-settings", "Settings"),
        item(Pane::General),
        item(Pane::Shortcuts),
        item(Pane::Appearance),
        item(Pane::Permissions),
        nav_group(p, "group-library", "Library"),
        item(Pane::Modals),
        item(Pane::About),
    ]
}

/// The sidebar's width less its insets: what its foot's controls get.
pub fn sidebar_room(p: Paint, sidebar: &SidebarState) -> f32 {
    sidebar.room(p)
}

/// The density switch, every profile's name whole at every profile's sidebar width.
pub fn density_control(current: DensityProfile, width: f32) -> SegmentedControl {
    let labels: Vec<&str> = DensityProfile::ALL.iter().map(|d| d.label()).collect();
    SegmentedControl::new(&labels, Some(current.index()))
        .label("Density")
        .width(Some(width))
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.set_profile(DensityProfile::from_index(index)))
}

/// Segment padding for a sidebar dragged too narrow for the profile's own: every density's
/// labels still read whole at [`anomaly_rune_ui::SIDEBAR_MIN`].
const TIGHT_SEGMENT_PX: f32 = 4.0;

/// The kit the density switch is built with at `width`: the profile's own while its labels fit,
/// else the same kit with tighter segment padding (built once per appearance, density and
/// blend mode).
pub fn switch_kit(p: Paint, width: f32) -> &'static Kit {
    if density_control(p.profile, width).labels_fit(p.k) {
        return p.k;
    }
    static TIGHT: [[[OnceLock<Kit>; 2]; 3]; 2] = [const { [const { [const { OnceLock::new() }; 2] }; 3] }; 2];
    let srgb = rune::theme::blends_srgb();
    TIGHT[usize::from(p.dark())][p.profile.index()][usize::from(srgb)].get_or_init(|| {
        let mut k = p.k.clone();
        let segmented = k.metrics.segmented.unwrap_or_else(|| SegmentedMetrics::kit(&k));
        k.metrics.segmented = Some(SegmentedMetrics { padding_x: TIGHT_SEGMENT_PX, ..segmented });
        k
    })
}

fn compact_appearance(dark: bool, p: Paint) -> El {
    SegmentedControl::new(&["Light", "Dark"], Some(usize::from(dark)))
        .label("Appearance")
        .fit()
        .on_pick(|s: &mut Studio, index, tx: &mut Tx| s.set_dark(index == 1, tx))
        .build(p.k)
        .key("compact-appearance")
}

/// The sidebar's foot: a hairline off the list above, the appearance and density switches,
/// and the version. Labels and the version sit on the list's text spine; the switches span the
/// same edges as the search field and the nav pills.
fn switches(s: &Studio, p: Paint, dark: bool) -> El {
    let width = sidebar_room(p, &s.sidebar);
    let label = |key: &str, copy: &str| {
        text(copy.to_owned()).key(key.to_owned()).font(p.tag()).color(p.faint()).px(p.m.sidebar_px)
    };
    let rule = rune::el()
        .key("foot-rule")
        .w_full()
        .h(p.hair.max(0.5))
        .mb(6.0)
        .fill(if dark { p.k.light(0.07) } else { p.k.dark_a(0.07) })
        .a11y_hidden();
    let appearance = SegmentedControl::new(&["Light", "Dark"], Some(usize::from(dark)))
        .label("Appearance")
        .width(Some(width))
        .on_pick(|s: &mut Studio, index, tx: &mut Tx| s.set_dark(index == 1, tx))
        .build(p.k)
        .key("appearance-switch");
    let density = density_control(s.profile, width).build(switch_kit(p, width)).key("density-switch");
    col()
        .key("switches")
        .pt(12.0)
        .gap(6.0)
        .child(rule)
        .child(label("appearance-label", "Appearance"))
        .child(appearance)
        .child(label("density-label", "Density").pt(6.0))
        .child(density)
        .child(
            text(format!("Version {} · alpha", s.about.version))
                .key("version")
                .font(p.tabular(p.meta()))
                .color(p.faint())
                .px(p.m.sidebar_px)
                .pt(10.0),
        )
}

#[cfg(test)]
mod tests {
    use anomaly_rune_ui::{DensityProfile, Paint, SIDEBAR_MIN, SidebarState};

    #[test]
    fn density_labels_read_whole_in_the_narrowest_sidebar() {
        for dark in [false, true] {
            for profile in DensityProfile::ALL {
                let p = Paint::new(dark, profile, 1.0);
                let width = super::sidebar_room(p, &SidebarState::new(SIDEBAR_MIN));
                let k = super::switch_kit(p, width);
                assert!(super::density_control(profile, width).labels_fit(k), "{profile:?} cut at {width} pt");
            }
        }
    }
}
