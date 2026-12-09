//! The settings window shell: full sidebar (`>= 800` pt) or compact top navigation bar
//! (`< 800` pt) beside/above a raised content panel with a header and fading scroll body.

use rune::{Anim, Current, El, Icon, ScrollSpec, Transition, Tx, TxHandler, col, el, icon, row, text};

use crate::theme::Paint;

/// How far a pane body's content dissolves under the header (top) and at the panel's foot.
const SCROLL_FADE: (f32, f32) = (18.0, 28.0);
/// The gap between the header and a pane's first section at rest.
const REST_TOP: f32 = 4.0;
/// Left clearance for macOS traffic lights when the shell collapses into a single top strip.
const TRAFFIC_LIGHT_CLEARANCE: f32 = 76.0;

/// One navigation item in the shell's sidebar (or a compact pill in the `< 800` pt top bar).
pub struct NavItem {
    key: String,
    title: String,
    icon: &'static Icon,
    selected: bool,
    trailing: Option<El>,
    press: Option<TxHandler>,
}

impl NavItem {
    pub fn new(key: impl Into<String>, icon: &'static Icon, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), icon, selected: false, trailing: None, press: None }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// A count, badge or keybind at the item's end.
    pub fn trailing(mut self, trailing: El) -> Self {
        self.trailing = Some(trailing);
        self
    }

    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.press = Some(TxHandler::new(move |s: &mut S, _: &mut Tx| f(s)));
        self
    }

    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.press = Some(TxHandler::new(f));
        self
    }

    pub fn build(self, p: Paint) -> El {
        let c = &p.k.c;
        let on = self.selected;
        let compact = p.layout.compact_nav;
        let title = text(self.title.clone())
            .key("title")
            .font(p.row_title())
            .color(if on { c.text_base } else { c.text_muted })
            .a11y_hidden();
        let title = if compact { title } else { title.grow(1.0).truncate() };
        let mut item = row()
            .key(self.key)
            .role("button")
            .label(self.title)
            .h(p.m.row_h_compact)
            .px(if compact { 10.0 } else { p.m.sidebar_px })
            .gap(if compact { 6.0 } else { 8.0 })
            .center_y()
            .radius(p.m.radii.sm)
            .continuous_corners()
            .child(icon(self.icon, p.m.icon).key("icon").color(if on { c.icon_base } else { c.icon_muted }).a11y_hidden())
            .child(title)
            .children(self.trailing);
        if on {
            item = item.fill(c.layer_02).current(Current::Page);
        }
        if let Some(press) = self.press {
            item = item.on_press_handler(press);
        }
        p.k.interactive(item).focusable(true).focus_selected(on).focus_ring(2.0, -2.0, c.border_focus)
    }
}

/// A quiet label over a group of navigation items in the sidebar; collapses to a hairline
/// separator in compact top-bar mode (`< 800` pt).
pub fn nav_group(p: Paint, key: impl Into<String>, label: &str) -> El {
    if p.layout.compact_nav {
        return el().key(key).w(0.0).h(0.0).a11y_hidden();
    }
    text(label.to_owned())
        .key(key)
        .role("heading")
        .level(3)
        .font(p.tag())
        .color(p.faint())
        .px(p.m.sidebar_px)
        .pt(10.0)
        .pb(4.0)
}

/// The window: a sidebar of navigation beside a raised panel (`>= 800` pt), or a compact
/// horizontal top bar above the full-width raised panel (`< 800` pt).
pub struct SettingsShell {
    title: String,
    head: Vec<El>,
    compact_head: Vec<El>,
    nav: Vec<El>,
    foot: Vec<El>,
    compact_foot: Vec<El>,
    actions: Vec<El>,
    body: El,
    top: Option<f32>,
}

impl SettingsShell {
    pub fn new(title: impl Into<String>, body: El) -> Self {
        Self {
            title: title.into(),
            head: Vec::new(),
            compact_head: Vec::new(),
            nav: Vec::new(),
            foot: Vec::new(),
            compact_foot: Vec::new(),
            actions: Vec::new(),
            body,
            top: None,
        }
    }

    /// Content at the sidebar's top, above the navigation (an app name, a search row).
    pub fn head(mut self, el: El) -> Self {
        self.head.push(el);
        self
    }

    /// Compact top-bar head controls shown beside traffic lights when `< 800` pt wide.
    pub fn compact_head(mut self, el: El) -> Self {
        self.compact_head.push(el);
        self
    }

    /// Navigation items and group labels, top to bottom (or left to right when compact).
    pub fn nav(mut self, items: impl IntoIterator<Item = El>) -> Self {
        self.nav.extend(items);
        self
    }

    /// Content at the sidebar's foot (appearance switches, version).
    pub fn foot(mut self, el: El) -> Self {
        self.foot.push(el);
        self
    }

    /// Compact top-bar trailing controls shown on the right when `< 800` pt wide.
    pub fn compact_foot(mut self, el: El) -> Self {
        self.compact_foot.push(el);
        self
    }

    /// Controls at the pane header's end, on the control rail.
    pub fn action(mut self, el: El) -> Self {
        self.actions.push(el);
        self
    }

    /// Where the sidebar's content starts: by default the header's height, clear of macOS's
    /// traffic lights in a full-size-content window.
    pub fn sidebar_top(mut self, top: f32) -> Self {
        self.top = Some(top);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let m = p.m;
        let c = &p.k.c;
        if p.layout.compact_nav {
            let lead_pad = if self.top.is_some() { m.card_edge() } else { TRAFFIC_LIGHT_CLEARANCE };
            let mut topbar = col()
                .window_drag()
                .key("topbar")
                .role("navigation")
                .w_full()
                .pt(8.0)
                .pb(6.0)
                .px(m.panel_inset)
                .gap(6.0);
            if !self.compact_head.is_empty() || !self.compact_foot.is_empty() {
                topbar = topbar.child(
                    row()
                        .key("topbar-tools")
                        .w_full()
                        .min_h(32.0)
                        .pl(lead_pad)
                        .pr(4.0)
                        .gap(8.0)
                        .center_y()
                        .children(self.compact_head)
                        .child(el().key("topbar-spacer").grow(1.0))
                        .children(self.compact_foot),
                );
            }
            let nav_strip = row()
                .key("nav")
                .role("list")
                .w_full()
                .h(m.row_h_compact + 4.0)
                .px(4.0)
                .gap(4.0)
                .center_y()
                .scroll_x()
                .scroll_x_wheel(true)
                .clip_fade(10.0, 0.0, 10.0, 0.0)
                .focus_group()
                .focus_follows()
                .children(self.nav);
            topbar = topbar.child(nav_strip);

            let panel = col()
                .key("panel")
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .mx(m.panel_inset)
                .mb(m.panel_inset)
                .radius(m.radii.lg)
                .continuous_corners()
                .fill(c.bg_base)
                .border(p.hair, c.border_weak)
                .padding(p.hair)
                .clip_soft(0.0)
                .child(header(p, &self.title, self.actions))
                .child(scroll_body(p, "body", self.body));
            return col()
                .key("window")
                .role("window")
                .fill(c.bg_deep)
                .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
                .child(topbar)
                .child(panel);
        }

        let sidebar = col()
            .window_drag()
            .key("sidebar")
            .role("navigation")
            .w(m.sidebar_w)
            .h_full()
            .pt(self.top.unwrap_or(m.header_h))
            .pb(12.0)
            .px(m.sidebar_px)
            .gap(m.nav_gap)
            .children(self.head)
            .child(col().key("nav").role("list").gap(m.nav_gap).focus_group().focus_follows().children(self.nav))
            .child(el().key("spacer").grow(1.0))
            .children(self.foot);
        let panel = col()
            .key("panel")
            .grow(1.0)
            .shrink()
            .mt(m.panel_inset)
            .mr(m.panel_inset)
            .mb(m.panel_inset)
            .radius(m.radii.lg)
            .continuous_corners()
            .fill(c.bg_base)
            .border(p.hair, c.border_weak)
            .padding(p.hair)
            .clip_soft(0.0)
            .child(header(p, &self.title, self.actions))
            .child(scroll_body(p, "body", self.body));
        row()
            .key("window")
            .role("window")
            .fill(c.bg_deep)
            .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
            .child(sidebar)
            .child(panel)
    }
}

/// The panel's content column: as wide as the panel until cards reach `content_max`, then
/// centred, so the title stays on the cards' text rail at every width.
fn column(p: Paint, key: &str) -> El {
    col().key(key).w_full().max_w(p.m.content_max + 2.0 * p.m.card_edge()).self_center()
}

/// The panel's title bar, which also moves the window. The title sits on the text rail.
fn header(p: Paint, title: &str, actions: Vec<El>) -> El {
    col().window_drag().key("pane-header").h(p.m.header_h).child(
        column(p, "rail").h_full().child(
            row()
                .key("title-row")
                .h_full()
                .pl(p.m.gutter)
                .pr(p.m.card_edge())
                .gap(8.0)
                .center_y()
                .child(
                    text(title.to_owned())
                        .key("pane-title")
                        .role("heading")
                        .level(1)
                        .font(p.title())
                        .color(p.text())
                        .grow(1.0)
                        .shrink()
                        .truncate(),
                )
                .children(actions),
        ),
    )
}

/// A vertically scrolling pane body on the page's rails. Content fades out under the header and
/// at the panel's foot instead of clipping on a straight line; resting content sits clear of
/// both fades.
pub fn scroll_body(p: Paint, key: &str, content: El) -> El {
    let (top, bottom) = SCROLL_FADE;
    col()
        .key(key)
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .mt(REST_TOP - top)
        // Panes swap; they never dissolve into each other.
        .transition(Transition::none())
        .clip_fade(0.0, top, 0.0, bottom)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(column(p, "inset").px(p.m.card_edge()).pt(top).pb(bottom).child(content))
}
