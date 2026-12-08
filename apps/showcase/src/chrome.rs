//! The window: the settings shell with Anomaly Studio's sidebar (identity, Quick Jump, grouped
//! panes, appearance and density switches) around the current pane, its modal and ⌘K.

use anomaly_rune_ui::{CommandPalette, DensityProfile, NavItem, Paint, PermissionStatus, SettingsShell, app_mark, nav_group, palette_trigger};
use rune::{Cx, El, Transition, Tx, col, row, text};
use rune_kit::{Badge, BadgeVariant, SegmentedControl};

use crate::state::{PRIMARY, Pane, Studio};
use crate::{commands, panes};

pub fn view(s: &Studio, cx: &mut Cx<Studio>) -> El {
    let dark = s.dark.unwrap_or_else(|| cx.system_dark());
    let p = Paint::new(dark, s.profile, cx.env().scale);
    let mut layer = Vec::new();
    let body = panes::body(s, p, &mut layer);
    let mut shell = SettingsShell::new(s.pane.title(), body).head(identity(p)).head(quick_jump(p)).nav(nav(s, p)).foot(switches(s, p, dark));
    if let Some((notice, _)) = &s.notice {
        shell = shell.action(
            Badge::new(notice.clone())
                .variant(BadgeVariant::Success)
                .build(p.k)
                .key(format!("notice-{notice}"))
                .transition(Transition::opacity()),
        );
    }
    let window = shell.build(p);
    panes::modals::mount(s, p, &mut layer);
    if s.palette.is_open() {
        CommandPalette::new(&s.palette, commands::items(s, dark), |s: &mut Studio| &mut s.palette, commands::run)
            .placeholder("Jump to a pane, switch the look, open a modal…")
            .mount(p, &mut layer);
    }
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

fn quick_jump(p: Paint) -> El {
    palette_trigger(p, "quick-jump", "Quick Jump", &[PRIMARY, "K"])
        .mb(6.0)
        .on_press(|s: &mut Studio| s.palette.open())
}

fn nav(s: &Studio, p: Paint) -> Vec<El> {
    let required = s.permissions.iter().filter(|status| **status != PermissionStatus::Granted).count();
    let item = |pane: Pane| {
        let mut item = NavItem::new(format!("nav-{}", pane.key()), pane.icon(), pane.title()).selected(s.pane == pane);
        if pane == Pane::Permissions && required > 0 {
            item = item.trailing(Badge::new(required.to_string()).variant(BadgeVariant::Warning).build(p.k).key("count"));
        }
        item.build(p).on_press(move |s: &mut Studio| s.go(pane))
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
pub fn sidebar_room(p: Paint) -> f32 {
    p.m.sidebar_w - 2.0 * p.m.sidebar_px
}

/// The density switch, every profile's name whole at every profile's sidebar width.
pub fn density_control(current: DensityProfile, width: f32) -> SegmentedControl {
    let labels: Vec<&str> = DensityProfile::ALL.iter().map(|d| d.label()).collect();
    SegmentedControl::new(&labels, Some(current.index()))
        .label("Density")
        .width(Some(width))
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.profile = DensityProfile::from_index(index))
}

fn switches(s: &Studio, p: Paint, dark: bool) -> El {
    let width = sidebar_room(p);
    let label = |key: &str, copy: &str| text(copy.to_owned()).key(key.to_owned()).font(p.tag()).color(p.faint()).px(2.0);
    let appearance = SegmentedControl::new(&["Light", "Dark"], Some(usize::from(dark)))
        .label("Appearance")
        .width(Some(width))
        .on_pick(|s: &mut Studio, index, tx: &mut Tx| s.set_dark(index == 1, tx))
        .build(p.k)
        .key("appearance-switch");
    let density = density_control(s.profile, width).build(p.k).key("density-switch");
    col()
        .key("switches")
        .gap(6.0)
        .child(label("appearance-label", "Appearance"))
        .child(appearance)
        .child(label("density-label", "Density").pt(6.0))
        .child(density)
        .child(
            text(format!("Version {} · alpha", s.about.version))
                .key("version")
                .font(p.tabular(p.meta()))
                .color(p.faint())
                .px(2.0)
                .pt(8.0),
        )
}
