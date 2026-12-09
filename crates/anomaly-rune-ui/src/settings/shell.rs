//! The settings window shell: a resizable, collapsible sidebar (`>= 800` pt) or a compact top
//! navigation bar (`< 800` pt) beside or above the content pane, with a header and a fading
//! scroll body. [`ShellStyle`] picks the frame: a floating panel, a flush hairline or a floating
//! sidebar island.
//!
//! At rest the header and the body are one sheet. Once the body scrolls, a hairline fades in
//! along the header's foot and the rows dissolve just under it, so the header reads as a pane of
//! its own over the moving page; scrolled back to the top, both are gone again. The body's
//! overlay scroll bar shows only while it scrolls or the pointer comes to its edge. All of it
//! rides the scroll through live values, so scrolling never rebuilds the view.

use std::rc::Rc;

use rune::{Anim, El, Live, ScrollFade, ScrollPos, ScrollSpec, Transition, col, el, row, text};

use super::nav::TAB_GAP;
use super::shell_style::{self, ISLAND_CLEAR, ISLAND_INSET, ShellStyle};
use super::sidebar::{self, Access, FADE_FLOOR, SIDEBAR_SPRING, SidebarState, TRAFFIC_LIGHTS_END};
use crate::surface::{self, SurfaceLevel};
use crate::theme::{HEADER_H, PANEL_INSET, PANEL_RADIUS, Paint};

/// How far a pane body's content dissolves under the header (top) and at the panel's foot, each
/// only while content is hidden past that edge.
const SCROLL_FADE: (f32, f32) = (20.0, 28.0);
/// The gap between the header and a pane's first section at rest.
const REST_TOP: f32 = 4.0;
/// Where the compact top bar's tools may start: 12 points past the zoom button.
const TOOLS_START: f32 = TRAFFIC_LIGHTS_END + 12.0;
/// The compact top bar's tool row, centred on the traffic lights' line (the pane header's
/// centre line in the full layout).
const TOOLS_H: f32 = 32.0;
const TOOLS_TOP: f32 = PANEL_INSET + (HEADER_H - TOOLS_H) / 2.0;
/// How far the compact nav strip fades an edge with tabs scrolled under it.
const NAV_FADE: f32 = 24.0;

const _: () = assert!(TOOLS_TOP + TOOLS_H / 2.0 == PANEL_INSET + HEADER_H / 2.0, "tools sit on the lights' line");
/// Where the sidebar's content starts by default: under its header, which holds the traffic
/// lights and the toggle on the pane header's centre line.
const SIDEBAR_TOP: f32 = PANEL_INSET + HEADER_H + 8.0;

type Controls = Box<dyn FnOnce(Paint, ShellStyle) -> Vec<El>>;

/// The window: a sidebar of navigation beside the content pane (`>= 800` pt), or a compact
/// horizontal top bar above the full-width pane (`< 800` pt), framed in a [`ShellStyle`].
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
    style: ShellStyle,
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
            style: ShellStyle::default(),
        }
    }

    /// How the window frames its sidebar and content ([`ShellStyle::FloatingPanel`] by
    /// default). Give [`NavItem::shell`](super::NavItem::shell) the same style.
    pub fn style(mut self, style: ShellStyle) -> Self {
        self.style = style;
        self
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
        self.controls = Some(Box::new(move |p: Paint, style: ShellStyle| {
            let state = state.fitted(p, style);
            let mut controls = Vec::new();
            if state.open {
                controls.push(sidebar::resize_handle(p, state, style, Rc::clone(&access)));
            }
            controls.push(sidebar::toggle(p, state, style, access));
            controls
        }));
        self
    }

    pub fn build(self, p: Paint) -> El {
        if p.layout.compact_nav { self.build_compact(p) } else { self.build_desktop(p) }
    }

    fn build_compact(self, p: Paint) -> El {
        let m = p.m;
        let style = self.style;
        let island = style == ShellStyle::FloatingSidebar;
        // The bar's content edge: the window's inset, or the island's own padding inside it.
        let edge = if island { ISLAND_INSET } else { PANEL_INSET };
        let lead_x = if island { ISLAND_INSET + edge } else { edge };
        let lead_pad = if self.top.is_some() { m.card_edge() } else { TOOLS_START - lead_x };
        let has_tools = !self.compact_head.is_empty() || !self.compact_foot.is_empty();
        // The tools sit on the lights' line whatever frames them.
        let tools_top = TOOLS_TOP - (lead_x - edge);
        // Both rows share the pane's edges: the tools end on its right edge, and the first
        // tab's pill starts on its left edge.
        let framed = style != ShellStyle::FloatingPanel;
        let mut topbar = col()
            .window_drag()
            .key(if framed { "topbar-rows" } else { "topbar" })
            .w_full()
            .pt(if has_tools { tools_top } else { edge })
            .pb(edge)
            .px(edge)
            .gap(edge);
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
        let bar = match style {
            ShellStyle::FloatingPanel => topbar,
            ShellStyle::FlushHairline => {
                col().w_full().fill(style.sidebar_ground(p)).child(topbar).child(shell_style::bar_rule(p))
            }
            ShellStyle::FloatingSidebar => col()
                .w_full()
                .pt(ISLAND_INSET)
                .px(ISLAND_INSET)
                .child(shell_style::island(p, "island").w_full().child(topbar)),
        };
        let bar = if framed { bar.key("topbar").window_drag() } else { bar }.role("navigation");
        let rule = Live::new(surface::scroll_rule_opacity(self.scroll_y));
        let pane = match style {
            ShellStyle::FloatingPanel => panel(p).mx(PANEL_INSET).mb(PANEL_INSET),
            _ => bleed().pl(style.content_pl()),
        };
        let pane = pane
            .child(header(p, &self.title, self.actions, 0.0, &rule))
            .child(pane_body(p, "body", self.body, Some(rule)));
        col()
            .key("window")
            .role("window")
            .fill(style.ground(p))
            .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
            .child(bar)
            .child(pane)
    }

    fn build_desktop(self, p: Paint) -> El {
        let m = p.m;
        let style = self.style;
        let island = style == ShellStyle::FloatingSidebar;
        let state = self.sidebar.unwrap_or_else(|| SidebarState::new(m.sidebar_w)).fitted(p, style);
        let (open, w) = (state.open, state.width);
        let top = self.top.unwrap_or(SIDEBAR_TOP);
        let (pl, pr) = style.sidebar_px(p);
        // An island travels its shadow's reach past the window's edge, so none of it lingers.
        let gone = if island { -(w + ISLAND_CLEAR) } else { -w };
        let mut inner = col()
            .key("sidebar-inner")
            // Pinned to the sidebar's end edge: it slides out as the sidebar narrows.
            .absolute(if open { 0.0 } else { gone }, 0.0)
            .w(w)
            .h_full()
            .pl(pl)
            .pr(pr)
            // The foot ends level with the panel's own inner rhythm, clear of the window's edge.
            .pb(style.sidebar_pb())
            .opacity(if open { 1.0 } else { FADE_FLOOR })
            .opacity_motion(SIDEBAR_SPRING);
        match style {
            ShellStyle::FloatingPanel => {}
            ShellStyle::FlushHairline => inner = inner.child(shell_style::hairline(p, w)),
            ShellStyle::FloatingSidebar => inner = inner.child(shell_style::island_frame(p)),
        }
        let inner = inner
            // The traffic lights and the toggle's slot, on the pane header's centre line.
            .child(el().key("sidebar-header").w_full().h(top).window_drag())
            .children(self.head)
            .child(col().key("nav").role("list").focus_group().focus_follows().children(self.nav))
            .child(el().key("spacer").grow(1.0))
            .children(self.foot);
        // The sidebar's width moves the pane's edge; its contents keep their width.
        let mut sidebar = el()
            .key("sidebar")
            .role("navigation")
            .w(if open { w } else { 0.0 })
            .h_full()
            .motion(SIDEBAR_SPRING);
        // The island casts its shadow past its slot; the others clip at their edge.
        if !island {
            sidebar = sidebar.clip_soft(0.0);
        }
        if let (ShellStyle::FlushHairline, Some(fill)) = (style, style.sidebar_fill(p)) {
            sidebar = sidebar.fill(fill);
        }
        let sidebar = sidebar.child(inner);
        let clearance = if self.controls.is_some() { sidebar::title_clearance(p, open, style) } else { 0.0 };
        let rule = Live::new(surface::scroll_rule_opacity(self.scroll_y));
        let pane = match style {
            ShellStyle::FloatingPanel => panel(p).ml(PANEL_INSET).mt(PANEL_INSET).mr(PANEL_INSET).mb(PANEL_INSET),
            // Full bleed to the window's top, right and bottom; the header still sits on the
            // lights' centre line.
            _ => bleed().pt(PANEL_INSET).pl(style.content_pl()),
        };
        let pane = pane
            .motion(SIDEBAR_SPRING)
            .child(header(p, &self.title, self.actions, clearance, &rule))
            .child(pane_body(p, "body", self.body, Some(rule)));
        let controls = self.controls.map(|controls| controls(p, style)).unwrap_or_default();
        row()
            .key("window")
            .role("window")
            .fill(style.ground(p))
            .w_full()
            .h_full()
            .hover_motion_within(Anim::INSTANT, Anim::INSTANT)
            .child(sidebar)
            .child(pane)
            // The empty inset above the pane moves the window, as a titlebar does.
            .child(el().key("drag-inset").absolute(0.0, 0.0).w_full().h(PANEL_INSET).window_drag())
            .children(controls)
    }
}

/// A full-bleed content pane: no panel of its own, the window's ground is its page.
fn bleed() -> El {
    col().key("panel").grow(1.0).shrink().min_w(0.0).min_h(0.0).clip_soft(0.0)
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

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
