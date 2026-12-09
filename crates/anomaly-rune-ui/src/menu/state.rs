//! A menu's entries and the state the app keeps for it: open or not, and the highlight.

use rune::{Icon, Key};

use crate::picker::PointerGate;

/// One command in a menu.
#[derive(Clone, Debug)]
pub struct MenuItem {
    pub id: String,
    pub label: String,
    pub icon: Option<&'static Icon>,
    /// The keys that run it from anywhere, shown as miniature caps (`["⌘", "D"]`).
    pub shortcut: Vec<&'static str>,
    /// A destructive command (Delete, Remove): set in the danger ink.
    pub danger: bool,
    pub disabled: bool,
    /// A toggle that is on: a check at the row's end, announced as a checked menu item.
    pub checked: bool,
}

impl MenuItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: Vec::new(),
            danger: false,
            disabled: false,
            checked: false,
        }
    }

    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    pub fn shortcut(mut self, keys: &[&'static str]) -> Self {
        self.shortcut = keys.to_vec();
        self
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
}

/// A row of a menu: a command, or a hairline between groups of them.
#[derive(Clone, Debug)]
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
}

impl MenuEntry {
    /// The command, if this entry is one that can be chosen.
    pub fn enabled_item(&self) -> Option<&MenuItem> {
        match self {
            Self::Item(item) if !item.disabled => Some(item),
            _ => None,
        }
    }
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
    }
}

pub(super) fn enabled(entries: &[MenuEntry], at: usize) -> bool {
    entries.get(at).and_then(MenuEntry::enabled_item).is_some()
}

/// What a key did to an open menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuKey {
    /// Not the menu's key: let it through.
    Pass,
    /// Taken, nothing changed (↓ on the last item, Enter with nothing highlighted).
    Stay,
    /// The highlight moved to this entry.
    Moved(usize),
    /// Choose this item's id; the menu has closed.
    Choose(String),
    /// The menu has closed without a choice.
    Close,
}

/// Whether a menu is open and which entry it highlights.
///
/// The highlight only paints once the keyboard moves it: a menu opened by the pointer shows the
/// pointer's hover, never a second, stale highlight. Once the keyboard steers, a pointer resting
/// over the menu leaves the highlight alone until it really moves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    open: bool,
    highlighted: usize,
    keyboard: bool,
    pointer: PointerGate,
}

impl MenuState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The highlighted entry's index.
    pub fn highlighted(&self) -> usize {
        self.highlighted
    }

    /// Whether the highlight is the keyboard's, and so painted.
    pub fn shows_highlight(&self) -> bool {
        self.open && self.keyboard
    }

    /// The highlighted command, when it can be chosen.
    pub fn highlighted_item<'e>(&self, entries: &'e [MenuEntry]) -> Option<&'e MenuItem> {
        entries.get(self.highlighted).and_then(MenuEntry::enabled_item)
    }

    /// Opens from the pointer, on the first enabled item, with no highlight painted.
    pub fn open(&mut self, entries: &[MenuEntry]) {
        self.highlighted = (0..entries.len()).find(|&i| enabled(entries, i)).unwrap_or(0);
        self.open = true;
        self.keyboard = false;
        self.pointer = PointerGate::Unseen;
    }

    /// [`Self::open`] from a key, so the highlight paints at once.
    pub fn open_from_keyboard(&mut self, entries: &[MenuEntry]) {
        self.open(entries);
        self.keyboard = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.keyboard = false;
        self.pointer = PointerGate::Unseen;
    }

    pub fn toggle(&mut self, entries: &[MenuEntry]) {
        if self.open { self.close() } else { self.open(entries) }
    }

    /// The pointer rests on `at`: the highlight follows it quietly, so the next ↓ continues
    /// from there. Separators and disabled items are passed over. Returns whether it changed.
    pub fn hover(&mut self, entries: &[MenuEntry], at: usize) -> bool {
        if !enabled(entries, at) || (self.highlighted == at && !self.keyboard) {
            return false;
        }
        self.highlighted = at;
        self.keyboard = false;
        true
    }

    /// The pointer is over entry `at` at window point `point`. While the pointer steers, the
    /// highlight follows it ([`Self::hover`]); while the keyboard steers, the pointer takes it back
    /// only once it has really moved, so arrowing past a resting pointer never loses the
    /// keyboard's place. Returns whether anything changed.
    pub fn pointer_over(&mut self, entries: &[MenuEntry], at: usize, point: [f32; 2]) -> bool {
        let moved = self.pointer.moved(point);
        if !self.open || (self.keyboard && !moved) {
            return false;
        }
        let took = std::mem::replace(&mut self.keyboard, false);
        self.hover(entries, at) || took
    }

    /// Moves to the next enabled item; stays on the last. Returns whether it moved.
    pub fn select_next(&mut self, entries: &[MenuEntry]) -> bool {
        let from = self.highlighted.saturating_add(1);
        self.highlight((from..entries.len()).find(|&i| enabled(entries, i)))
    }

    /// Moves to the previous enabled item; stays on the first. Returns whether it moved.
    pub fn select_prev(&mut self, entries: &[MenuEntry]) -> bool {
        let to = self.highlighted.min(entries.len());
        self.highlight((0..to).rev().find(|&i| enabled(entries, i)))
    }

    pub fn select_first(&mut self, entries: &[MenuEntry]) -> bool {
        self.highlight((0..entries.len()).find(|&i| enabled(entries, i)))
    }

    pub fn select_last(&mut self, entries: &[MenuEntry]) -> bool {
        self.highlight((0..entries.len()).rev().find(|&i| enabled(entries, i)))
    }

    fn highlight(&mut self, to: Option<usize>) -> bool {
        let Some(to) = to else { return false };
        let moved = to != self.highlighted || !self.keyboard;
        self.highlighted = to;
        self.keyboard = true;
        self.pointer.park();
        moved
    }

    /// One key on the open menu. The first arrow after a pointer open lights the first (or,
    /// going up, the last) item rather than skipping past it.
    pub fn key(&mut self, key: &Key, entries: &[MenuEntry]) -> MenuKey {
        let fresh = !self.keyboard;
        let moved = match key {
            Key::Down if fresh => self.select_first(entries),
            Key::Up if fresh => self.select_last(entries),
            Key::Down => self.select_next(entries),
            Key::Up => self.select_prev(entries),
            Key::Home | Key::PageUp => self.select_first(entries),
            Key::End | Key::PageDown => self.select_last(entries),
            Key::Escape | Key::Tab => {
                self.close();
                return MenuKey::Close;
            }
            Key::Enter => return self.choose(entries),
            Key::Text(t) if t == " " => return self.choose(entries),
            _ => return MenuKey::Pass,
        };
        if moved { MenuKey::Moved(self.highlighted) } else { MenuKey::Stay }
    }

    /// Chooses the highlighted item, closing first. Nothing is chosen until the keyboard has lit
    /// one, so an Enter meant for the trigger never runs a command no one saw.
    fn choose(&mut self, entries: &[MenuEntry]) -> MenuKey {
        if !self.keyboard {
            return MenuKey::Stay;
        }
        match self.highlighted_item(entries).map(|item| item.id.clone()) {
            Some(id) => {
                self.close();
                MenuKey::Choose(id)
            }
            None => MenuKey::Stay,
        }
    }
}
