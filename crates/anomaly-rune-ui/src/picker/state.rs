//! A picker's options and the state the app keeps for it: open or not, the highlight, and the
//! type-ahead query.

use rune::Icon;

/// Typed characters within this many seconds of each other build one type-ahead query.
pub const TYPEAHEAD_RESET: f64 = 0.8;
/// How far a resting pointer must travel, in window points, before it takes the highlight back
/// from the keyboard: more than a hand's tremor, less than any deliberate move.
pub(crate) const POINTER_SLOP: f32 = 1.5;

/// Whether the pointer over a list's rows may move its highlight. Rows the keyboard or a scroll
/// slides under a resting pointer report it at the same window point, so only a pointer that
/// really travels takes the highlight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum PointerGate {
    /// Not seen over the rows since the list opened.
    #[default]
    Unseen,
    /// Resting at this window point since the keyboard or a scroll last moved the rows: it must
    /// travel [`POINTER_SLOP`] to steer again.
    Parked([f32; 2]),
    /// Steering the highlight; last seen at this window point.
    Tracking([f32; 2]),
}

// Points are kept only when finite, so equality is total.
impl Eq for PointerGate {}

impl PointerGate {
    /// The keyboard or a scroll moved the rows: a pointer resting over them keeps still.
    pub(crate) fn park(&mut self) {
        if let Self::Tracking(at) = *self {
            *self = Self::Parked(at);
        }
    }

    /// The pointer is over the rows at window point `at`. Returns whether it really moved: a
    /// parked pointer must travel [`POINTER_SLOP`], a tracking one must not be where it was.
    pub(crate) fn moved(&mut self, at: [f32; 2]) -> bool {
        if !(at[0].is_finite() && at[1].is_finite()) {
            return false;
        }
        let moved = match *self {
            Self::Unseen => false,
            Self::Parked(from) => (at[0] - from[0]).hypot(at[1] - from[1]) >= POINTER_SLOP,
            Self::Tracking(from) => from != at,
        };
        *self = match (*self, moved) {
            (Self::Unseen, _) => Self::Parked(at),
            (_, true) => Self::Tracking(at),
            (unchanged, false) => unchanged,
        };
        moved
    }
}

/// One choice in a [`Picker`].
#[derive(Clone)]
pub struct PickerOption {
    pub id: String,
    pub label: String,
    /// Quiet secondary copy at the row's end ("Default", a shortcut, a size).
    pub detail: Option<String>,
    pub icon: Option<&'static Icon>,
    pub disabled: bool,
}

impl PickerOption {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self { id: id.into(), label: label.into(), detail: None, icon: None, disabled: false }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Whether a picker's listbox is open, which option it highlights, and its type-ahead query.
///
/// The highlight only paints once the keyboard moves it: a list opened by the pointer shows the
/// pointer's hover and the current option's check, never a second, stale highlight. Once the
/// keyboard steers, a pointer resting over the rows (or rows scrolled under it) leaves the
/// highlight alone until it really moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickerState {
    open: bool,
    highlighted: usize,
    typeahead: String,
    last_key_at: f64,
    keyboard: bool,
    pointer: PointerGate,
}

impl PickerState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The highlighted option's index.
    pub fn highlighted(&self) -> usize {
        self.highlighted
    }

    /// Whether the highlight is the keyboard's, and so painted.
    pub fn shows_highlight(&self) -> bool {
        self.open && self.keyboard
    }

    /// Opens on the `current` option, else the first enabled one.
    pub fn open(&mut self, options: &[PickerOption], current: Option<&str>) {
        let chosen = current.and_then(|id| options.iter().position(|o| o.id == id && !o.disabled));
        self.highlighted = chosen.or_else(|| first_enabled(options)).unwrap_or(0);
        self.open = true;
        self.keyboard = false;
        self.pointer = PointerGate::Unseen;
        self.typeahead.clear();
    }

    /// [`Self::open`] from a key, so the highlight paints at once.
    pub fn open_from_keyboard(&mut self, options: &[PickerOption], current: Option<&str>) {
        self.open(options, current);
        self.keyboard = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.keyboard = false;
        self.pointer = PointerGate::Unseen;
        self.typeahead.clear();
    }

    /// The pointer is over option `index` at window point `at`. While the pointer steers, the
    /// highlight follows it quietly, so the next ↓ or Enter continues from the row under it.
    /// While the keyboard steers, it takes the highlight back only once it has really moved
    /// ([`POINTER_SLOP`]). Returns whether what paints changed (the keyboard's highlight gave way
    /// to the pointer's hover).
    pub fn pointer_over(&mut self, options: &[PickerOption], index: usize, at: [f32; 2]) -> bool {
        let moved = self.pointer.moved(at);
        if !self.open || (self.keyboard && !moved) {
            return false;
        }
        if enabled(options, index) {
            self.highlighted = index;
        }
        std::mem::replace(&mut self.keyboard, false)
    }

    /// A wheel or trackpad scroll is sliding the rows under the pointer: they mustn't take the
    /// keyboard's highlight from it.
    pub fn park_pointer(&mut self) {
        self.pointer.park();
    }

    pub fn toggle(&mut self, options: &[PickerOption], current: Option<&str>) {
        if self.open { self.close() } else { self.open(options, current) }
    }

    /// Moves to the next enabled option; stays on the last. Returns whether it moved.
    pub fn select_next(&mut self, options: &[PickerOption]) -> bool {
        let from = self.highlighted.saturating_add(1);
        self.highlight((from..options.len()).find(|&i| enabled(options, i)))
    }

    /// Moves to the previous enabled option; stays on the first. Returns whether it moved.
    pub fn select_prev(&mut self, options: &[PickerOption]) -> bool {
        let to = self.highlighted.min(options.len());
        self.highlight((0..to).rev().find(|&i| enabled(options, i)))
    }

    pub fn select_first(&mut self, options: &[PickerOption]) -> bool {
        self.highlight(first_enabled(options))
    }

    pub fn select_last(&mut self, options: &[PickerOption]) -> bool {
        self.highlight((0..options.len()).rev().find(|&i| enabled(options, i)))
    }

    /// Type-ahead: adds `ch` (typed at `now`, in seconds) to the query and highlights the next
    /// enabled option whose label starts with it. Repeating one letter cycles through the
    /// options that start with it. Returns whether the highlight moved.
    pub fn type_char(&mut self, ch: char, now: f64, options: &[PickerOption]) -> bool {
        if ch.is_control() || options.is_empty() {
            return false;
        }
        if !(0.0..=TYPEAHEAD_RESET).contains(&(now - self.last_key_at)) {
            self.typeahead.clear();
        }
        self.last_key_at = now;
        self.typeahead.extend(ch.to_lowercase());
        self.keyboard = true;
        let mut letters = self.typeahead.chars();
        let first = letters.next();
        let (needle, start) = match first {
            Some(f) if letters.all(|c| c == f) => (f.to_string(), self.highlighted + 1),
            _ => (self.typeahead.clone(), self.highlighted),
        };
        let n = options.len();
        let hit = (0..n)
            .map(|step| (start + step) % n)
            .find(|&i| enabled(options, i) && options[i].label.to_lowercase().starts_with(&needle));
        self.highlight(hit)
    }

    /// Whether a type-ahead query is in progress at `now` (a Space then extends it).
    pub fn typing(&self, now: f64) -> bool {
        !self.typeahead.is_empty() && (0.0..=TYPEAHEAD_RESET).contains(&(now - self.last_key_at))
    }

    /// The highlighted option, if it is enabled.
    pub fn highlighted_option<'o>(&self, options: &'o [PickerOption]) -> Option<&'o PickerOption> {
        options.get(self.highlighted).filter(|o| !o.disabled)
    }

    fn highlight(&mut self, index: Option<usize>) -> bool {
        self.keyboard = true;
        self.pointer.park();
        match index {
            Some(i) if i != self.highlighted => {
                self.highlighted = i;
                true
            }
            _ => false,
        }
    }
}

fn enabled(options: &[PickerOption], index: usize) -> bool {
    options.get(index).is_some_and(|o| !o.disabled)
}

fn first_enabled(options: &[PickerOption]) -> Option<usize> {
    options.iter().position(|o| !o.disabled)
}
