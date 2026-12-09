//! Inline Settings search with fuzzy match highlighting and jump-to-row arrival flash.
//!
//! Combines cleanly with a compact `⌘K` Quick Jump trigger on one tidy head row in the sidebar
//! (or compact top bar), reusing [`crate::palette::rank`] and [`crate::palette::highlight`].

use std::rc::Rc;

use rune::{
    Align, Color, El, Key, KeyEvent, Side, SpringPair, TextEdit, Transition, Tx, TxHandler, col, rich, row, text,
};
use rune_kit::{Keybind, TextInput};

use crate::palette::{highlight, rank};
use crate::theme::Paint;

/// How long a jumped-to settings row holds its subtle accent arrival tint (seconds on `Tx::clock`).
pub const FLASH_SECS: f64 = 1.2;
const MAX_HITS: usize = 7;

/// One searchable setting row across any pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingEntry {
    /// Element key of the target [`crate::SettingsRow`] (`tx.scroll_into_view` target).
    pub row_key: String,
    /// Identifier of the pane that owns the row.
    pub pane_key: String,
    /// Human-readable pane label shown beside the match.
    pub pane_title: String,
    pub title: String,
    pub description: String,
    pub keywords: Vec<String>,
}

impl SettingEntry {
    pub fn new(
        pane_key: impl Into<String>,
        pane_title: impl Into<String>,
        row_key: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        Self {
            row_key: row_key.into(),
            pane_key: pane_key.into(),
            pane_title: pane_title.into(),
            title: title.into(),
            description: String::new(),
            keywords: Vec::new(),
        }
    }

    pub fn description(mut self, copy: impl Into<String>) -> Self {
        self.description = copy.into();
        self
    }

    pub fn keywords(mut self, words: &[&str]) -> Self {
        self.keywords = words.iter().map(|w| (*w).to_owned()).collect();
        self
    }
}

/// One ranked settings match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingHit {
    pub index: usize,
    pub indices: Vec<usize>,
}

/// Searches `entries` for `query`, returning up to `MAX_HITS` best matches with title indices.
pub fn filter_settings(entries: &[SettingEntry], query: &str) -> Vec<SettingHit> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(u32, SettingHit)> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let mut aliases = entry.keywords.clone();
            aliases.push(entry.pane_title.clone());
            if !entry.description.is_empty() {
                aliases.push(entry.description.clone());
            }
            rank(trimmed, &entry.title, &aliases)
                .map(|m| (m.score, SettingHit { index, indices: m.indices }))
        })
        .collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    ranked.truncate(MAX_HITS);
    ranked.into_iter().map(|(_, hit)| hit).collect()
}

/// State for inline Settings search: query input, active dropdown selection, and arrival flash.
#[derive(Clone, Debug, Default)]
pub struct SettingsSearchState {
    query: TextEdit,
    selected: usize,
    flash: Option<(String, f64)>,
}

impl SettingsSearchState {
    pub fn query(&self) -> &TextEdit {
        &self.query
    }

    pub fn query_mut(&mut self) -> &mut TextEdit {
        &mut self.query
    }

    pub fn set_query(&mut self, value: impl Into<String>) {
        self.query = TextEdit::new(value.into());
        self.selected = 0;
    }

    pub fn clear(&mut self) {
        self.query.text.clear();
        self.query.focus = 0;
        self.query.anchor = 0;
        self.query.focused = false;
        self.selected = 0;
    }

    pub fn query_changed(&mut self) {
        self.selected = 0;
    }

    pub fn is_active(&self) -> bool {
        !self.query.text.trim().is_empty()
    }

    pub fn selected(&self, count: usize) -> Option<usize> {
        (count > 0).then(|| self.selected.min(count - 1))
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }

    pub fn step(&mut self, by: isize, count: usize) -> Option<usize> {
        let at = self.selected(count)?;
        let next = (at as isize + by).rem_euclid(count as isize) as usize;
        self.selected = next;
        Some(next)
    }

    /// Starts the `1.2s` arrival highlight on `row_key` using `tx.clock()` and schedules a wake.
    pub fn flash_row(&mut self, row_key: impl Into<String>, tx: &mut Tx) {
        let until = tx.clock() + FLASH_SECS;
        self.flash = Some((row_key.into(), until));
        tx.wake_at(until);
    }

    /// Whether `row_key` is currently showing its jump-to-row arrival highlight.
    pub fn is_highlighted(&self, row_key: &str) -> bool {
        self.flash.as_ref().is_some_and(|(key, _)| key == row_key)
    }

    /// Call in `poll(now)`: clears expired arrival flashes and returns `true` when changed.
    pub fn tick(&mut self, now: f64) -> bool {
        if let Some((_, until)) = &self.flash
            && now >= *until
        {
            self.flash = None;
            return true;
        }
        false
    }

    pub fn hits(&self, entries: &[SettingEntry]) -> Vec<SettingHit> {
        filter_settings(entries, &self.query.text)
    }
}

type SearchAccess<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut SettingsSearchState>;
type JumpFn<S> = Rc<dyn Fn(&mut S, &str, &str, &mut Tx)>;

/// Compact inline Settings search field paired with an optional trailing `⌘K` Quick Jump pill
/// on one tidy head row. Matching results open in an anchored dropdown below the field.
pub struct SettingsSearch<S> {
    key: String,
    state: SettingsSearchState,
    entries: Rc<Vec<SettingEntry>>,
    access: SearchAccess<S>,
    on_jump: JumpFn<S>,
    placeholder: String,
    quick_jump: Option<(Vec<String>, TxHandler)>,
    width: Option<f32>,
}

impl<S: 'static> SettingsSearch<S> {
    pub fn new(
        key: impl Into<String>,
        state: &SettingsSearchState,
        entries: Vec<SettingEntry>,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut SettingsSearchState + 'static,
        on_jump: impl Fn(&mut S, &str, &str, &mut Tx) + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            state: state.clone(),
            entries: Rc::new(entries),
            access: Rc::new(access),
            on_jump: Rc::new(on_jump),
            placeholder: "Filter settings…".to_owned(),
            quick_jump: None,
            width: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Fixes the field's width (useful in compact top-bar mode).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Places a compact Quick Jump keybind trigger (`⌘K`) at the field's trailing edge so both
    /// settings filtering and the command palette live on one tidy head row.
    pub fn quick_jump(mut self, keys: &[&str], on_open: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        let keys = keys.iter().map(|k| (*k).to_owned()).collect();
        self.quick_jump = Some((keys, TxHandler::new(on_open)));
        self
    }

    pub fn build(self, p: Paint, layer: &mut Vec<El>) -> El {
        let k = p.k;
        let c = &k.c;
        let hits = self.state.hits(&self.entries);
        let selected = self.state.selected(hits.len());
        let active = self.state.is_active();
        let active_key = selected.and_then(|i| hits.get(i)).map(|h| format!("{}-hit-{}", self.key, h.index));

        let (edit_acc, change_acc, key_acc) =
            (Rc::clone(&self.access), Rc::clone(&self.access), Rc::clone(&self.access));
        let entries_key = Rc::clone(&self.entries);
        let jump_key = Rc::clone(&self.on_jump);

        let mut input = TextInput::new(&self.state.query)
            .plain()
            .placeholder(self.placeholder)
            .leading_icon(k.glyph.search)
            .leading_icon_size(14.0)
            .width(None)
            .on_edit(move |s: &mut S| edit_acc(s).query_mut())
            .on_change(move |s: &mut S, _| change_acc(s).query_changed())
            .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
                let plain = !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt;
                let ctrl_nav = ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt;
                let hits = key_acc(s).hits(&entries_key);
                match ev.key {
                    Key::Escape if key_acc(s).is_active() => {
                        key_acc(s).clear();
                        tx.local_only();
                        true
                    }
                    Key::Down if plain => {
                        if key_acc(s).step(1, hits.len()).is_some() {
                            tx.local_only();
                            true
                        } else {
                            false
                        }
                    }
                    Key::Up if plain => {
                        if key_acc(s).step(-1, hits.len()).is_some() {
                            tx.local_only();
                            true
                        } else {
                            false
                        }
                    }
                    Key::Text(ref ch) if ctrl_nav && (ch == "n" || ch == "p") => {
                        let by = if ch == "n" { 1 } else { -1 };
                        if key_acc(s).step(by, hits.len()).is_some() {
                            tx.local_only();
                            true
                        } else {
                            false
                        }
                    }
                    Key::Enter if plain => {
                        let picked = key_acc(s)
                            .selected(hits.len())
                            .and_then(|at| hits.get(at))
                            .map(|h| entries_key[h.index].clone());
                        if let Some(entry) = picked {
                            key_acc(s).clear();
                            key_acc(s).flash_row(entry.row_key.clone(), tx);
                            jump_key(s, &entry.pane_key, &entry.row_key, tx);
                            tx.scroll_into_view(entry.row_key);
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            })
            .build(k)
            .key(format!("{}-input", self.key))
            .role("combobox")
            .label("Filter settings")
            .expanded(active)
            .grow(1.0)
            .min_w(0.0);
        if active {
            input = input.controls(format!("{}-results", self.key));
            if let Some(desc) = active_key {
                input = input.active_descendant(desc);
            }
        }

        let quick = self.quick_jump.map(|(keys, open)| {
            k.interactive(
                row()
                    .key("quick-jump")
                    .role("button")
                    .label("Quick Jump")
                    .h(p.m.row_h_compact - 6.0)
                    .px(3.0)
                    .center()
                    .radius(p.m.radii.sm)
                    .continuous_corners()
                    .focusable(true)
                    .focus_ring(2.0, 0.0, c.border_focus)
                    .on_press_handler(open)
                    .child(Keybind::new(&keys).build(k).key("keys").a11y_hidden()),
            )
        });

        let mut bar = row()
            .key(self.key.clone())
            .h(p.m.row_h_compact + 2.0)
            .pl(2.0)
            .pr(4.0)
            .gap(4.0)
            .center_y()
            .radius(p.m.radii.md)
            .continuous_corners()
            .fill(c.bg_base)
            .border(p.hair.max(0.5), if active { c.border_focus } else { c.border_weak })
            .child(input)
            .children(quick);
        if let Some(w) = self.width {
            bar = bar.w(w);
        } else {
            bar = bar.w_full();
        }
        for shadow in k.shadow_layers(&k.elevation.button_neutral) {
            bar = bar.box_shadow(shadow);
        }

        if active {
            let mut list = col()
                .key(format!("{}-results", self.key))
                .role("listbox")
                .label("Matching settings")
                .w(280.0)
                .padding(4.0)
                .gap(2.0)
                .radius(p.m.radii.lg)
                .continuous_corners()
                .fill(c.surface_raised)
                .border(p.hair.max(0.5), c.border_weak)
                .preserve_focus_on_press(true);
            if hits.is_empty() {
                list = list.child(
                    row().key("empty").h(32.0).px(10.0).center_y().child(
                        text(format!("No settings match “{}”", self.state.query.text.trim()))
                            .font(p.description())
                            .color(p.faint()),
                    ),
                );
            } else {
                for (at, hit) in hits.iter().enumerate() {
                    let entry = &self.entries[hit.index];
                    let on = selected == Some(at);
                    let (hover_acc, press_acc) = (Rc::clone(&self.access), Rc::clone(&self.access));
                    let jump_press = Rc::clone(&self.on_jump);
                    let pane_key = entry.pane_key.clone();
                    let row_key = entry.row_key.clone();
                    let title = rich(entry.title.clone(), highlight(&entry.title, &hit.indices, c.text_base))
                        .key("title")
                        .font(p.row_title())
                        .color(c.text_muted)
                        .truncate()
                        .a11y_hidden();
                    let item = row()
                        .key(format!("{}-hit-{}", self.key, hit.index))
                        .role("option")
                        .label(entry.title.clone())
                        .description(entry.pane_title.clone())
                        .focus_selected(on)
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(p.m.radii.sm)
                        .continuous_corners()
                        .fill(if on { c.layer_03 } else { Color::TRANSPARENT })
                        .on_hover_handler(TxHandler::new(move |s: &mut S, tx: &mut Tx| {
                            let st = hover_acc(s);
                            if st.selected == at {
                                tx.live_only();
                            } else {
                                tx.local_only();
                                st.select(at);
                            }
                        }))
                        .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                            press_acc(s).clear();
                            press_acc(s).flash_row(row_key.clone(), tx);
                            jump_press(s, &pane_key, &row_key, tx);
                            tx.scroll_into_view(row_key.clone());
                        })
                        .child(title.grow(1.0).shrink())
                        .child(text(entry.pane_title.clone()).key("pane").font(p.meta()).color(p.faint()).a11y_hidden());
                    list = list.child(item);
                }
            }
            let esc_acc = Rc::clone(&self.access);
            let springs = SpringPair::new(k.motion.overlay, k.motion.overlay);
            let popup = k
                .elevate(list, &k.elevation.overlay)
                .anchored(self.key.clone(), Side::Bottom, Align::Start, 4.0)
                .on_escape(move |s: &mut S, tx: &mut Tx| {
                    esc_acc(s).clear();
                    tx.local_only();
                })
                .transition(Transition::opacity().springs(springs));
            layer.push(popup);
        }

        bar
    }
}

#[cfg(test)]
#[path = "settings_search_tests.rs"]
mod tests;
