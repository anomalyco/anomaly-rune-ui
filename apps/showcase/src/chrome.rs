//! The window: responsive SettingsShell (sidebar >= 800pt, compact top bar < 800pt) in the
//! chosen ShellStyle, with one combined inline Settings search + ⌘K Quick Jump row, grouped nav,
//! appearance/density switches, modals, ⌘K drill-down palette, and Sonner ToastOverlay.

use anomaly_rune_ui::{
    CommandPalette, DensityProfile, NavItem, Paint, PermissionStatus, Segmented, SettingsSearch, SettingsShell,
    ShellStyle, SidebarState, StatusPill, ToastOverlay, Tone, app_mark, nav_group,
};
use rune::{Cx, El, Tx, col, row, text};

use crate::state::{PRIMARY, Pane, Studio, searchable_settings};
use crate::{actions, commands, panes};

pub fn view(s: &Studio, cx: &mut Cx<Studio>) -> El {
    // A click never lights a focus ring on a button, switch or segment; Tab and the arrow keys
    // always do, and text fields still take focus on click.
    cx.keyboard_focus_only();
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
        .style(s.shell)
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

/// Quick Jump from the sidebar's pill: whole in the frame it's asked for, like ⌘K.
fn open_palette(s: &mut Studio, tx: &mut Tx) {
    s.palette.open();
    tx.instant();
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
    .quick_jump(&[PRIMARY, "K"], open_palette)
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
    .quick_jump(&[PRIMARY, "K"], open_palette)
    .build(p, layer)
}

fn nav(s: &Studio, p: Paint) -> Vec<El> {
    let required = s.permissions.iter().filter(|status| **status != PermissionStatus::Granted).count();
    let item = |pane: Pane| {
        let mut item = NavItem::new(format!("nav-{}", pane.key()), pane.icon(), pane.title())
            .selected(s.pane == pane)
            .shell(s.shell)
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

/// The sidebar's width less its insets in `style`: what its foot's controls get.
pub fn sidebar_room(p: Paint, sidebar: &SidebarState, style: ShellStyle) -> f32 {
    sidebar.room_in(p, style)
}

/// The density switch at `width`, every profile's name whole: it tightens its segments'
/// padding only when the sidebar is dragged too narrow for the profile's own.
pub fn density_control(p: Paint, current: DensityProfile, width: f32) -> Segmented {
    let labels: Vec<&str> = DensityProfile::ALL.iter().map(|d| d.label()).collect();
    let control = Segmented::new("density-switch", &labels, Some(current.index())).label("Density").width(Some(width));
    let tight = !control.labels_fit(p);
    control
        .compact(tight)
        .on_pick(|s: &mut Studio, index, tx: &mut Tx| {
            // The page re-lays out at its new metrics in one frame: gliding there would drag
            // every half-point rim across fractional pixels, so the borders shimmer mid-way.
            tx.instant();
            s.set_profile(DensityProfile::from_index(index));
        })
}

/// Light or Dark, keyed `key`; fills `width`, or fits its labels with `None`.
fn appearance_control(key: &str, dark: bool, width: Option<f32>) -> Segmented {
    let control = Segmented::new(key, &["Light", "Dark"], Some(usize::from(dark))).label("Appearance");
    let control = match width {
        Some(w) => control.width(Some(w)),
        None => control.fit(),
    };
    control.on_pick(|s: &mut Studio, index, tx: &mut Tx| s.set_dark(index == 1, tx))
}

fn compact_appearance(dark: bool, p: Paint) -> El {
    appearance_control("compact-appearance", dark, None).build(p)
}

/// The sidebar's foot: a hairline off the list above, the appearance and density switches,
/// and the version. Labels and the version sit on the list's text spine; the switches span the
/// same edges as the search field and the nav pills. The flush sidebar drops the rule and the
/// labels; the island sets its rule in from its rounded sides.
fn switches(s: &Studio, p: Paint, dark: bool) -> El {
    let width = sidebar_room(p, &s.sidebar, s.shell);
    let label = |key: &str, copy: &str| {
        text(copy.to_owned()).key(key.to_owned()).font(p.tag()).color(p.faint()).px(p.m.sidebar_px)
    };
    let rule = rune::el()
        .key("foot-rule")
        .h(p.hair.max(0.5))
        .mb(6.0)
        .fill(if dark { p.k.light(0.07) } else { p.k.dark_a(0.07) })
        .a11y_hidden();
    let appearance = appearance_control("appearance-switch", dark, Some(width)).build(p);
    let density = density_control(p, s.profile, width).build(p);
    let version = text(format!("Version {} · alpha", s.about.version))
        .key("version")
        .font(p.tabular(p.meta()))
        .color(p.faint())
        .px(p.m.sidebar_px);
    let foot = col().key("switches").pt(12.0).gap(6.0);
    let rule = match s.shell {
        ShellStyle::FlushHairline => return foot.child(appearance).child(density).child(version.pt(8.0)),
        ShellStyle::FloatingPanel => rule.w_full(),
        ShellStyle::FloatingSidebar => rule.mx(p.m.sidebar_px).w(width - 2.0 * p.m.sidebar_px),
    };
    foot.child(rule)
        .child(label("appearance-label", "Appearance"))
        .child(appearance)
        .child(label("density-label", "Density").pt(6.0))
        .child(density)
        .child(version.pt(10.0))
}

#[cfg(test)]
mod tests {
    use anomaly_rune_ui::{DensityProfile, Paint, SIDEBAR_MIN, ShellStyle, SidebarState};

    #[test]
    fn density_labels_read_whole_in_the_narrowest_sidebar_of_every_shell() {
        for style in ShellStyle::ALL {
            for dark in [false, true] {
                for profile in DensityProfile::ALL {
                    let p = Paint::new(dark, profile, 1.0);
                    // The narrowest the style lets a drag take it.
                    let width = super::sidebar_room(p, &SidebarState::new(SIDEBAR_MIN), style);
                    let fits = super::density_control(p, profile, width).labels_fit(p);
                    assert!(fits, "{style:?} {profile:?} cut at {width} pt");
                }
            }
        }
    }
}
