//! ⌘K: a command palette over the window. Type to search every command by title, subtitle or
//! alias, ↑↓ / Ctrl+N / Ctrl+P / PageUp / PageDown move, ↵ runs (or drills into a submenu step),
//! Backspace on an empty query pops a step, and Esc closes.

use std::rc::Rc;

use rune::{Color, El, ScrollSpec, Span, SpringPair, Transition, Tx, TxHandler, col, el, icon, rich, row, text};
use rune_kit::{Keybind, TextInput};

use crate::theme::Paint;

/// The card's corner, and the rows' inset from its edge: with `ROW_RADIUS` their corners are
/// concentric with the card's.
pub const RADIUS: f32 = 14.0;
pub const PAD: f32 = 6.0;
pub const ROW_RADIUS: f32 = RADIUS - PAD;
pub const ROW_H: f32 = 34.0;
pub const WIDTH: f32 = 560.0;
/// The search line and the bar of keys at the foot.
const HEAD_H: f32 = 48.0;
const FOOT_H: f32 = 34.0;
/// A group's quiet label, its words in its lower part.
const HEADING_H: f32 = 26.0;
/// Rows scroll past this.
const ROWS_MAX_H: f32 = 352.0;
/// How far down the window the card starts.
const TOP: f32 = 88.0;

const _: () = assert!(ROW_RADIUS == 8.0);
const _: () = assert!(ROW_H + 2.0 * PAD < HEAD_H);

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

/// The palette's card and its mount: `CommandPalette::new(&s.palette, items, |s| &mut s.palette,
/// run).mount(p, &mut layer)`.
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

    /// The card alone.
    pub fn build(self, p: Paint) -> El {
        let k = p.k;
        let c = &k.c;
        let active_items = self.state.active_items(&self.items);
        let hits = self.state.hits(&self.items);
        let selected = self.state.selected(hits.len());
        let active_row = selected.and_then(|at| hits.get(at)).map(|h| row_key(&active_items[h.item].id));
        let placeholder = self
            .state
            .breadcrumbs()
            .last()
            .map_or_else(|| self.placeholder.clone(), |step| step.placeholder.clone());

        let (access, items, run) = (Rc::clone(&self.access), Rc::clone(&self.items), Rc::clone(&self.run));
        let (edit, change) = (Rc::clone(&self.access), Rc::clone(&self.access));

        let mut search = TextInput::new(self.state.query())
            .plain()
            .autofocus()
            .placeholder(placeholder)
            .leading_icon(k.glyph.search)
            .leading_icon_size(16.0)
            .width(None)
            .on_edit(move |s: &mut S| edit(s).query_mut())
            .on_change(move |s: &mut S, _| change(s).query_changed())
            .on_key(move |s: &mut S, ev, tx| match access(s).key(ev, &items) {
                PaletteKey::Pass => false,
                PaletteKey::Moved { id, .. } => {
                    tx.local_only();
                    tx.scroll_into_view(row_key(&id));
                    true
                }
                PaletteKey::Run(id) => {
                    run(s, &id, tx);
                    true
                }
                PaletteKey::PopStep => {
                    tx.local_only();
                    true
                }
                PaletteKey::Close => true,
            })
            .build(k)
            .key("palette-search")
            .role("combobox")
            .label("Search commands")
            .expanded(true)
            .controls("palette-rows")
            .grow(1.0)
            .min_w(0.0);
        if let Some(active_id) = active_row {
            search = search.active_descendant(active_id);
        }

        let crumbs = self.state.breadcrumbs();
        let mut head = row()
            .key("palette-head")
            .w_full()
            .h(HEAD_H)
            .pl(PAD + if crumbs.is_empty() { 0.0 } else { 6.0 })
            .pr(PAD + 10.0)
            .gap(6.0)
            .center_y();
        for (depth, step) in crumbs.iter().enumerate() {
            let pop = Rc::clone(&self.access);
            head = head.child(
                k.interactive(
                    row()
                        .key(format!("palette-crumb-{depth}"))
                        .role("button")
                        .label(format!("Back from {}", step.title))
                        .h(22.0)
                        .px(8.0)
                        .gap(4.0)
                        .center_y()
                        .radius(p.m.radii.sm)
                        .continuous_corners()
                        .fill(c.layer_02)
                        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                            pop(s).pop_step();
                            tx.local_only();
                        })
                        .child(text(step.title.clone()).font(p.tag()).color(p.text()).a11y_hidden())
                        .child(icon(k.glyph.caret_right, 12.0).color(c.icon_faint).a11y_hidden()),
                ),
            );
        }
        head = head.child(search).child(Keybind::new(&["esc"]).build(k));

        let mut rows = col().key("palette-rows").role("listbox").label("Commands").w_full().padding(PAD).gap(1.0);
        let mut section = None;
        for (at, hit) in hits.iter().enumerate() {
            if !hit.section.is_empty() && section != Some(hit.section.as_str()) {
                section = Some(hit.section.as_str());
                rows = rows.child(heading(p, &hit.section));
            }
            rows = rows.child(self.row(p, active_items, at, hit, selected == Some(at)));
        }
        if hits.is_empty() {
            rows = rows.child(
                row().key("palette-empty").w_full().h(ROW_H * 2.0).center().child(
                    text(format!("No commands match “{}”", self.state.query().text.trim()))
                        .font(p.row_title())
                        .color(p.faint()),
                ),
            );
        }

        let in_step = !crumbs.is_empty();
        let card = col()
            .key("palette")
            .role("dialog")
            .label("Command palette")
            .w_full()
            .max_w(WIDTH)
            .shrink()
            .min_h(0.0)
            .radius(RADIUS)
            .continuous_corners()
            .fill(c.surface_raised)
            .border(p.hair.max(0.5), c.border_weak)
            .preserve_focus_on_press(true)
            .child(head)
            .child(rule(p, "palette-rule-top"))
            .child(
                col()
                    .key("palette-scroll")
                    .w_full()
                    .max_h(ROWS_MAX_H)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(rows),
            )
            .child(rule(p, "palette-rule-foot"))
            .child(footer(p, hits.len(), in_step));
        k.elevate(card, &k.elevation.overlay)
    }

    fn row(&self, p: Paint, active_items: &[PaletteItem], at: usize, hit: &Hit, on: bool) -> El {
        let c = &p.k.c;
        let item = &active_items[hit.item];
        let searching = !self.state.query().text.trim().is_empty();
        let (hover, press) = (Rc::clone(&self.access), Rc::clone(&self.access));
        let run = Rc::clone(&self.run);
        let id = item.id.clone();
        let submenu = item.submenu;

        let title = rich(item.title.clone(), highlight(&item.title, &hit.indices, c.text_base))
            .key("title")
            .font(p.row_title())
            .color(if searching { c.text_muted } else { c.text_base })
            .truncate()
            .a11y_hidden();

        let trailing = if submenu {
            Some(icon(p.k.glyph.caret_right, 14.0).key("submenu").color(c.icon_faint).a11y_hidden())
        } else if !item.keys.is_empty() {
            Some(Keybind::new(&item.keys).build(p.k).key("keys").a11y_hidden())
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
            .px(10.0)
            .gap(10.0)
            .radius(ROW_RADIUS)
            .continuous_corners()
            .center_y()
            .fill(if on { c.layer_03 } else { Color::TRANSPARENT })
            .on_hover_handler(TxHandler::new(move |s: &mut S, tx: &mut Tx| {
                let st = hover(s);
                if st.selected(usize::MAX) == Some(at) {
                    tx.live_only();
                } else {
                    tx.local_only();
                    st.select(at);
                }
            }))
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                if !submenu {
                    press(s).ran(&id);
                }
                run(s, &id, tx);
            })
            .child(match item.icon {
                Some(glyph) => {
                    icon(glyph, 16.0).key("icon").color(if on { c.icon_base } else { c.icon_muted }).a11y_hidden()
                }
                None => el().key("icon").size(16.0, 16.0).a11y_hidden(),
            })
            .child(title.shrink())
            .children(item.subtitle.clone().map(|sub| {
                text(sub).key("subtitle").font(p.description()).color(p.faint()).shrink().truncate().a11y_hidden()
            }))
            .child(el().key("space").grow(1.0))
            .children(trailing);
        if let Some(ref sub) = item.subtitle {
            built = built.description(sub.clone());
        }
        built
    }

    /// Mounts the card on `layer` over a light scrim, near the top of the window. A press
    /// outside or Escape closes it.
    pub fn mount(self, p: Paint, layer: &mut Vec<El>) {
        let dismiss = Rc::clone(&self.access);
        let focus_return = self.focus_return.clone();
        let springs = SpringPair::new(p.k.motion.overlay, p.k.motion.overlay);
        let card = self.build(p);
        let scrim = p.k.c.scrim;
        layer.push(
            el().key("palette-scrim")
                .role("none")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(scrim.alpha(scrim.a * 0.6))
                .transition(Transition::opacity().springs(springs))
                .a11y_hidden(),
        );
        let mut modal_card = card.modal(true, move |s: &mut S| dismiss(s).close());
        if let Some(ret) = focus_return {
            modal_card = modal_card.focus_return(ret);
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
                .transition(Transition::scale(0.98).springs(springs))
                .child(modal_card),
        );
    }
}

fn heading(p: Paint, label: &str) -> El {
    row()
        .key(format!("palette-heading-{label}"))
        .role("heading")
        .level(3)
        .w_full()
        .h(HEADING_H)
        .px(10.0)
        .pb(4.0)
        .items_end()
        .child(text(label.to_owned()).font(p.tag()).color(p.faint()))
}

fn rule(p: Paint, key: &str) -> El {
    el().key(key).w_full().h(p.hair.max(0.5)).fill(p.k.c.border_weak).a11y_hidden()
}

fn footer(p: Paint, count: usize, in_step: bool) -> El {
    let hint = |key: &str, keys: &[&str], label: &str| {
        row()
            .key(key)
            .gap(6.0)
            .center_y()
            .child(Keybind::new(keys).build(p.k))
            .child(text(label.to_owned()).font(p.meta()).color(p.muted()))
    };
    row()
        .key("palette-foot")
        .w_full()
        .h(FOOT_H)
        .px(PAD + 10.0)
        .gap(14.0)
        .center_y()
        .child(hint("hint-move", &["↑", "↓"], "Navigate"))
        .child(hint("hint-run", &["↵"], "Run"))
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
            _ => spans.push(Span { start, end, color: Some(color), weight: Some(620.0), ..Span::default() }),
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
        .child(Keybind::new(keys).build(k).key("keys").a11y_hidden());
    for shadow in k.shadow_layers(&k.elevation.button_neutral) {
        pill = pill.box_shadow(shadow);
    }
    k.interactive(pill)
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
