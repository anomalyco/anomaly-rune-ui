//! Command palette state machine: open/close, query, selection, recents, and optional drill-down
//! step stack.

use rune::{Icon, Key, KeyEvent, TextEdit, Tx};

use super::rank::{fold, rank_with_subtitle};

/// Recent commands kept, newest first.
pub const RECENT_LIMIT: usize = 4;
/// The section recent commands are listed under.
pub const RECENT: &str = "Recent";
/// Rows jumped per `PageUp` / `PageDown`.
const PAGE_STEP: isize = 6;
/// How far a parked pointer must travel, in points, before it takes the highlight again: more
/// than a hand resting on a mouse drifts.
pub const POINTER_SLOP: f32 = 1.5;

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
    /// True when activating this item drills into a nested [`PaletteStep`] instead of closing.
    pub submenu: bool,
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
            submenu: false,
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

    /// Marks this item as a drill-down trigger: displays a trailing chevron and keeps the palette
    /// open on activation so the caller's `run` callback can [`PaletteState::push_step`].
    pub fn submenu(mut self) -> Self {
        self.submenu = true;
        self
    }
}

/// One nested drill-down page inside [`PaletteState`] (for example `"Density"` or `"Theme"`).
#[derive(Clone, Debug)]
pub struct PaletteStep {
    pub id: String,
    pub title: String,
    pub placeholder: String,
    pub items: Vec<PaletteItem>,
}

impl PaletteStep {
    pub fn new(id: impl Into<String>, title: impl Into<String>, items: Vec<PaletteItem>) -> Self {
        let title = title.into();
        let placeholder = format!("Filter {title}…");
        Self { id: id.into(), title, placeholder, items }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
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
            rank_with_subtitle(query, &item.title, item.subtitle.as_deref(), &item.aliases)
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
    /// The highlight moved to this row (carries the item id so callers don't re-rank to scroll).
    Moved { index: usize, id: String },
    /// Run this command; leaf commands have already closed and recorded themselves, while submenu
    /// items keep the palette open for [`PaletteState::push_step`].
    Run(String),
    /// Popped one drill-down step back toward the root list.
    PopStep,
    /// Esc emptied the search and the palette stays open
    /// ([`super::CommandPalette::clear_query_on_escape`]).
    Cleared,
    /// The palette closed.
    Close,
}

/// Whether the pointer over the rows may move the highlight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Pointer {
    /// Not seen over the rows since the palette opened: wherever it first turns up, it rests.
    #[default]
    Unseen,
    /// Resting at this window point since the keyboard, a scroll or a new list last moved the
    /// highlight: rows sliding under it leave the highlight alone until it travels
    /// [`POINTER_SLOP`].
    Parked([f32; 2]),
    /// Moving, last at this window point: the row it moves over takes the highlight.
    Tracking([f32; 2]),
}

/// The palette's state: open or not, the search, the highlighted row, drill-down stack, recent
/// commands, and whether the pointer is steering the highlight.
#[derive(Clone, Debug, Default)]
pub struct PaletteState {
    query: TextEdit,
    selected: usize,
    open: bool,
    recents: Vec<String>,
    steps: Vec<PaletteStep>,
    pointer: Pointer,
}

impl PaletteState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn query(&self) -> &TextEdit {
        &self.query
    }

    pub(crate) fn query_mut(&mut self) -> &mut TextEdit {
        &mut self.query
    }

    /// Replaces the search text and resets the highlight to the top match.
    pub fn set_query(&mut self, text: impl Into<String>) {
        let focused = self.query.focused;
        self.query = TextEdit::new(text.into());
        self.query.focused = focused;
        self.selected = 0;
        self.park_pointer();
    }

    /// Opens on an empty root search with the first row highlighted and the search focused.
    pub fn open(&mut self) {
        self.open = true;
        self.steps.clear();
        self.query = TextEdit::default();
        self.query.focused = true;
        self.selected = 0;
        self.pointer = Pointer::Unseen;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.steps.clear();
        self.query.focused = false;
        self.pointer = Pointer::Unseen;
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open();
        }
    }

    /// Pushes a nested drill-down step, resetting the search query and highlight while keeping
    /// the palette open and focused.
    pub fn push_step(&mut self, step: PaletteStep) {
        self.open = true;
        self.steps.push(step);
        self.query = TextEdit::default();
        self.query.focused = true;
        self.selected = 0;
        self.park_pointer();
    }

    /// Pops the top drill-down step, returning `true` if a step was active.
    pub fn pop_step(&mut self) -> bool {
        if self.steps.pop().is_some() {
            self.query = TextEdit::default();
            self.query.focused = true;
            self.selected = 0;
            self.park_pointer();
            true
        } else {
            false
        }
    }

    /// Active drill-down breadcrumbs, outermost first.
    pub fn breadcrumbs(&self) -> &[PaletteStep] {
        &self.steps
    }

    /// The item slice currently being searched: the top drill-down step's items, or `root`.
    pub fn active_items<'a>(&'a self, root: &'a [PaletteItem]) -> &'a [PaletteItem] {
        self.steps.last().map_or(root, |step| step.items.as_slice())
    }

    /// The highlighted row among `count`.
    pub fn selected(&self, count: usize) -> Option<usize> {
        (count > 0).then(|| self.selected.min(count - 1))
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }

    /// Moves the highlight `by` rows, wrapping at either end. The keyboard now holds it, so a
    /// pointer resting over the rows leaves it alone until it moves.
    pub fn step(&mut self, by: isize, count: usize) -> Option<usize> {
        let at = self.selected(count)?;
        let next = (at as isize + by).rem_euclid(count as isize) as usize;
        self.selected = next;
        self.park_pointer();
        Some(next)
    }

    /// The search changed: the best match leads again.
    pub fn query_changed(&mut self) {
        self.selected = 0;
        self.park_pointer();
    }

    /// The keyboard, a scroll or a new list moved the rows: a pointer resting over them keeps
    /// its hands off the highlight until it really moves.
    pub fn park_pointer(&mut self) {
        if let Pointer::Tracking(at) = self.pointer {
            self.pointer = Pointer::Parked(at);
        }
    }

    /// The pointer is at `at` (window points) over row `index`. It takes the highlight only once
    /// it has really moved: a parked pointer must travel [`POINTER_SLOP`], and a moving one must
    /// not be where it was (rows scrolling under a still pointer report it at the same point).
    /// Returns whether the highlight changed.
    pub fn pointer_over(&mut self, index: usize, at: [f32; 2]) -> bool {
        let moved = match self.pointer {
            Pointer::Unseen => {
                self.pointer = Pointer::Parked(at);
                return false;
            }
            Pointer::Parked(from) => (at[0] - from[0]).hypot(at[1] - from[1]) >= POINTER_SLOP,
            Pointer::Tracking(from) => from != at,
        };
        if !moved {
            return false;
        }
        self.pointer = Pointer::Tracking(at);
        let changed = self.selected != index;
        self.selected = index;
        changed
    }

    /// Whether the pointer, rather than the keyboard, is steering the highlight.
    pub fn pointer_steers(&self) -> bool {
        matches!(self.pointer, Pointer::Tracking(_))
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

    /// Records `id` and closes: what running a leaf command does to the palette.
    pub fn ran(&mut self, id: &str) {
        self.record(id);
        self.close();
    }

    pub fn hits(&self, items: &[PaletteItem]) -> Vec<Hit> {
        let active = self.active_items(items);
        let recents = if self.steps.is_empty() { self.recents.as_slice() } else { &[] };
        search(active, &self.query.text, recents)
    }

    /// Empties a typed search, the highlight back on the top row. Returns whether there was one.
    pub fn clear_query(&mut self) -> bool {
        if self.query.text.is_empty() {
            return false;
        }
        self.set_query("");
        true
    }

    /// [`Self::key`], except that with `clear_on_escape` Esc first empties a typed search
    /// ([`PaletteKey::Cleared`]); on an empty one it pops a step or closes as usual.
    pub fn key_clearing(&mut self, ev: &KeyEvent, items: &[PaletteItem], clear_on_escape: bool) -> PaletteKey {
        if clear_on_escape && ev.key == Key::Escape && self.clear_query() {
            return PaletteKey::Cleared;
        }
        self.key(ev, items)
    }

    /// Handles one key event while the search has focus.
    pub fn key(&mut self, ev: &KeyEvent, items: &[PaletteItem]) -> PaletteKey {
        let plain = !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt;
        let ctrl_nav = ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt;
        if ev.is_command('k') {
            self.close();
            return PaletteKey::Close;
        }
        if ev.key == Key::Escape {
            if self.pop_step() {
                return PaletteKey::PopStep;
            }
            self.close();
            return PaletteKey::Close;
        }
        if ev.key == Key::Backspace && plain && self.query.text.is_empty() && self.pop_step() {
            return PaletteKey::PopStep;
        }

        let hits = self.hits(items);
        let next = match ev.key {
            Key::Up | Key::Down if plain => {
                let by = if ev.key == Key::Down { 1 } else { -1 };
                self.step(by, hits.len())
            }
            Key::Text(ref ch) if ctrl_nav && (ch == "n" || ch == "p") => {
                let by = if ch == "n" { 1 } else { -1 };
                self.step(by, hits.len())
            }
            Key::PageUp | Key::PageDown if plain => {
                let by = if ev.key == Key::PageDown { PAGE_STEP } else { -PAGE_STEP };
                self.step(by, hits.len())
            }
            Key::Home if plain && self.query.text.is_empty() && !hits.is_empty() => {
                self.selected = 0;
                self.park_pointer();
                Some(0)
            }
            Key::End if plain && self.query.text.is_empty() && !hits.is_empty() => {
                let last = hits.len() - 1;
                self.selected = last;
                self.park_pointer();
                Some(last)
            }
            Key::Enter if plain => {
                let active = self.active_items(items);
                let picked = self.selected(hits.len()).and_then(|at| hits.get(at)).map(|hit| {
                    let item = &active[hit.item];
                    (item.id.clone(), item.submenu)
                });
                return match picked {
                    Some((id, submenu)) => {
                        if !submenu {
                            self.ran(&id);
                        }
                        PaletteKey::Run(id)
                    }
                    None => PaletteKey::Pass,
                };
            }
            _ => return PaletteKey::Pass,
        };
        let active = self.active_items(items);
        match next.and_then(|index| hits.get(index).map(|h| (index, active[h.item].id.clone()))) {
            Some((index, id)) => PaletteKey::Moved { index, id },
            None => PaletteKey::Pass,
        }
    }
}

/// Where focus goes as the palette closes. A dismissal (Esc, ⌘K, a press outside) hands it back
/// to the trigger; a command that closed the palette keeps whatever focus it asked for, and
/// hands it back only when [`super::CommandPalette::restore_focus_on_run`] opts in.
#[derive(Clone, Debug, Default)]
pub(super) struct Landing {
    pub(super) trigger: Option<String>,
    pub(super) on_run: bool,
}

impl Landing {
    pub(super) fn dismissed(&self, tx: &mut Tx) {
        if let Some(key) = &self.trigger {
            tx.focus(key.clone(), tx.focus_visible());
        }
    }

    /// After `run`: a step pushed in place swaps the list at once; a command that closed the
    /// palette keeps whatever motion it started (a toast sliding in) and whatever focus it asked
    /// for (`Tx::return_focus` yields to it).
    pub(super) fn ran(&self, open: bool, tx: &mut Tx) {
        if open {
            tx.instant();
        } else if self.on_run
            && let Some(key) = &self.trigger
        {
            tx.return_focus(key.clone(), tx.focus_visible());
        }
    }
}
