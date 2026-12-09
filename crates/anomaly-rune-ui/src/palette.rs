//! ⌘K: a command palette over the window. Type to search every command by title, subtitle or
//! alias, ↑↓ / Ctrl+N / Ctrl+P / PageUp / PageDown move, ↵ runs (or drills into a submenu step),
//! Backspace on an empty query pops a step, and Esc closes.
//!
//! It opens and closes in the same frame, and the highlight snaps from row to row: a surface
//! people summon many times a day never makes them wait on an animation.
//!
//! One vertical spine runs through it: the search glyph sits on the rows' icon column, and the
//! query's first letter on the rows' title rail.

use std::rc::Rc;

use rune::{Color, El, ScrollSpec, Shadow, Span, TextStyle, Transition, Tx, TxHandler, col, el, icon, rich, row, text};
use rune_kit::{FieldMetrics, Kit, TextInput};

use crate::theme::Paint;

/// The frame's corner, and the rows' inset from its edge: with `ROW_RADIUS` their corners are
/// concentric with the frame's.
pub const FRAME_RADIUS: f32 = 14.0;
pub const PAD: f32 = 6.0;
pub const ROW_RADIUS: f32 = FRAME_RADIUS - PAD;
pub const ROW_H: f32 = 36.0;
pub const WIDTH: f32 = 600.0;
/// A row's content inset inside its highlight, so icons sit `PAD + INSET` from the frame.
const INSET: f32 = 10.0;
const ICON: f32 = 16.0;
/// Between a row's icon and its title.
const ICON_GAP: f32 = 10.0;
/// The search line and the bar of keys at the foot.
const HEAD_H: f32 = 52.0;
const FOOT_H: f32 = 38.0;
/// A group's quiet label, its words in its lower part.
const HEADING_H: f32 = 28.0;
/// Rows scroll past this, which lands mid-row in a long list so the cut reads as more below.
const ROWS_MAX_H: f32 = 410.0;
/// A long list fades out over this much at its foot.
const FADE: f32 = 24.0;
/// How far down the window the frame starts.
const TOP: f32 = 96.0;
/// A miniature keycap: rows and the search line, then the footer's smaller set.
const CAP_H: f32 = 20.0;
const FOOT_CAP_H: f32 = 18.0;
/// The query's type: a step above row titles, so the search reads as the frame's subject.
const QUERY: TextStyle = TextStyle::new(15.0, 440.0).lh(20.0);
/// A matched character's weight against a row title's regular one.
const MATCH_WEIGHT: f32 = 600.0;

/// The rail every row's title starts on, from the frame's edge.
pub const TITLE_RAIL: f32 = PAD + INSET + ICON + ICON_GAP;

const _: () = assert!(ROW_RADIUS == 8.0);
const _: () = assert!(ROW_H + 2.0 * PAD < HEAD_H);
const _: () = assert!(CAP_H < ROW_H && FOOT_CAP_H < FOOT_H);
const _: () = assert!(TITLE_RAIL == 42.0);

mod rank;
mod state;

pub use rank::Match;
pub use rank::rank;
pub use rank::rank_with_subtitle;
pub use state::Hit;
pub use state::PaletteItem;
pub use state::PaletteKey;
pub use state::PaletteState;
pub use state::PaletteStep;
pub use state::RECENT;
pub use state::RECENT_LIMIT;
pub use state::search;

/// A row's element key.
pub fn row_key(id: &str) -> String {
    format!("palette-row-{id}")
}

type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut PaletteState>;
type Run<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

/// The palette's frame and its mount: `CommandPalette::new(&s.palette, items, |s| &mut
/// s.palette, run).mount(p, &mut layer)`.
pub struct CommandPalette<S> {
    state: PaletteState,
    items: Rc<Vec<PaletteItem>>,
    access: Access<S>,
    run: Run<S>,
    placeholder: String,
    focus_return: Option<String>,
}

impl<S: 'static> CommandPalette<S> {
    pub fn new(
        state: &PaletteState,
        items: Vec<PaletteItem>,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut PaletteState + 'static,
        run: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        Self {
            state: state.clone(),
            items: Rc::new(items),
            access: Rc::new(access),
            run: Rc::new(run),
            placeholder: "Search commands…".to_owned(),
            focus_return: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Element key that receives focus back when the palette closes.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        if !key.trim().is_empty() {
            self.focus_return = Some(key);
        }
        self
    }

    /// The frame alone.
    pub fn build(self, p: Paint) -> El {
        let k = p.k;
        let active_items = self.state.active_items(&self.items);
        let hits = self.state.hits(&self.items);
        let selected = self.state.selected(hits.len());
        let in_step = !self.state.breadcrumbs().is_empty();
        // A step whose commands share one group already names it in its chip.
        let one_group = hits.windows(2).all(|pair| pair[0].section == pair[1].section);
        let show_headings = !(in_step && one_group);

        let mut rows = col().key("palette-rows").role("listbox").label("Commands").w_full().padding(PAD).gap(1.0);
        let mut section = None;
        let mut headings = 0usize;
        for (at, hit) in hits.iter().enumerate() {
            if show_headings && !hit.section.is_empty() && section != Some(hit.section.as_str()) {
                section = Some(hit.section.as_str());
                headings += 1;
                rows = rows.child(heading(p, &hit.section));
            }
            rows = rows.child(self.row(p, active_items, at, hit, selected == Some(at)));
        }
        if hits.is_empty() {
            rows = rows.child(empty(p, in_step));
        }

        let mut scroll =
            col().key("palette-scroll").w_full().max_h(ROWS_MAX_H).scroll(ScrollSpec { stick_bottom: false }).child(rows);
        if list_height(hits.len(), headings) > ROWS_MAX_H {
            scroll = scroll.clip_fade(0.0, 0.0, 0.0, FADE);
        }

        let frame = col()
            .key("palette")
            .role("dialog")
            .label("Command palette")
            .w_full()
            .max_w(WIDTH)
            .shrink()
            .min_h(0.0)
            .radius(FRAME_RADIUS)
            .continuous_corners()
            .fill(surface(k))
            .clip_rounded(FRAME_RADIUS)
            .preserve_focus_on_press(true)
            .child(self.head(p, selected.and_then(|at| hits.get(at)).map(|h| row_key(&active_items[h.item].id))))
            .child(rule(p, "palette-rule-top"))
            .child(scroll)
            .child(rule(p, "palette-rule-foot"))
            .child(footer(p, hits.len(), in_step));
        lift(k, frame)
    }

    /// The search line: glyph on the icon column, any steps as chips, the query on the title
    /// rail, and `esc` on the keycaps' right edge.
    fn head(&self, p: Paint, active_row: Option<String>) -> El {
        let k = p.k;
        let c = &k.c;
        let crumbs = self.state.breadcrumbs();
        let placeholder =
            crumbs.last().map_or_else(|| self.placeholder.clone(), |step| step.placeholder.clone());
        let (access, items, run) = (Rc::clone(&self.access), Rc::clone(&self.items), Rc::clone(&self.run));
        let (edit, change) = (Rc::clone(&self.access), Rc::clone(&self.access));
        // The field pads its text by this much; pulling it back lands the text on the rail.
        let field_pad = k.metrics.field.unwrap_or_else(|| FieldMetrics::kit(k)).padding_x;

        let mut search = TextInput::new(self.state.query())
            .plain()
            .autofocus()
            .placeholder(placeholder)
            .text_style(QUERY)
            .width(None)
            .on_edit(move |s: &mut S| edit(s).query_mut())
            .on_change(move |s: &mut S, _| change(s).query_changed())
            .on_key(move |s: &mut S, ev, tx| match access(s).key(ev, &items) {
                PaletteKey::Pass => false,
                PaletteKey::Moved { id, .. } => {
                    tx.local_only();
                    tx.instant();
                    tx.scroll_into_view(row_key(&id));
                    true
                }
                PaletteKey::Run(id) => {
                    run(s, &id, tx);
                    // A step pushed in place swaps the list at once; a command that closed the
                    // palette keeps whatever motion it started (a toast sliding in).
                    if access(s).is_open() {
                        tx.instant();
                    }
                    true
                }
                PaletteKey::PopStep => {
                    tx.local_only();
                    tx.instant();
                    true
                }
                PaletteKey::Close => {
                    tx.instant();
                    true
                }
            })
            .build(k)
            .key("palette-search")
            .role("combobox")
            .label("Search commands")
            .expanded(true)
            .controls("palette-rows")
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .ml(-field_pad);
        if let Some(active_id) = active_row {
            search = search.active_descendant(active_id);
        }

        let mut head = row()
            .key("palette-head")
            .w_full()
            .h(HEAD_H)
            .pl(PAD + INSET)
            .pr(PAD + INSET)
            .center_y()
            .child(icon(k.glyph.search, ICON).key("glyph").color(c.icon_muted).a11y_hidden())
            .child(el().key("glyph-gap").w(ICON_GAP));
        for (depth, step) in crumbs.iter().enumerate() {
            let pop = Rc::clone(&self.access);
            let chip = row()
                .key(format!("palette-crumb-{depth}"))
                .role("button")
                .label(format!("Back from {}", step.title))
                .h(24.0)
                .pl(8.0)
                .pr(5.0)
                .mr(8.0)
                .gap(2.0)
                .center_y()
                .radius(6.0)
                .continuous_corners()
                .fill(tint(k, 0.07, 0.05))
                .box_shadow(rim(k, 0.06, 0.06, true))
                .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                    pop(s).pop_step();
                    tx.local_only();
                    tx.instant();
                })
                .child(text(step.title.clone()).font(p.tag()).color(p.text()).a11y_hidden())
                .child(icon(k.glyph.caret_right, 12.0).color(c.icon_faint).a11y_hidden());
            head = head.child(k.interactive(chip));
        }
        head.child(search).child(keycaps(p, "esc-hint", &["esc"], CAP_H))
    }

    fn row(&self, p: Paint, active_items: &[PaletteItem], at: usize, hit: &Hit, on: bool) -> El {
        let k = p.k;
        let c = &k.c;
        let item = &active_items[hit.item];
        let searching = !self.state.query().text.trim().is_empty();
        let (hover, press, after) = (Rc::clone(&self.access), Rc::clone(&self.access), Rc::clone(&self.access));
        let run = Rc::clone(&self.run);
        let id = item.id.clone();
        let submenu = item.submenu;

        // Searching, the title steps down so the letters that matched stand out at full ink.
        let rest = if searching && !hit.indices.is_empty() { c.text_muted } else { c.text_base };
        let title = rich(item.title.clone(), highlight(&item.title, &hit.indices, c.text_base))
            .key("title")
            .font(p.row_title())
            .color(rest)
            .truncate()
            .a11y_hidden();

        let trailing = if submenu {
            Some(
                icon(k.glyph.caret_right, 14.0)
                    .key("submenu")
                    .color(if on { c.icon_muted } else { c.icon_faint })
                    .a11y_hidden(),
            )
        } else if !item.keys.is_empty() {
            Some(keycaps(p, "keys", &item.keys, CAP_H))
        } else {
            None
        };

        let mut built = row()
            .key(row_key(&item.id))
            .role("option")
            .label(item.title.clone())
            .focus_selected(on)
            .w_full()
            .h(ROW_H)
            .px(INSET)
            .gap(ICON_GAP)
            .radius(ROW_RADIUS)
            .continuous_corners()
            .center_y()
            .fill(if on { tint(k, 0.075, 0.055) } else { Color::TRANSPARENT })
            .on_hover_handler(TxHandler::new(move |s: &mut S, tx: &mut Tx| {
                let st = hover(s);
                if st.selected(usize::MAX) == Some(at) {
                    tx.live_only();
                } else {
                    tx.local_only();
                    tx.instant();
                    st.select(at);
                }
            }))
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                if !submenu {
                    press(s).ran(&id);
                }
                run(s, &id, tx);
                if after(s).is_open() {
                    tx.instant();
                }
            })
            .child(match item.icon {
                Some(glyph) => {
                    icon(glyph, ICON).key("icon").color(if on { c.icon_base } else { c.icon_muted }).a11y_hidden()
                }
                None => el().key("icon").size(ICON, ICON).a11y_hidden(),
            })
            .child(
                row()
                    .key("words")
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(8.0)
                    .center_y()
                    .child(title.shrink())
                    .children(item.subtitle.clone().map(|sub| {
                        text(sub).key("subtitle").font(p.description()).color(p.faint()).shrink().truncate().a11y_hidden()
                    })),
            )
            .children(trailing);
        if let Some(ref sub) = item.subtitle {
            built = built.description(sub.clone());
        }
        built
    }

    /// Mounts the frame on `layer` over a light scrim, near the top of the window. A press
    /// outside or Escape closes it. Both appear and leave in the same frame.
    pub fn mount(self, p: Paint, layer: &mut Vec<El>) {
        let dismiss = Rc::clone(&self.access);
        let focus_return = self.focus_return.clone();
        let frame = self.build(p);
        let scrim = p.k.c.scrim;
        layer.push(
            el().key("palette-scrim")
                .role("none")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(scrim.alpha(scrim.a * if p.dark() { 0.7 } else { 0.35 }))
                .transition(Transition::none())
                .a11y_hidden(),
        );
        let mut modal_frame = frame.modal(true, move |s: &mut S| dismiss(s).close());
        if let Some(ret) = focus_return {
            modal_frame = modal_frame.focus_return(ret);
        }
        layer.push(
            col()
                .key("palette-layer")
                .role("none")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pt(TOP)
                .pb(24.0)
                .px(24.0)
                .items_center()
                .transition(Transition::none())
                .child(modal_frame),
        );
    }
}

/// The list's natural height: its padding, rows, headings and the one-point gaps between them.
pub fn list_height(rows: usize, headings: usize) -> f32 {
    let items = rows + headings;
    2.0 * PAD + rows as f32 * ROW_H + headings as f32 * HEADING_H + items.saturating_sub(1) as f32
}

/// The frame's ground: the page's own surface in light, the raised surface in dark so the frame
/// reads as nearer than the window under the scrim.
fn surface(k: &Kit) -> Color {
    if k.dark { k.c.surface_raised } else { k.c.bg_base }
}

/// A translucent neutral: white at `dark` in dark mode, black at `light` in light mode.
fn tint(k: &Kit, dark: f32, light: f32) -> Color {
    if k.dark { k.light(dark) } else { k.dark_a(light) }
}

/// A half-point ring: outside the shape, or inside it when `inset`.
fn rim(k: &Kit, dark: f32, light: f32, inset: bool) -> Shadow {
    Shadow { spread: 0.5, color: tint(k, dark, light), inset, ..Shadow::default() }
}

/// The frame's depth: a wide ambient fall, a nearer key shadow, a tight contact line, then a
/// luminous half-point rim on top, and in dark a catch-light along the top inner edge.
fn lift(k: &Kit, frame: El) -> El {
    let (ambient, key, contact) = if k.dark { (0.42, 0.32, 0.5) } else { (0.14, 0.1, 0.06) };
    let cast = |y: f32, blur: f32, a: f32| Shadow { y, blur, color: k.dark_a(a), ..Shadow::default() };
    let frame = frame
        .box_shadow(cast(28.0, 64.0, ambient))
        .box_shadow(cast(10.0, 24.0, key))
        .box_shadow(cast(1.0, 2.0, contact))
        .box_shadow(rim(k, 0.16, 0.1, false));
    if k.dark {
        frame.box_shadow(Shadow { y: 0.5, color: k.light(0.06), inset: true, ..Shadow::default() })
    } else {
        frame
    }
}

/// Miniature keycaps for a shortcut: one square-or-wider cap per key, on a translucent fill
/// with a half-point inner rim.
fn keycaps<K: AsRef<str>>(p: Paint, key: &str, keys: &[K], h: f32) -> El {
    let k = p.k;
    let font = TextStyle { line_height: 12.0, ..p.tag() };
    let font = if h < CAP_H { TextStyle { size: 10.5, ..font } } else { font };
    row().key(key.to_owned()).gap(3.0).center_y().a11y_hidden().children(
        keys.iter().enumerate().map(|(at, legend)| {
            let legend = legend.as_ref();
            let shown = if legend.chars().count() == 1 { legend.to_uppercase() } else { legend.to_owned() };
            row()
                .key(format!("cap-{at}"))
                .min_w(h)
                .h(h)
                .px(5.0)
                .center()
                .radius(5.0)
                .continuous_corners()
                .fill(tint(k, 0.07, 0.045))
                .box_shadow(rim(k, 0.05, 0.06, true))
                .child(text(shown).font(font).color(k.c.text_muted))
        }),
    )
}

fn heading(p: Paint, label: &str) -> El {
    row()
        .key(format!("palette-heading-{label}"))
        .role("heading")
        .level(3)
        .w_full()
        .h(HEADING_H)
        .px(INSET)
        .pb(6.0)
        .items_end()
        .child(text(label.to_owned()).font(p.tag()).color(p.faint()))
}

/// What the empty list means and the way out: a quieter search, or the step's way back.
fn empty(p: Paint, in_step: bool) -> El {
    let hint = if in_step {
        "Try a different word, or press ⌫ to go back."
    } else {
        "Try a different or shorter word."
    };
    col()
        .key("palette-empty")
        .role("status")
        .w_full()
        .py(28.0)
        .gap(6.0)
        .items_center()
        .child(icon(p.k.glyph.search, 20.0).key("glyph").color(p.k.c.icon_faint).mb(4.0).a11y_hidden())
        .child(text("No matching commands").key("title").font(p.strong()).color(p.muted()))
        .child(text(hint).key("hint").font(p.description()).color(p.faint()))
}

fn rule(p: Paint, key: &str) -> El {
    el().key(key).w_full().h(p.hair.max(0.5)).fill(tint(p.k, 0.07, 0.07)).a11y_hidden()
}

fn footer(p: Paint, count: usize, in_step: bool) -> El {
    let hint = |key: &str, keys: &[&str], label: &str| {
        row()
            .key(key)
            .gap(6.0)
            .center_y()
            .child(keycaps(p, "keys", keys, FOOT_CAP_H))
            .child(text(label.to_owned()).font(p.meta()).color(p.muted()))
    };
    row()
        .key("palette-foot")
        .w_full()
        .h(FOOT_H)
        .px(PAD + INSET)
        .gap(16.0)
        .center_y()
        .fill(tint(p.k, 0.02, 0.02))
        // With nothing listed there's nothing to move to or run.
        .children((count > 0).then(|| hint("hint-move", &["↑", "↓"], "Navigate")))
        .children((count > 0).then(|| hint("hint-run", &["↵"], "Run")))
        .children(in_step.then(|| hint("hint-back", &["⌫"], "Back")))
        .child(el().key("space").grow(1.0))
        .child(
            text(if count == 1 { "1 command".to_owned() } else { format!("{count} commands") })
                .key("count")
                .font(p.tabular(p.meta()))
                .color(p.faint()),
        )
}

/// Spans that brighten and embolden the matched characters of `title`.
pub fn highlight(title: &str, indices: &[usize], color: Color) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for (at, (byte, ch)) in title.char_indices().enumerate() {
        if indices.binary_search(&at).is_err() {
            continue;
        }
        let (start, end) = (byte as u32, (byte + ch.len_utf8()) as u32);
        match spans.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => spans.push(Span { start, end, color: Some(color), weight: Some(MATCH_WEIGHT), ..Span::default() }),
        }
    }
    spans
}

/// The sidebar pill that opens the palette: a search glyph, a label and its keys.
pub fn palette_trigger(p: Paint, key: &str, label: &str, keys: &[&str]) -> El {
    let k = p.k;
    let c = &k.c;
    let mut pill = row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .h(p.m.row_h_compact)
        .pl(p.m.sidebar_px)
        .pr(4.0)
        .gap(8.0)
        .center_y()
        .radius(p.m.radii.md)
        .continuous_corners()
        .fill(c.bg_base)
        .focusable(true)
        .focus_ring(2.0, 0.0, c.border_focus)
        .child(icon(k.glyph.search, 14.0).key("icon").color(c.icon_muted).a11y_hidden())
        .child(
            text(label.to_owned())
                .key("label")
                .font(p.row_title())
                .color(p.muted())
                .grow(1.0)
                .truncate()
                .a11y_hidden(),
        )
        .child(rune_kit::Keybind::new(keys).build(k).key("keys").a11y_hidden());
    for shadow in k.shadow_layers(&k.elevation.button_neutral) {
        pill = pill.box_shadow(shadow);
    }
    k.interactive(pill)
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;