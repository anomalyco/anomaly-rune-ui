//! The settings window shell: a resizable, collapsible sidebar (`>= 800` pt) or a compact top
//! navigation bar (`< 800` pt) beside or above a raised content panel with a header and a
//! fading scroll body.
//!
//! At rest the header and the body are one sheet. Once the body scrolls, a hairline fades in
//! along the header's foot and the rows dissolve just under it, so the header reads as a pane of
//! its own over the moving page; scrolled back to the top, both are gone again. The body's
//! overlay scroll bar shows only while it scrolls or the pointer comes to its edge. All of it
//! rides the scroll through live values, so scrolling never rebuilds the view.

use std::rc::Rc;

use rune::{
    Anim, Current, El, Icon, Live, ScrollFade, ScrollPos, ScrollSpec, Spring, Transition, Tx, TxHandler, col, el,
    icon, row, text,
};

use super::sidebar::{self, Access, EDGE, FADE_FLOOR, SIDEBAR_SPRING, SidebarState, TRAFFIC_LIGHTS_END};
use crate::surface::{self, SurfaceLevel};
use crate::theme::{HEADER_H, PANEL_INSET, PANEL_RADIUS, Paint};

/// How far a pane body's content dissolves under the header (top) and at the panel's foot, each
/// only while content is hidden past that edge.
const SCROLL_FADE: (f32, f32) = (20.0, 28.0);
/// The gap between the header and a pane's first section at rest.
const REST_TOP: f32 = 4.0;
/// Left clearance for macOS traffic lights when the shell collapses into a top bar: from the
/// bar's inset to 12 points past the zoom button.
const TRAFFIC_LIGHT_CLEARANCE: f32 = TRAFFIC_LIGHTS_END + 12.0 - PANEL_INSET;
/// The compact top bar's tool row, centred on the traffic lights' line (the pane header's
/// centre line in the full layout).
const TOOLS_H: f32 = 32.0;
const TOOLS_TOP: f32 = PANEL_INSET + (HEADER_H - TOOLS_H) / 2.0;
/// How far the compact nav strip fades an edge with tabs scrolled under it, and its tabs' gap.
const NAV_FADE: f32 = 24.0;
const TAB_GAP: f32 = 2.0;

const _: () = assert!(PANEL_INSET + TRAFFIC_LIGHT_CLEARANCE > TRAFFIC_LIGHTS_END, "tools clear the lights");
const _: () = assert!(TOOLS_TOP + TOOLS_H / 2.0 == PANEL_INSET + HEADER_H / 2.0, "tools sit on the lights' line");
/// Where the sidebar's content starts by default: under its header, which holds the traffic
/// lights and the toggle on the pane header's centre line.
const SIDEBAR_TOP: f32 = PANEL_INSET + HEADER_H + 8.0;

/// One navigation item in the shell's sidebar (or a compact pill in the `< 800` pt top bar).
///
/// It changes at once: a selection or a hover lands on the next frame, never fades. In the
/// sidebar its hit area takes half the gap to each neighbour, so the pointer is always over one.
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
        let mut pill = row()
            .key("pill")
            .h(p.m.row_h_compact)
            .px(if compact { 9.0 } else { p.m.sidebar_px })
            .gap(if compact { 6.0 } else { 8.0 })
            .center_y()
            .radius(p.m.radii.sm)
            .continuous_corners()
            // The hover wash answers the whole hit area, half-gaps included.
            .child(
                el().key("hover")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .radius(p.m.radii.sm)
                    .continuous_corners()
                    .fill(c.hover)
                    .group_opacity(0.0, 1.0)
                    .a11y_hidden(),
            )
            .child(icon(self.icon, p.m.icon).key("icon").color(if on { c.icon_base } else { c.icon_muted }).a11y_hidden())
            .child(title)
            .children(self.trailing);
        if on {
            pill = pill.fill(c.pressed);
        }
        if !compact {
            pill = pill.w_full();
        }
        // Half the gap above and below belongs to this item; the pill inside it paints.
        let half = if compact { 0.0 } else { p.m.nav_gap / 2.0 };
        let mut item = col()
            .key(self.key)
            .role("button")
            .label(self.title)
            .h(p.m.row_h_compact + 2.0 * half)
            .py(half)
            .hover_group()
            .transition(Transition::none())
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            .group_motion(Anim::INSTANT, Anim::INSTANT)
            // Colours land at once; the item still rides its sidebar's flight.
            .motion(Spring::NONE)
            .child(pill);
        if !compact {
            item = item.w_full();
        }
        if on {
            item = item.current(Current::Page);
        }
        if let Some(press) = self.press {
            item = item.on_press(press);
        }
        // A click selects the page without leaving a ring behind; Tab still lands here.
        item.focusable(true)
            .keyboard_focus_only()
            .focus_selected(on)
            .focus_ring(2.0, -(half + 2.0), c.border_focus)
    }
}

/// A quiet label over a group of navigation items in the sidebar; nothing in the compact top
/// bar (`< 800` pt).
pub fn nav_group(p: Paint, key: impl Into<String>, label: &str) -> El {
    if p.layout.compact_nav {
        // Tabs read as one strip; the groups' labels only sort the sidebar's list. It gives back
        // the strip's gap after it, so it takes no room at all.
        return el().key(key).w(0.0).h(0.0).mr(-TAB_GAP).a11y_hidden();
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

type Controls = Box<dyn FnOnce(Paint) -> Vec<El>>;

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
    scroll_y: f32,
    sidebar: Option<SidebarState>,
    controls: Option<Controls>,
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
            scroll_y: 0.0,
            sidebar: None,
            controls: None,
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

    /// Where the pane body starts scrolled, in points, so the header's hairline is right on the
    /// first frame (a restored pane, a snapshot). Optional: from then on the shell follows the
    /// body's own scroll.
    pub fn scroll_y(mut self, y: f32) -> Self {
        self.scroll_y = if y.is_finite() { y.max(0.0) } else { 0.0 };
        self
    }

    /// Where the sidebar's content starts: by default under its 48-point header, which holds
    /// the macOS traffic lights and the sidebar toggle.
    pub fn sidebar_top(mut self, top: f32) -> Self {
        self.top = Some(top);
        self
    }

    /// A live sidebar: `state`'s width and openness, a drag handle in the seam beside the panel,
    /// and a floating toggle. `access` finds the state in the app's.
    pub fn sidebar<S: 'static>(
        mut self,
        state: &SidebarState,
        access: impl Fn(&mut S) -> &mut SidebarState + 'static,
    ) -> Self {
        let state = *state;
        let access: Access<S> = Rc::new(access);
        self.sidebar = Some(state);
        self.controls = Some(Box::new(move |p: Paint| {
            let mut controls = Vec::new();
            if state.open {
                controls.push(sidebar::resize_handle(p, state, Rc::clone(&access)));
            }
            controls.push(sidebar::toggle(p, state, access));
            controls
        }));
        self
    }

    pub fn build(self, p: Paint) -> El {
        if p.layout.compact_nav { self.build_compact(p) } else { self.build_desktop(p) }
    }

    fn build_compact(self, p: Paint) -> El {
        let m = p.m;
        let lead_pad = if self.top.is_some() { m.card_edge() } else { TRAFFIC_LIGHT_CLEARANCE };
        let has_tools = !self.compact_head.is_empty() || !self.compact_foot.is_empty();
        // Both rows share the panel's edges: the tools end on its right edge, and the first
        // tab's pill starts on its left edge.
        let mut topbar = col()
            .window_drag()
            .key("topbar")
            .role("navigation")
            .w_full()
            .pt(if has_tools { TOOLS_TOP } else { PANEL_INSET })
            .pb(PANEL_INSET)
            .px(PANEL_INSET)
            .gap(PANEL_INSET);
        if has_tools {
            topbar = topbar.child(
                row()
                    .key("topbar-tools")
                    .w_full()
                    .h(TOOLS_H)
                    .pl(lead_pad)
                    .gap(8.0)
                    .center_y()
                    .children(self.compact_head)
                    .child(el().key("topbar-spacer").grow(1.0).min_w(0.0))
                    .children(self.compact_foot),
            );
        }
        // Tabs scroll sideways under the wheel or trackpad when the window is too narrow for
        // all of them; an edge fades only while tabs are hidden past it.
        let nav_strip = row()
            .key("nav")
            .role("list")
            .w_full()
            .h(m.row_h_compact)
            .gap(TAB_GAP)
            .center_y()
            .scroll_x()
            .scroll_x_wheel(true)
            .scroll_edge_fade(NAV_FADE)
            .scroll_margin(NAV_FADE)
            .focus_group()
            .focus_follows()
            .children(self.nav);
        topbar = topbar.child(nav_strip);
        let rule = Live::new(surface::scroll_rule_opacity(self.scroll_y));
        let panel = panel(p)
            .mx(PANEL_INSET)
            .mb(PANEL_INSET)
            .child(header(p, &self.title, self.actions, 0.0, &rule))
            .child(pane_body(p, "body", self.body, Some(rule)));
        col()
            .key("window")
            .role("window")
            .fill(p.k.c.bg_deep)
            .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
            .child(topbar)
            .child(panel)
    }

    fn build_desktop(self, p: Paint) -> El {
        let m = p.m;
        let state = self.sidebar.unwrap_or_else(|| SidebarState::new(m.sidebar_w));
        let (open, w) = (state.open, state.width);
        let top = self.top.unwrap_or(SIDEBAR_TOP);
        let inner = col()
            .key("sidebar-inner")
            // Pinned to the sidebar's end edge: it slides out as the sidebar narrows.
            .absolute(if open { 0.0 } else { -w }, 0.0)
            .w(w)
            .h_full()
            .pl(m.sidebar_px + EDGE)
            .pr(EDGE)
            // The foot ends level with the panel's own inner rhythm, clear of the window's edge.
            .pb(PANEL_INSET + 8.0)
            .opacity(if open { 1.0 } else { FADE_FLOOR })
            .opacity_motion(SIDEBAR_SPRING)
            // The traffic lights and the toggle's slot, on the pane header's centre line.
            .child(el().key("sidebar-header").w_full().h(top).window_drag())
            .children(self.head)
            .child(col().key("nav").role("list").focus_group().focus_follows().children(self.nav))
            .child(el().key("spacer").grow(1.0))
            .children(self.foot);
        // The sidebar's width moves the panel's edge; its contents keep their width.
        let sidebar = el()
            .key("sidebar")
            .role("navigation")
            .w(if open { w } else { 0.0 })
            .h_full()
            .clip_soft(0.0)
            .motion(SIDEBAR_SPRING)
            .child(inner);
        let clearance = if self.controls.is_some() { sidebar::title_clearance(p, open) } else { 0.0 };
        let rule = Live::new(surface::scroll_rule_opacity(self.scroll_y));
        let panel = panel(p)
            .ml(PANEL_INSET)
            .mt(PANEL_INSET)
            .mr(PANEL_INSET)
            .mb(PANEL_INSET)
            .motion(SIDEBAR_SPRING)
            .child(header(p, &self.title, self.actions, clearance, &rule))
            .child(pane_body(p, "body", self.body, Some(rule)));
        row()
            .key("window")
            .role("window")
            .fill(p.k.c.bg_deep)
            .w_full()
            .h_full()
            .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
            .child(sidebar)
            .child(panel)
            // The empty inset above the panel moves the window, as a titlebar does.
            .child(el().key("drag-inset").absolute(0.0, 0.0).w_full().h(PANEL_INSET).window_drag())
            .children(self.controls.map(|controls| controls(p)).unwrap_or_default())
    }
}

/// The raised content panel: lit from above like every surface (a half-point rim brighter
/// along its top edge, a catch-light in dark) over OpenCode's two soft drops.
fn panel(p: Paint) -> El {
    let panel = col().key("panel").grow(1.0).shrink().min_w(0.0).min_h(0.0);
    surface::apply(panel, p, SurfaceLevel::Panel, PANEL_RADIUS).clip_soft(0.0)
}

/// The panel's title bar, which also moves the window. The title sits on the cards' text rail;
/// with the sidebar collapsed, `clearance` keeps it clear of the floating toggle, and the rail
/// still centres with the cards once the panel is wide enough to clear the toggle anyway. A
/// device-pixel hairline along its foot shows at `rule`'s opacity: the body's scroll drives it.
fn header(p: Paint, title: &str, actions: Vec<El>, clearance: f32, rule: &Live<f32>) -> El {
    let rail = p.m.content_max + 2.0 * p.m.card_edge();
    let hair = p.hair.max(0.5);
    row()
        .window_drag()
        .key("pane-header")
        .w_full()
        .h(p.m.header_h)
        .child(el().key("toggle-space").grow(1.0).w(0.0).min_w(clearance).h_full())
        .child(
            row()
                .key("title-row")
                .w(rail)
                .shrink()
                .min_w(0.0)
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
        )
        .child(el().key("rail-end").grow(1.0).w(0.0).h_full())
        .child(
            el().key("header-rule")
                .absolute(0.0, p.m.header_h - hair)
                .w_full()
                .h(hair)
                .fill(p.k.c.border_muted)
                .live_opacity(rule)
                .a11y_hidden(),
        )
}

/// The panel's content column: as wide as the panel until cards reach `content_max`, then
/// centred, so the title stays on the cards' text rail at every width.
fn column(p: Paint, key: &str) -> El {
    col().key(key).w_full().max_w(p.m.content_max + 2.0 * p.m.card_edge()).self_center()
}

/// A vertically scrolling pane body on the page's rails, keyed `key`, with an overlay scroll bar
/// over its end edge. Content fades out under the header and at the panel's foot instead of
/// clipping on a straight line, each edge only while content is hidden past it, so a page at
/// rest is crisp top to bottom.
pub fn scroll_body(p: Paint, key: &str, content: El) -> El {
    pane_body(p, key, content, None)
}

/// [`scroll_body`], driving `rule` (the header's hairline) from its scroll offset.
fn pane_body(p: Paint, key: &str, content: El, rule: Option<Live<f32>>) -> El {
    let (top, bottom) = SCROLL_FADE;
    let mut viewport = col()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        // Panes swap; they never dissolve into each other.
        .transition(Transition::none())
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_fade(ScrollFade::strength(top).linear().with_end(ScrollFade::strength(bottom).linear()))
        // A row brought into view stops clear of the fade under the header.
        .scroll_margin(top)
        .child(column(p, "inset").px(p.m.card_edge()).pt(REST_TOP).pb(bottom).child(content));
    if let Some(rule) = rule {
        // Sets a live value only: a scroll frame moves the hairline without a view rebuild.
        viewport = viewport.on_scroll_offset(move |at: ScrollPos| {
            rule.set(surface::scroll_rule_opacity(at.offset[1]));
        });
    }
    rune_kit::scroll_bar(p.k, &format!("{key}-area"), key, viewport)
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .transition(Transition::none())
}
