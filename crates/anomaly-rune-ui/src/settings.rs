//! The settings page: a shell (sidebar beside a raised panel with a header and a centred,
//! fading scroll body), titled sections of raised cards, and rows on one text rail.
//!
//! Every row is a [`SettingsRow`]: an optional leading icon, a title, an optional status line
//! (description, status or problem) under it on the same rail, and zero, one or two trailing
//! controls ending on the control rail.

use rune::{Anim, El, Icon, ScrollSpec, Transition, col, el, icon, row, text};
use rune_kit::{Menu, MenuItem, Placement, Select, SelectAppearance, Switch};

use crate::theme::{Paint, SECTION_LABEL_LINE, Tone};

/// Narrower than this, a row moves its controls below the copy instead of squeezing the
/// description to a word per line.
const COPY_MIN_WIDTH: f32 = 100.0;
/// How far a pane body's content dissolves under the header (top) and at the panel's foot.
const SCROLL_FADE: (f32, f32) = (18.0, 28.0);
/// The gap between the header and a pane's first section at rest.
const REST_TOP: f32 = 4.0;

/// One setting.
pub struct SettingsRow {
    key: String,
    title: String,
    icon: Option<&'static Icon>,
    tag: Option<El>,
    line: Option<(String, Tone)>,
    controls: Vec<El>,
    switch: Option<bool>,
}

impl SettingsRow {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), icon: None, tag: None, line: None, controls: Vec::new(), switch: None }
    }

    /// A 16-point glyph on the rows' shared icon spine.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// A small chip after the title ("Beta", a count).
    pub fn tag(mut self, tag: El) -> Self {
        self.tag = Some(tag);
        self
    }

    /// What the setting does, in muted copy under the title.
    pub fn description(self, copy: impl Into<String>) -> Self {
        self.status(copy, Tone::Muted)
    }

    /// A live state under the title ("Synced 2 minutes ago") in `tone`.
    pub fn status(mut self, copy: impl Into<String>, tone: Tone) -> Self {
        self.line = Some((copy.into(), tone));
        self
    }

    /// Why the setting isn't working, in the danger colour.
    pub fn problem(self, copy: impl Into<String>) -> Self {
        self.status(copy, Tone::Danger)
    }

    /// A trailing control. Two at most read well: a quiet action and the main control.
    pub fn control(mut self, control: El) -> Self {
        self.controls.push(control);
        self
    }

    /// The row is a switch: it takes focus and presses, the switch shows the state. Attach the
    /// toggle to the built row with `.on_press`.
    pub fn switch(mut self, p: Paint, on: bool) -> Self {
        self.switch = Some(on);
        self.controls.push(Switch::new(on).build(p.k).key("switch").focusable(false).a11y_hidden());
        self
    }

    pub fn build(self, p: Paint) -> El {
        let m = p.m;
        let described = self.line.is_some();
        let title = text(self.title.clone()).key("title").font(p.row_title()).color(p.text()).a11y_hidden();
        let title_line = match self.tag {
            None => title,
            Some(tag) => row().key("title-line").gap(6.0).center_y().child(title).child(tag),
        };
        let said = self.line.as_ref().map(|(copy, _)| copy.clone());
        let copy = col()
            .key("copy")
            .w(COPY_MIN_WIDTH)
            .min_w(COPY_MIN_WIDTH)
            .grow(1.0)
            .gap(2.0)
            .child(title_line)
            .children(self.line.map(|(copy, tone)| {
                text(copy).key("line").font(p.description()).color(p.tone(tone)).wrap().a11y_hidden()
            }));
        let lead = match self.icon {
            None => copy,
            Some(glyph) => {
                let lead = row()
                    .key("lead")
                    .w(COPY_MIN_WIDTH + m.icon_lead)
                    .min_w(COPY_MIN_WIDTH + m.icon_lead)
                    .grow(1.0)
                    .gap(m.icon_lead - m.icon);
                let glyph = icon(glyph, m.icon).key("icon").color(p.k.c.icon_base).a11y_hidden();
                // Level with the title's words: beside a lone title, on the title's line above a
                // description, never between the two.
                if described {
                    lead.items_start().child(glyph.mt(2.0)).child(copy)
                } else {
                    lead.center_y().child(glyph).child(copy)
                }
            }
        };
        let mut controls = self.controls;
        let trailing = match controls.len() {
            0 => None,
            1 => controls.pop(),
            _ => Some(row().key("controls").gap(8.0).center_y().children(controls)),
        };
        let mut built = row()
            .key(self.key)
            .min_h(if described { m.row_h_described } else { m.row_h })
            .px(m.row_px)
            .py(m.row_py)
            .gaps(8.0, m.row_gap)
            .center_y()
            .justify_between()
            .flex_wrap()
            .label(self.title)
            .child(lead)
            .children(trailing);
        if let Some(said) = said {
            built = built.description(said);
        }
        if let Some(on) = self.switch {
            built = built.role("switch").checked(on).focusable(true).focus_ring(2.0, -2.0, p.k.c.border_focus);
        }
        built
    }
}

/// A raised card of rows with hairline separators between them. The card has no padding: rows
/// reach its edges and take its corners, so a row's fill is full-bleed.
pub struct SettingsCard {
    key: String,
    rows: Vec<El>,
}

impl SettingsCard {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), rows: Vec::new() }
    }

    pub fn row(mut self, row: El) -> Self {
        self.rows.push(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let radius = p.m.radii.lg;
        let last = self.rows.len().saturating_sub(1);
        let mut card = p.surface(col().key(self.key));
        for (index, row) in self.rows.into_iter().enumerate() {
            if index > 0 {
                card = card.child(
                    el().key(format!("sep{index}")).h(p.hair).mx(p.m.row_px).fill(p.k.c.border_muted).a11y_hidden(),
                );
            }
            let top = if index == 0 { radius } else { 0.0 };
            let bottom = if index == last { radius } else { 0.0 };
            card = card.child(row.corners([top, top, bottom, bottom]));
        }
        card
    }
}

/// A titled card of rows, with an optional accessory (a caption or a small control) on the
/// label's line, ending where the rows' controls do.
pub struct SettingsSection {
    key: String,
    title: String,
    accessory: Option<El>,
    card: SettingsCard,
    below: Vec<El>,
}

impl SettingsSection {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), accessory: None, card: SettingsCard::new("card"), below: Vec::new() }
    }

    pub fn accessory(mut self, accessory: El) -> Self {
        self.accessory = Some(accessory);
        self
    }

    /// Quiet copy on the label's line.
    pub fn caption(self, p: Paint, copy: impl Into<String>) -> Self {
        self.accessory(caption(p, copy))
    }

    pub fn row(mut self, row: El) -> Self {
        self.card = self.card.row(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.card = self.card.rows(rows);
        self
    }

    /// Free content under the card, on the card edge (a note, a preview).
    pub fn below(mut self, content: El) -> Self {
        self.below.push(content);
        self
    }

    pub fn build(self, p: Paint) -> El {
        col()
            .key(self.key)
            .gap(p.m.label_gap)
            .child(section_header(p, &self.title, self.accessory))
            .child(self.card.build(p))
            .children(self.below)
    }
}

/// A section's label line on its own, on the text rail, for content laid out under it.
pub fn section_header(p: Paint, title: &str, accessory: Option<El>) -> El {
    row()
        .key("header")
        .h(SECTION_LABEL_LINE)
        .mx(p.m.row_px)
        .gap(8.0)
        .center_y()
        .child(p.section_label(title).grow(1.0))
        .children(accessory)
}

/// Quiet copy for a section label's line.
pub fn caption(p: Paint, copy: impl Into<String>) -> El {
    text(copy.into()).key("caption").font(p.meta()).color(p.muted())
}

/// A settings page: its sections, `section_gap` apart.
pub fn page(p: Paint, key: impl Into<String>, sections: impl IntoIterator<Item = El>) -> El {
    col().key(key).gap(p.m.section_gap).children(sections)
}

/// A select field whose choices open in an anchored menu above the page: the value and a
/// chevron, as every row's choice is drawn. Assistive technology reads it as `name` with the
/// chosen option as its value. `set_open` opens and closes it; `choose` takes the picked index.
#[allow(clippy::too_many_arguments)]
pub fn select<S: 'static>(
    p: Paint,
    key: &str,
    name: &str,
    options: &[&str],
    selected: usize,
    open: bool,
    set_open: impl Fn(&mut S, bool) + Clone + 'static,
    choose: impl Fn(&mut S, usize) + Clone + 'static,
    layer: &mut Vec<El>,
) -> El {
    let label = options.get(selected).copied().unwrap_or_default();
    let toggle = set_open.clone();
    let trigger = Select::new::<&str>(format!("{key}-field"), &[])
        .appearance(SelectAppearance::Inline)
        .current(Some(label))
        .open(open)
        .trigger(p.k)
        .on_press(move |s: &mut S| toggle(s, !open))
        .label(name.to_owned())
        .a11y_value(label.to_owned())
        .mr(-8.0);
    let close = set_open.clone();
    let mut menu = Menu::new(key)
        .trigger(trigger)
        .placement(Placement::BottomEnd)
        .gutter(4.0)
        .min_width(220.0)
        .open(open)
        .on_close(move |s: &mut S| close(s, false));
    for (index, option) in options.iter().enumerate() {
        let (choose, set_open) = (choose.clone(), set_open.clone());
        menu = menu.item(MenuItem::new(*option).checked(index == selected).on_select(move |s: &mut S| {
            choose(s, index);
            set_open(s, false);
        }));
    }
    menu.build(p.k, layer)
}

/// One navigation item in the shell's sidebar. Attach the press with `.on_press_tx`.
pub struct NavItem {
    key: String,
    title: String,
    icon: &'static Icon,
    selected: bool,
    trailing: Option<El>,
}

impl NavItem {
    pub fn new(key: impl Into<String>, icon: &'static Icon, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), icon, selected: false, trailing: None }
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

    pub fn build(self, p: Paint) -> El {
        let c = &p.k.c;
        let on = self.selected;
        let item = row()
            .key(self.key)
            .role("button")
            .label(self.title.clone())
            .h(p.m.row_h_compact)
            .px(p.m.sidebar_px)
            .gap(8.0)
            .center_y()
            .radius(p.m.radii.sm)
            .continuous_corners()
            .child(icon(self.icon, p.m.icon).key("icon").color(if on { c.icon_base } else { c.icon_muted }))
            .child(
                text(self.title)
                    .key("title")
                    .font(p.row_title())
                    .color(if on { c.text_base } else { c.text_muted })
                    .grow(1.0)
                    .truncate()
                    .a11y_hidden(),
            )
            .children(self.trailing);
        let item = if on { item.fill(c.layer_02) } else { item };
        p.k.interactive(item).focusable(true).focus_selected(on).focus_ring(2.0, -2.0, c.border_focus)
    }
}

/// A quiet label over a group of navigation items.
pub fn nav_group(p: Paint, key: impl Into<String>, label: &str) -> El {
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

/// The window: a sidebar of navigation beside a raised panel holding a header and the pane.
pub struct SettingsShell {
    title: String,
    head: Vec<El>,
    nav: Vec<El>,
    foot: Vec<El>,
    actions: Vec<El>,
    body: El,
    top: Option<f32>,
}

impl SettingsShell {
    pub fn new(title: impl Into<String>, body: El) -> Self {
        Self { title: title.into(), head: Vec::new(), nav: Vec::new(), foot: Vec::new(), actions: Vec::new(), body, top: None }
    }

    /// Content at the sidebar's top, above the navigation (an app name, a search pill).
    pub fn head(mut self, el: El) -> Self {
        self.head.push(el);
        self
    }

    /// Navigation items and group labels, top to bottom.
    pub fn nav(mut self, items: impl IntoIterator<Item = El>) -> Self {
        self.nav.extend(items);
        self
    }

    /// Content at the sidebar's foot (appearance switches, the version).
    pub fn foot(mut self, el: El) -> Self {
        self.foot.push(el);
        self
    }

    /// Controls at the header's end, on the control rail.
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

