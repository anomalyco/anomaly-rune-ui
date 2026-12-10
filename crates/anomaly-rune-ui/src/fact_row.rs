//! Detail rows: a quiet label over a crisp value, on the settings rows' text rail.
//!
//! - [`FactRow`]: a plain fact (an account, a path, a date), optionally monospaced, toned or
//!   copyable.
//! - [`SecretRow`]: a secret shown as a fixed mask until revealed, with an eye toggle and a copy
//!   button that copies the real value without revealing it (kept out of clipboard histories
//!   and cleared after [`SECRET_CLEAR_AFTER`]).
//! - [`OtpRow`]: a rotating one-time code, grouped for reading, with a calm countdown that takes
//!   the warning tone in its last [`OTP_WARNING_SECS`].
//!
//! They drop into a [`crate::SettingsCard`] like any row, or stack alone in a detail pane. A row
//! is static: no hover wash, and only its buttons take the pointer and focus.
//!
//! ```ignore
//! SettingsCard::new("login")
//!     .row(FactRow::new("user", "Username", &s.user).copy(&s.copy_user, |s: &mut App| &mut s.copy_user, &s.user).build(p))
//!     .row(SecretRow::new("password", "Password", &s.password, s.revealed)
//!         .on_toggle(|s: &mut App, revealed| s.revealed = revealed)
//!         .copy(&s.copy_password, |s: &mut App| &mut s.copy_password)
//!         .build(p))
//!     .build(p)
//! ```

use std::rc::Rc;
use std::time::Duration;

use rune::{El, TextEdit, TextStyle, Tx, TxHandler, col, el, icon, row, text};
use rune_kit::TextInput;

use crate::copy::{self, CopyButton, CopyButtonState};
use crate::motion;
use crate::surface;
use crate::theme::{Paint, Tone};

/// What a masked secret shows: twelve dots whatever its length, so the mask never leaks it.
pub const MASK: &str = "••••••••••••";
/// How long a copied secret stays on the clipboard before Rune clears it (if still there).
pub const SECRET_CLEAR_AFTER: Duration = Duration::from_secs(90);
/// From here down, in seconds, a one-time code's countdown takes the warning tone.
pub const OTP_WARNING_SECS: f32 = 5.0;

/// A row button's glyph and the square it centres in, as the copy button's.
const GLYPH: f32 = 14.0;
const GLYPH_SLOT: f32 = 16.0;
/// Between the label and the value.
const STACK_GAP: f32 = 2.0;
/// Between a row's trailing buttons.
const ACTION_GAP: f32 = 2.0;
/// The countdown's capsule, its track, and room for "30s" in tabular figures, so the capsule
/// holds still as the seconds tick from two digits to one.
const CAPSULE_H: f32 = 22.0;
const TRACK_W: f32 = 28.0;
const TRACK_H: f32 = 4.0;
const SECS_W: f32 = 20.0;
/// A one-time code's type: a step above a row title, so the digits are the row's subject.
const CODE_SIZE: f32 = 15.0;
const CODE_LINE: f32 = 20.0;

/// What a row's copy button does once it has copied: `Plain` leaves the button's write,
/// `Secret` makes it a [`Tx::copy_secret`], and `Custom` does that and then hands over.
enum CopyKind<S> {
    Plain,
    Secret,
    Custom(OnCopy<S>),
}

/// A caller's copy step: `f(state, secret, tx)`.
type OnCopy<S> = Rc<dyn Fn(&mut S, &str, &mut Tx)>;

/// A row's copy button: what it copies, and the button once the row knows its paint.
struct CopyAction {
    value: String,
    build: Box<dyn FnOnce(Paint) -> El>,
}

impl CopyAction {
    fn new<S: 'static>(
        label: &str,
        value: String,
        kind: CopyKind<S>,
        state: &CopyButtonState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState + 'static,
    ) -> Self {
        let mut button = CopyButton::new("copy", value.clone(), state, access).label(format!("Copy {label}"));
        if !matches!(kind, CopyKind::Plain) {
            // Replaces the button's plain write in the same change: kept out of clipboard
            // histories and cleared once it has sat there a while. A custom handler runs after,
            // so its own write (last in the change) wins, and one that writes nothing still
            // leaves a concealed copy, never a plain one.
            let secret = value.clone();
            button = button.on_copy(move |s: &mut S, tx: &mut Tx| {
                let _held = tx.copy_secret(secret.clone(), SECRET_CLEAR_AFTER);
                if let CopyKind::Custom(f) = &kind {
                    f(s, &secret, tx);
                }
            });
        }
        Self { value, build: Box::new(move |p| button.build(p)) }
    }
}

/// The row every detail row is: label over value on the settings rail, buttons at the end.
fn shell(p: Paint, key: String, label: String, value: El, actions: Vec<El>) -> El {
    let m = p.m;
    let label_key = format!("{key}-label");
    let words = col()
        .key("words")
        .gap(STACK_GAP)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .child(text(label).key(label_key.clone()).font(p.meta()).color(p.muted()))
        .child(value);
    let actions = (!actions.is_empty()).then(|| row().key("actions").gap(ACTION_GAP).center_y().children(actions));
    row()
        .key(key)
        .role("group")
        .labelled_by(label_key)
        .w_full()
        .min_h(m.row_h_described)
        .px(m.row_px)
        .py(m.row_py + 2.0)
        .gap(m.row_gap)
        .center_y()
        .child(words)
        .children(actions)
}

fn value_text(value: String, style: TextStyle, ink: rune::Color, wrap: bool) -> El {
    let value = text(value).key("value").font(style).color(ink);
    if wrap { value.wrap() } else { value.truncate() }
}

fn finish(p: Paint, mut actions: Vec<El>, copy: Option<CopyAction>) -> Vec<El> {
    actions.extend(copy.map(|c| (c.build)(p)));
    actions
}

/// A stacked label-over-value detail row.
pub struct FactRow {
    key: String,
    label: String,
    value: String,
    tone: Tone,
    monospace: bool,
    tabular: bool,
    wrap: bool,
    trailing: Vec<El>,
    copy: Option<CopyAction>,
}

impl FactRow {
    pub fn new(key: impl Into<String>, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            tone: Tone::Neutral,
            monospace: false,
            tabular: false,
            wrap: false,
            trailing: Vec::new(),
            copy: None,
        }
    }

    /// The value's ink: body text by default, a status tone for a value that is one ("Expired").
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the value in the kit's monospace (ids, hashes, paths).
    pub fn monospace(mut self, on: bool) -> Self {
        self.monospace = on;
        self
    }

    /// Tabular figures, for a number that sits in a column or changes in place.
    pub fn tabular(mut self, on: bool) -> Self {
        self.tabular = on;
        self
    }

    /// Wraps a long value onto more lines instead of cutting it with an ellipsis.
    pub fn wrap(mut self, on: bool) -> Self {
        self.wrap = on;
        self
    }

    /// A button at the row's end (an "Open" or "Edit"), before any copy button.
    pub fn trailing(mut self, action: El) -> Self {
        self.trailing.push(action);
        self
    }

    /// Ends the row with a [`CopyButton`] that copies `copy_text` (the value, or its raw form).
    pub fn copy<S: 'static>(
        mut self,
        state: &CopyButtonState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState + 'static,
        copy_text: impl Into<String>,
    ) -> Self {
        self.copy = Some(CopyAction::new(&self.label, copy_text.into(), CopyKind::Plain, state, access));
        self
    }

    /// What the copy button copies, if the row has one.
    pub fn copies(&self) -> Option<&str> {
        self.copy.as_ref().map(|c| c.value.as_str())
    }

    pub(crate) fn value_style(&self, p: Paint) -> TextStyle {
        let style = if self.monospace { p.mono() } else { p.row_title() };
        if self.tabular { p.tabular(style) } else { style }
    }

    pub fn build(self, p: Paint) -> El {
        let value = value_text(self.value.clone(), self.value_style(p), p.tone(self.tone), self.wrap);
        let actions = finish(p, self.trailing, self.copy);
        shell(p, self.key, self.label, value, actions)
    }
}

/// A secret's row: a fixed mask until revealed, an eye to toggle it, and an optional copy button
/// that copies the real value either way.
pub struct SecretRow {
    key: String,
    label: String,
    value: String,
    revealed: bool,
    group: Option<usize>,
    toggle: Option<TxHandler>,
    trailing: Vec<El>,
    copy: Option<CopyAction>,
    secure: Option<TextEdit>,
}

impl SecretRow {
    pub fn new(key: impl Into<String>, label: impl Into<String>, value: impl Into<String>, revealed: bool) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            value: value.into(),
            revealed,
            group: None,
            toggle: None,
            trailing: Vec::new(),
            copy: None,
            secure: None,
        }
    }

    /// Shows the value in a read-only secure [`TextInput`] over `edit` (which holds the secret)
    /// instead of a text node, so no plain text node ever carries it: the field masks it until
    /// revealed and keeps it out of the accessibility tree. [`Self::group`] doesn't apply.
    pub fn secure_edit(mut self, edit: &TextEdit) -> Self {
        self.secure = Some(edit.clone());
        self
    }

    /// Spaces a revealed value into groups of `size` characters ("ABCD EFGH IJ") so a long key
    /// or recovery code reads in chunks. The copy button still copies it whole.
    pub fn group(mut self, size: usize) -> Self {
        self.group = (size > 0).then_some(size);
        self
    }

    /// Adds the eye button, which calls `on_toggle` with the revealed state it asks for.
    pub fn on_toggle<S: 'static>(self, on_toggle: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_toggle_tx(move |s: &mut S, revealed, _: &mut Tx| on_toggle(s, revealed))
    }

    /// [`Self::on_toggle`] with [`Tx`].
    pub fn on_toggle_tx<S: 'static>(mut self, on_toggle: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let next = !self.revealed;
        self.toggle = Some(TxHandler::new(move |s: &mut S, tx: &mut Tx| on_toggle(s, next, tx)));
        self
    }

    /// A button at the row's end, before the eye and copy buttons.
    pub fn trailing(mut self, action: El) -> Self {
        self.trailing.push(action);
        self
    }

    /// Ends the row with a [`CopyButton`] that copies the real secret, masked or not.
    pub fn copy<S: 'static>(
        mut self,
        state: &CopyButtonState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState + 'static,
    ) -> Self {
        self.copy = Some(CopyAction::new(&self.label, self.value.clone(), CopyKind::Secret, state, access));
        self
    }

    /// [`Self::copy`] with your own copy step: `on_copy(state, secret, tx)` runs after the row's
    /// concealed write, with the same button and copied state. Write the secret again there (a
    /// [`Tx::copy_secret`] on your own clear timer) to replace the row's in the same change, and
    /// log it; a handler that writes nothing keeps the row's concealed copy.
    ///
    /// ```ignore
    /// .copy_with(&s.copy_pw, |s: &mut App| &mut s.copy_pw, |s: &mut App, secret, tx| {
    ///     let _held = tx.copy_secret(secret, s.clear_after);
    ///     s.activity.copied("Password");
    /// })
    /// ```
    pub fn copy_with<S: 'static>(
        mut self,
        state: &CopyButtonState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState + 'static,
        on_copy: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        let kind = CopyKind::Custom(Rc::new(on_copy));
        self.copy = Some(CopyAction::new(&self.label, self.value.clone(), kind, state, access));
        self
    }

    /// What the copy button copies, if the row has one.
    pub fn copies(&self) -> Option<&str> {
        self.copy.as_ref().map(|c| c.value.as_str())
    }

    /// What the value line shows: [`MASK`] while hidden, else the value (grouped if asked).
    pub fn shown(&self) -> String {
        match (self.revealed, self.group) {
            (false, _) => MASK.to_owned(),
            (true, Some(size)) => group_chars(&self.value, size),
            (true, None) => self.value.clone(),
        }
    }

    pub fn build(self, p: Paint) -> El {
        let shown = self.shown();
        let value = if let Some(edit) = &self.secure {
            let style = if self.revealed { p.tabular(p.mono()) } else { p.row_title() };
            let field = TextInput::new(edit).secure().revealed(self.revealed).read_only(true).plain();
            field.width(None).text_style(style).label(self.label.clone()).build(p.k).key("value")
        } else if self.revealed {
            value_text(shown, p.tabular(p.mono()), p.text(), true)
        } else {
            // Read as hidden, never as a run of bullets.
            text(shown).key("value").font(p.row_title()).color(p.muted()).label("Hidden")
        };
        let mut actions = self.trailing;
        if let Some(handler) = self.toggle {
            actions.push(reveal_button(p, &self.label, self.revealed, handler));
        }
        let actions = finish(p, actions, self.copy);
        shell(p, self.key, self.label, value, actions)
    }
}

/// The eye: shows the secret while hidden, hides it while shown. Cut like the copy button, with
/// its glyphs trading places on the same small grow.
fn reveal_button(p: Paint, label: &str, revealed: bool, handler: TxHandler) -> El {
    let k = p.k;
    let (glyph, glyph_key, said) = if revealed {
        (k.glyph.eye_off, "glyph-hide", format!("Hide {label}"))
    } else {
        (k.glyph.eye, "glyph-show", format!("Show {label}"))
    };
    let slot = el()
        .key("glyph-slot")
        .size(GLYPH_SLOT, GLYPH_SLOT)
        .center()
        .child(icon(glyph, GLYPH).key(glyph_key).color(k.c.icon_muted).transition(copy::morph(p)))
        .a11y_hidden();
    let side = p.m.row_h_compact;
    let button = row()
        .key("reveal")
        .role("button")
        .label(said)
        .size(side, side)
        .center()
        .radius(p.m.radii.sm)
        .continuous_corners()
        .child(slot)
        .focusable(true)
        .keyboard_focus_only()
        .focus_ring(2.0, 0.0, k.c.border_focus)
        .on_press(handler);
    k.interactive(motion::tactile_press(button, p))
}

/// A one-time code's row: the code grouped for reading, its countdown, and an optional copy
/// button that copies the bare digits.
pub struct OtpRow {
    key: String,
    label: String,
    code: String,
    remaining: f32,
    period: f32,
    trailing: Vec<El>,
    copy: Option<CopyAction>,
}

impl OtpRow {
    /// `remaining_secs` of the code's `period_secs` are left (from the app's TOTP clock).
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        code: impl Into<String>,
        remaining_secs: f32,
        period_secs: f32,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            code: code.into(),
            remaining: remaining_secs,
            period: period_secs,
            trailing: Vec::new(),
            copy: None,
        }
    }

    /// A button at the row's end, before the countdown's copy button.
    pub fn trailing(mut self, action: El) -> Self {
        self.trailing.push(action);
        self
    }

    /// Ends the row with a [`CopyButton`] that copies the code without its spaces.
    pub fn copy<S: 'static>(
        mut self,
        state: &CopyButtonState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState + 'static,
    ) -> Self {
        let raw: String = self.code.chars().filter(|c| !c.is_whitespace()).collect();
        self.copy = Some(CopyAction::new(&self.label, raw, CopyKind::Plain, state, access));
        self
    }

    /// What the copy button copies, if the row has one.
    pub fn copies(&self) -> Option<&str> {
        self.copy.as_ref().map(|c| c.value.as_str())
    }

    pub fn build(self, p: Paint) -> El {
        let style = TextStyle { size: CODE_SIZE, line_height: CODE_LINE, ..p.tabular(p.mono()) };
        let value = text(format_otp_code(&self.code)).key("value").font(style).color(p.text());
        let mut actions = self.trailing;
        actions.push(countdown(p, self.remaining, self.period));
        let actions = finish(p, actions, self.copy);
        shell(p, self.key, self.label, value, actions)
    }
}

/// A capsule with a thin track that empties as the code ages and the seconds left beside it:
/// the accent at rest, the warning tone in the last seconds. It never blinks or glows.
fn countdown(p: Paint, remaining: f32, period: f32) -> El {
    let secs = otp_seconds(remaining);
    let warning = otp_tone(remaining) == Tone::Warning;
    let (mark, ink) = if warning { (p.tone_mark(Tone::Warning), p.warning()) } else { (p.k.c.bg_accent, p.muted()) };
    let fraction = otp_fraction(remaining, period);
    let track = row()
        .key("track")
        .w(TRACK_W)
        .h(TRACK_H)
        .clip_rounded(TRACK_H / 2.0)
        .continuous_corners()
        .fill(surface::tint(p, 0.10, 0.08))
        .child(el().key("fill").h_full().w_frac(fraction).radius(TRACK_H / 2.0).fill(mark));
    row()
        .key("countdown")
        .role("progressbar")
        .label("Time remaining")
        .range_value(f64::from(fraction) * f64::from(period.max(0.0)), 0.0, f64::from(period.max(0.0)))
        .a11y_value(if secs == 1 { "1 second".to_owned() } else { format!("{secs} seconds") })
        .h(CAPSULE_H)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(CAPSULE_H / 2.0)
        .continuous_corners()
        .fill(surface::tint(p, 0.05, 0.04))
        .child(track.a11y_hidden())
        .child(text(format!("{secs}s")).key("secs").font(p.tabular(p.meta())).color(ink).min_w(SECS_W).a11y_hidden())
}

/// Whole seconds left, rounded up as a countdown reads ("1s" until the code rolls over).
pub fn otp_seconds(remaining: f32) -> u32 {
    if remaining.is_finite() && remaining > 0.0 { remaining.ceil() as u32 } else { 0 }
}

/// How full the countdown's track is: the share of the period left, `0` when it can't be told.
pub fn otp_fraction(remaining: f32, period: f32) -> f32 {
    if remaining.is_finite() && period.is_finite() && period > 0.0 { (remaining / period).clamp(0.0, 1.0) } else { 0.0 }
}

/// The countdown's tone: [`Tone::Warning`] at or under [`OTP_WARNING_SECS`], else the accent.
pub fn otp_tone(remaining: f32) -> Tone {
    if remaining > OTP_WARNING_SECS { Tone::Accent } else { Tone::Warning }
}

/// A one-time code spaced for reading: six characters as `"482 910"`, eight as `"4829 1024"`,
/// other multiples of three or four in threes or fours, anything else in two halves (the
/// longer last). Spaces in `code` are dropped first; four characters or fewer stay whole.
pub fn format_otp_code(code: &str) -> String {
    let chars: Vec<char> = code.chars().filter(|c| !c.is_whitespace()).collect();
    let n = chars.len();
    let join = |parts: Vec<&[char]>| parts.iter().map(|part| part.iter().collect::<String>()).collect::<Vec<_>>().join(" ");
    if n <= 4 {
        chars.into_iter().collect()
    } else if n.is_multiple_of(4) && !n.is_multiple_of(3) {
        join(chars.chunks(4).collect())
    } else if n.is_multiple_of(3) {
        join(chars.chunks(3).collect())
    } else {
        let (head, tail) = chars.split_at(n / 2);
        join(vec![head, tail])
    }
}

/// `value` in space-separated groups of `size` characters (`size == 0` leaves it whole).
pub fn group_chars(value: &str, size: usize) -> String {
    if size == 0 {
        return value.to_owned();
    }
    let chars: Vec<char> = value.chars().collect();
    chars.chunks(size).map(|part| part.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "fact_row_tests.rs"]
mod tests;