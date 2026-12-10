//! ⌘K: a command palette over the window. Type to search every command by title, subtitle or
//! alias, ↑↓ / Ctrl+N / Ctrl+P / PageUp / PageDown move, ↵ runs (or drills into a submenu step),
//! Backspace on an empty query pops a step, and Esc closes (or, with
//! [`CommandPalette::clear_query_on_escape`], first clears what was typed).
//!
//! It opens and closes in the same frame and its highlight snaps from row to row, so a surface
//! summoned many times a day never waits on an animation. It is lit like every modal.
//!
//! One vertical spine runs through it: the search glyph sits on the rows' icon column, and the
//! query's first letter on the rows' title rail.

use std::rc::Rc;

use rune::{
    Anim, Color, El, PointerEvent, ScrollFade, ScrollSpec, Spring, TextStyle, Tx, WheelEvent, col, el, icon, rich,
    row, text,
};
use rune_kit::{FieldMetrics, TextInput};

use crate::motion;
use crate::surface::{self, SurfaceLevel};
use crate::theme::Paint;

/// The frame's corner, and the rows' inset from its edge: with `ROW_RADIUS` their corners are
/// concentric with the frame's.
pub const FRAME_RADIUS: f32 = 14.0;
pub const PAD: f32 = 6.0;
pub const ROW_RADIUS: f32 = FRAME_RADIUS - PAD;
pub const ROW_H: f32 = 36.0;
pub const WIDTH: f32 = 600.0;
/// The narrowest and widest [`CommandPalette::width`] takes.
pub const MIN_WIDTH: f32 = 280.0;
pub const MAX_WIDTH: f32 = 960.0;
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
/// A long list fades over this much at an edge while rows hide past it: under the search line
/// once scrolled, at the foot while more wait below.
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
mod render;
mod state;

pub use rank::{Match, rank, rank_with_subtitle};
pub use render::{highlight, palette_trigger};
use render::{empty, footer, heading, inner_rim, rule};
pub use state::{Hit, POINTER_SLOP, PaletteItem, PaletteKey, PaletteState, PaletteStep, RECENT, RECENT_LIMIT, search};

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
    landing: Rc<state::Landing>,
    width: f32,
    clear_on_escape: bool,
    sticky_headings: bool,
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
            landing: Rc::default(),
            width: WIDTH,
            clear_on_escape: false,
            sticky_headings: false,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The trigger focus goes back to when Esc, ⌘K or a press outside dismisses the palette. A
    /// command that closes it keeps the focus it asked for (`Tx::focus_when_shown` for a pane
    /// still coming in); without one, focus goes where it was before the palette opened.
    pub fn focus_return(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        if !key.trim().is_empty() {
            Rc::make_mut(&mut self.landing).trigger = Some(key);
        }
        self
    }

    /// Also returns focus to the trigger after a command that asked for none (`false` by default).
    pub fn restore_focus_on_run(mut self, restore: bool) -> Self {
        Rc::make_mut(&mut self.landing).on_run = restore;
        self
    }

    /// The frame's widest, clamped to [`MIN_WIDTH`]...[`MAX_WIDTH`] ([`WIDTH`] by default): a
    /// compact palette in a small window or a popover.
    pub fn width(mut self, width: f32) -> Self {
        self.width = if width.is_finite() { width.clamp(MIN_WIDTH, MAX_WIDTH) } else { WIDTH };
        self
    }

    /// Esc first clears a typed query and keeps the palette open; Esc on an empty query then
    /// pops a step or closes as usual (`false` by default: Esc closes at once).
    pub fn clear_query_on_escape(mut self, clear: bool) -> Self {
        self.clear_on_escape = clear;
        self
    }

    /// Pins each group's heading under the search line while its rows scroll (`false` by
    /// default).
    pub fn sticky_headings(mut self, sticky: bool) -> Self {
        self.sticky_headings = sticky;
        self
    }

    /// The frame alone.
    pub fn build(self, p: Paint) -> El {
        let active_items = self.state.active_items(&self.items);
        let hits = self.state.hits(&self.items);
        let selected = self.state.selected(hits.len());
        let in_step = !self.state.breadcrumbs().is_empty();
        // A step whose commands share one group already names it in its chip.
        let one_group = hits.windows(2).all(|pair| pair[0].section == pair[1].section);
        let show_headings = !(in_step && one_group);

        let park = Rc::clone(&self.access);
        let mut rows = col()
            .key("palette-rows")
            .role("listbox")
            .label("Commands")
            .w_full()
            .padding(PAD)
            .gap(1.0)
            // A wheel or trackpad scroll slides rows under a resting pointer: they mustn't take
            // the highlight from it. The scroll itself goes on to the viewport.
            .on_wheel(move |s: &mut S, _: WheelEvent, tx: &mut Tx| {
                park(s).park_pointer();
                tx.live_only();
                false
            });
        let mut section = None;
        let mut headings = 0usize;
        for (at, hit) in hits.iter().enumerate() {
            if show_headings && !hit.section.is_empty() && section != Some(hit.section.as_str()) {
                section = Some(hit.section.as_str());
                headings += 1;
                rows = rows.child(heading(p, &hit.section, self.sticky_headings));
            }
            rows = rows.child(self.row(p, active_items, at, hit, selected == Some(at)));
        }
        if hits.is_empty() {
            rows = rows.child(empty(p, in_step));
        }

        // Each edge fades only while rows hide past it: crisp top and bottom at rest, a linear
        // fade under the search line once scrolled, and at the foot while more wait below.
        let fades = list_height(hits.len(), headings) > ROWS_MAX_H;
        let mut scroll =
            col().key("palette-scroll").w_full().max_h(ROWS_MAX_H).scroll(ScrollSpec { stick_bottom: false }).child(rows);
        if fades {
            // A row the keyboard brings into view stops clear of the fade.
            scroll = scroll.scroll_fade(ScrollFade::strength(FADE).linear()).scroll_margin(FADE);
        }
        if self.sticky_headings && headings > 0 {
            // ...and of a heading stuck over the top.
            scroll = scroll.scroll_margin(if fades { FADE.max(HEADING_H) } else { HEADING_H });
        }

        let frame = col()
            .key("palette")
            .role("dialog")
            .label("Command palette")
            .w_full()
            .max_w(self.width)
            .shrink()
            .min_h(0.0)
            .clip_rounded(FRAME_RADIUS)
            .preserve_focus_on_press(true)
            // Whole the frame it mounts: a plain fade here would play on its own under the
            // motionless layer, so ⌘K would visibly flash in over a few frames.
            .transition(motion::shortcut_overlay())
            .child(self.head(p, selected.and_then(|at| hits.get(at)).map(|h| row_key(&active_items[h.item].id))))
            .child(rule(p, "palette-rule-top"))
            .child(scroll)
            .child(rule(p, "palette-rule-foot"))
            .child(footer(p, hits.len(), in_step));
        surface::apply(frame, p, SurfaceLevel::Overlay, FRAME_RADIUS)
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
        let (edit, change, landing) = (Rc::clone(&self.access), Rc::clone(&self.access), Rc::clone(&self.landing));
        let clear_on_escape = self.clear_on_escape;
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
            .on_key(move |s: &mut S, ev, tx| match access(s).key_clearing(ev, &items, clear_on_escape) {
                PaletteKey::Pass => false,
                PaletteKey::Moved { id, .. } => {
                    tx.local_only();
                    tx.instant();
                    tx.color_motion(Spring::NONE);
                    tx.scroll_into_view(row_key(&id));
                    true
                }
                PaletteKey::Run(id) => {
                    run(s, &id, tx);
                    landing.ran(access(s).is_open(), tx);
                    true
                }
                PaletteKey::PopStep | PaletteKey::Cleared => {
                    tx.local_only();
                    tx.instant();
                    true
                }
                PaletteKey::Close => {
                    tx.instant();
                    landing.dismissed(tx);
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
                .fill(surface::tint(p, 0.07, 0.05))
                .box_shadow(inner_rim(p, 0.06, 0.06))
                .on_press(move |s: &mut S, tx: &mut Tx| {
                    pop(s).pop_step();
                    tx.local_only();
                    tx.instant();
                })
                .child(text(step.title.clone()).font(p.tag()).color(p.text()).a11y_hidden())
                .child(icon(k.glyph.caret_right, 12.0).color(c.icon_faint).a11y_hidden());
            head = head.child(k.interactive(chip));
        }
        head.child(search).child(surface::mini_caps(p, "esc-hint", &["esc"], CAP_H))
    }

    fn row(&self, p: Paint, active_items: &[PaletteItem], at: usize, hit: &Hit, on: bool) -> El {
        let k = p.k;
        let c = &k.c;
        let item = &active_items[hit.item];
        let searching = !self.state.query().text.trim().is_empty();
        let (hover, press, after) = (Rc::clone(&self.access), Rc::clone(&self.access), Rc::clone(&self.access));
        let (run, landing) = (Rc::clone(&self.run), Rc::clone(&self.landing));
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
            Some(surface::mini_caps(p, "keys", &item.keys, CAP_H))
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
            .fill(if on { surface::tint(p, 0.075, 0.055) } else { Color::TRANSPARENT })
            // The highlight lands on the row in the next frame; it never fades between rows.
            .hover_motion(Anim::INSTANT, Anim::INSTANT)
            // Only a pointer that really moves takes the highlight: rows the keyboard or a scroll
            // slides under a resting pointer leave it where it was.
            .on_pointer_move_local(move |s: &mut S, ev: PointerEvent, tx: &mut Tx| {
                if hover(s).pointer_over(at, [ev.window_x, ev.window_y]) {
                    tx.local_only();
                    tx.instant();
                    tx.color_motion(Spring::NONE);
                } else {
                    tx.live_only();
                }
            })
            .on_press(move |s: &mut S, tx: &mut Tx| {
                if !submenu {
                    press(s).ran(&id);
                }
                run(s, &id, tx);
                landing.ran(after(s).is_open(), tx);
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
    /// outside or Escape closes it. Both appear and leave in the same frame, whatever the
    /// commit that opened it: the layer mounts everything it holds whole, and nothing in it
    /// carries an exit fade.
    pub fn mount(self, p: Paint, layer: &mut Vec<El>) {
        let (dismiss, landing) = (Rc::clone(&self.access), Rc::clone(&self.landing));
        let frame = self.build(p);
        let scrim = p.k.c.scrim;
        layer.push(
            el().key("palette-scrim")
                .role("none")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(scrim.alpha(scrim.a * if p.dark() { 0.7 } else { 0.35 }))
                .transition(motion::shortcut_overlay())
                .a11y_hidden(),
        );
        // Dismissals hand focus back themselves: `El::focus_return` would fire after commands too.
        let modal_frame = frame.modal_tx(true, move |s: &mut S, tx: &mut Tx| {
            dismiss(s).close();
            tx.instant();
            landing.dismissed(tx);
        });
        layer.push(
            col()
                .key("palette-layer")
                .role("none")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pt(TOP)
                .pb(24.0)
                .px(24.0)
                .items_center()
                .transition(motion::shortcut_overlay())
                // Every row, heading and keycap lands whole too: a node new to an animated
                // commit otherwise fades in on its own, even under a parent that doesn't.
                .instant_entrances()
                .child(modal_frame),
        );
    }
}

/// The list's natural height: its padding, rows, headings and the one-point gaps between them.
pub fn list_height(rows: usize, headings: usize) -> f32 {
    let items = rows + headings;
    2.0 * PAD + rows as f32 * ROW_H + headings as f32 * HEADING_H + items.saturating_sub(1) as f32
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
