//! ⌘K: a command palette over the window. Type to search every command by its title or an
//! alias, ↑↓ move, ↵ runs, Esc (or ⌘K again) closes. With nothing typed, recent commands come
//! first and the rest are grouped; once something is typed the best match leads, its matching
//! letters bright.

use std::rc::Rc;

use rune::{Color, El, Icon, Key, KeyEvent, ScrollSpec, Span, SpringPair, TextEdit, Transition, Tx, col, el, icon, rich, row, text};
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
/// Recent commands kept, newest first.
pub const RECENT_LIMIT: usize = 4;
/// The section recent commands are listed under.
pub const RECENT: &str = "Recent";

const _: () = assert!(ROW_RADIUS == 8.0);
const _: () = assert!(ROW_H + 2.0 * PAD < HEAD_H);

mod rank;

pub use rank::Match;
pub use rank::rank;
use rank::fold;

/// One command.
#[derive(Clone, Debug)]
pub struct PaletteItem {
    /// Stable, unique: what [`PaletteKey::Run`] and the recents keep.
    pub id: String,
    pub title: String,
    /// The group it's listed under while nothing is typed.
    pub group: String,
    pub subtitle: Option<String>,
    pub icon: Option<&'static Icon>,
    pub keys: Vec<String>,
    /// Other words for it ("prefs" for Settings), matched but never shown.
    pub aliases: Vec<String>,
}

impl PaletteItem {
    pub fn new(id: impl Into<String>, title: impl Into<String>, group: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            group: group.into(),
            subtitle: None,
            icon: None,
            keys: Vec::new(),
            aliases: Vec::new(),
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    pub fn keys(mut self, keys: &[&str]) -> Self {
        self.keys = keys.iter().map(|k| (*k).to_owned()).collect();
        self
    }

    pub fn aliases(mut self, aliases: &[&str]) -> Self {
        self.aliases = aliases.iter().map(|a| (*a).to_owned()).collect();
        self
    }
}

/// One listed command: which item, the section it's under (empty while ranked) and the
/// characters of its title the query matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub item: usize,
    pub section: String,
    pub indices: Vec<usize>,
}

/// What the palette lists for `query`: with nothing typed, `recents` (newest first) then the
/// rest by group in the order groups first appear; otherwise every match, best first.
pub fn search(items: &[PaletteItem], query: &str, recents: &[String]) -> Vec<Hit> {
    if fold(query).is_empty() {
        let recent: Vec<usize> =
            recents.iter().filter_map(|id| items.iter().position(|item| item.id == *id)).collect();
        let mut groups: Vec<&str> = Vec::new();
        for item in items {
            if !groups.contains(&item.group.as_str()) {
                groups.push(&item.group);
            }
        }
        let hit = |item: usize, section: &str| Hit { item, section: section.to_owned(), indices: Vec::new() };
        let mut hits: Vec<Hit> = recent.iter().map(|&i| hit(i, RECENT)).collect();
        for group in groups {
            hits.extend(
                (0..items.len()).filter(|i| items[*i].group == group && !recent.contains(i)).map(|i| hit(i, group)),
            );
        }
        return hits;
    }
    let mut ranked: Vec<(u32, Hit)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| {
            rank(query, &item.title, &item.aliases)
                .map(|m| (m.score, Hit { item: i, section: String::new(), indices: m.indices }))
        })
        .collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    ranked.into_iter().map(|(_, hit)| hit).collect()
}

/// What a key did in the palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteKey {
    /// Not the palette's: let it edit the search.
    Pass,
    /// The highlight moved to this row.
    Moved(usize),
    /// Run this command; the palette has already closed and recorded it.
    Run(String),
    /// The palette closed.
    Close,
}

/// The palette's state: open or not, the search, the highlighted row and recent commands.
#[derive(Clone, Debug, Default)]
pub struct PaletteState {
    pub query: TextEdit,
    selected: usize,
    open: bool,
    recents: Vec<String>,
}

impl PaletteState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens on an empty search with the first row highlighted and the search focused.
    pub fn open(&mut self) {
        self.open = true;
        self.query = TextEdit::default();
        self.query.focused = true;
        self.selected = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.focused = false;
    }

    pub fn toggle(&mut self) {
        if self.open { self.close() } else { self.open() }
    }

    /// The highlighted row among `count`.
    pub fn selected(&self, count: usize) -> Option<usize> {
        (count > 0).then(|| self.selected.min(count - 1))
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }

    /// Moves the highlight `by` rows, wrapping at either end.
    pub fn step(&mut self, by: isize, count: usize) -> Option<usize> {
        let at = self.selected(count)?;
        let next = (at as isize + by).rem_euclid(count as isize) as usize;
        self.selected = next;
        Some(next)
    }

    /// The search changed: the best match leads again.
    pub fn query_changed(&mut self) {
        self.selected = 0;
    }

    pub fn recents(&self) -> &[String] {
        &self.recents
    }

    /// Keeps `id` as the newest recent command.
    pub fn record(&mut self, id: &str) {
        self.recents.retain(|r| r != id);
        self.recents.insert(0, id.to_owned());
        self.recents.truncate(RECENT_LIMIT);
    }

    /// Records `id` and closes: what running a command does to the palette.
    pub fn ran(&mut self, id: &str) {
        self.record(id);
        self.close();
    }

    pub fn hits(&self, items: &[PaletteItem]) -> Vec<Hit> {
        search(items, &self.query.text, &self.recents)
    }

    /// A key while the search has focus.
    pub fn key(&mut self, ev: &KeyEvent, items: &[PaletteItem]) -> PaletteKey {
        let plain = !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt;
        if ev.key == Key::Escape || ev.is_command('k') {
            self.close();
            return PaletteKey::Close;
        }
        let hits = self.hits(items);
        match ev.key {
            Key::Up | Key::Down if plain => {
                let by = if ev.key == Key::Down { 1 } else { -1 };
                self.step(by, hits.len()).map_or(PaletteKey::Pass, PaletteKey::Moved)
            }
            Key::Enter if plain => match self.selected(hits.len()).and_then(|at| hits.get(at)) {
                Some(hit) => {
                    let id = items[hit.item].id.clone();
                    self.ran(&id);
                    PaletteKey::Run(id)
                }
                None => PaletteKey::Pass,
            },
            _ => PaletteKey::Pass,
        }
    }
}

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
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The card alone.
    pub fn build(self, p: Paint) -> El {
        let k = p.k;
        let c = &k.c;
        let hits = self.state.hits(&self.items);
        let selected = self.state.selected(hits.len());
        let (access, items, run) = (Rc::clone(&self.access), Rc::clone(&self.items), Rc::clone(&self.run));
        let (edit, change) = (Rc::clone(&self.access), Rc::clone(&self.access));
        let search = TextInput::new(&self.state.query)
            .plain()
            .placeholder(self.placeholder.clone())
            .leading_icon(k.glyph.search)
            .leading_icon_size(16.0)
            .width(None)
            .on_edit(move |s: &mut S| edit(s).query_mut())
            .on_change(move |s: &mut S, _| change(s).query_changed())
            .on_key(move |s: &mut S, ev, tx| match access(s).key(ev, &items) {
                PaletteKey::Pass => false,
                PaletteKey::Moved(at) => {
                    let hits = access(s).hits(&items);
                    if let Some(hit) = hits.get(at) {
                        tx.scroll_into_view(row_key(&items[hit.item].id));
                    }
                    true
                }
                PaletteKey::Run(id) => {
                    run(s, &id, tx);
                    true
                }
                PaletteKey::Close => true,
            })
            .build(k)
            .key("palette-search")
            .label("Search commands")
            .grow(1.0);
        let head = row()
            .key("palette-head")
            .w_full()
            .h(HEAD_H)
            .pl(PAD)
            .pr(PAD + 10.0)
            .gap(8.0)
            .center_y()
            .child(search)
            .child(Keybind::new(&["esc"]).build(k));
        let mut rows = col().key("palette-rows").role("listbox").label("Commands").w_full().padding(PAD).gap(1.0);
        let mut section = None;
        for (at, hit) in hits.iter().enumerate() {
            if !hit.section.is_empty() && section != Some(hit.section.as_str()) {
                section = Some(hit.section.as_str());
                rows = rows.child(heading(p, &hit.section));
            }
            rows = rows.child(self.row(p, at, hit, selected == Some(at)));
        }
        if hits.is_empty() {
            rows = rows.child(
                row().key("palette-empty").w_full().h(ROW_H * 2.0).center().child(
                    text(format!("No commands match “{}”", self.state.query.text.trim()))
                        .font(p.row_title())
                        .color(p.faint()),
                ),
            );
        }
        let card = col()
            .key("palette")
            .role("dialog")
            .label("Command palette")
            .w(WIDTH)
            .shrink()
            .min_h(0.0)
            .radius(RADIUS)
            .continuous_corners()
            .fill(c.surface_raised)
            .border(p.hair.max(0.5), c.border_weak)
            .preserve_focus_on_press(true)
            .child(head)
            .child(rule(p, "palette-rule-top"))
            .child(col().key("palette-scroll").w_full().max_h(ROWS_MAX_H).scroll(ScrollSpec { stick_bottom: false }).child(rows))
            .child(rule(p, "palette-rule-foot"))
            .child(footer(p, hits.len()));
        k.elevate(card, &k.elevation.overlay)
    }

    fn row(&self, p: Paint, at: usize, hit: &Hit, on: bool) -> El {
        let c = &p.k.c;
        let item = &self.items[hit.item];
        let searching = !self.state.query.text.trim().is_empty();
        let (hover, press) = (Rc::clone(&self.access), Rc::clone(&self.access));
        let run = Rc::clone(&self.run);
        let id = item.id.clone();
        let title = rich(item.title.clone(), highlight(&item.title, &hit.indices, c.text_base))
            .key("title")
            .font(p.row_title())
            .color(if searching { c.text_muted } else { c.text_base })
            .truncate()
            .a11y_hidden();
        row()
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
            .on_hover(move |s: &mut S| hover(s).select(at))
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                press(s).ran(&id);
                run(s, &id, tx);
            })
            .child(match item.icon {
                Some(glyph) => icon(glyph, 16.0).key("icon").color(if on { c.icon_base } else { c.icon_muted }),
                None => el().key("icon").size(16.0, 16.0),
            })
            .child(title.shrink())
            .children(item.subtitle.clone().map(|sub| {
                text(sub).key("subtitle").font(p.description()).color(p.faint()).shrink().truncate().a11y_hidden()
            }))
            .child(el().key("space").grow(1.0))
            .children((!item.keys.is_empty()).then(|| Keybind::new(&item.keys).build(p.k).key("keys")))
    }

    /// Mounts the card on `layer` over a light scrim, near the top of the window. A press
    /// outside or Escape closes it.
    pub fn mount(self, p: Paint, layer: &mut Vec<El>) {
        let close = Rc::clone(&self.access);
        let dismiss = Rc::clone(&self.access);
        let springs = SpringPair::new(p.k.motion.overlay, p.k.motion.overlay);
        let card = self.build(p);
        let scrim = p.k.c.scrim;
        layer.push(
            el().key("palette-scrim")
                .role("none")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(scrim.alpha(scrim.a * 0.6))
                .on_press(move |s: &mut S| close(s).close())
                .transition(Transition::opacity().springs(springs))
                .a11y_hidden(),
        );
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
                .child(card.modal(true, move |s: &mut S| dismiss(s).close())),
        );
    }
}

impl PaletteState {
    fn query_mut(&mut self) -> &mut TextEdit {
        &mut self.query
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

fn footer(p: Paint, count: usize) -> El {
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
        .child(icon(k.glyph.search, 14.0).key("icon").color(c.icon_muted))
        .child(text(label.to_owned()).key("label").font(p.row_title()).color(p.muted()).grow(1.0).truncate().a11y_hidden())
        .child(Keybind::new(keys).build(k).key("keys"));
    for shadow in k.shadow_layers(&k.elevation.button_neutral) {
        pill = pill.box_shadow(shadow);
    }
    k.interactive(pill)
}

#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
