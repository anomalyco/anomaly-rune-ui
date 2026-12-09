//! A shortcut recorder drawn with the 3D keycaps: press it (or focus it and press Enter or Space)
//! to listen, hold modifiers to see them sink into the tray, press a key to propose the chord.
//! Escape cancels and Backspace clears. Capture is `rune-headless`'s recorder machine
//! ([`ShortcutRecorderState`]); this module adds the look, reserved-chord conflicts, Reset/Clear
//! validation, and assertive screen-reader announcements on refusal.

use std::rc::Rc;

use rune::{Color, El, LiveRegion, Shadow, Shortcut, ShortcutError, Tx, col, row, text};
use rune_headless::shortcut::{ShortcutAccess, ShortcutChange, ShortcutValidate};
pub use rune_headless::{ShortcutRecorderState, ShortcutRejection, shortcut_error_message, shortcut_rejection_message};
use rune_kit::Keybind;

use crate::button::{Button, ButtonSize, ButtonTone};
use crate::keycaps::{Held, KEY_UP, KeySize, chord_text, held_caps, key_motion, tray_empty, tray_held, well};
use crate::surface::mini_caps;
use crate::theme::{KEYS, Paint, Tone};

/// Where a recorder sits: `Inline` as a row's trailing control (its problem goes in the row's
/// status line), `Field` as a framed field with its problem under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RecorderLayout {
    #[default]
    Inline,
    Field,
}

/// What a recorder shows now, derived from its state: one explicit phase instead of reading
/// three accessors at every call site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecorderPhase {
    /// At rest with the committed chord's keycaps (empty when none is set).
    Idle { keys: Vec<String> },
    /// Listening, with the modifiers held right now.
    Listening { held: Vec<String> },
    /// Still listening, showing the chord just refused and why.
    Refused { keys: Vec<String>, message: String },
}

impl RecorderPhase {
    pub fn of(state: &ShortcutRecorderState) -> Self {
        let keys = state.keycaps();
        match state.rejection() {
            Some(rejection) => Self::Refused { keys, message: format_rejection(rejection, state.refused()) },
            None if state.is_recording() => Self::Listening { held: keys },
            None => Self::Idle { keys },
        }
    }

    pub fn is_listening(&self) -> bool {
        !matches!(self, Self::Idle { .. })
    }

    /// Why the last chord was refused, while it shows.
    pub fn problem(&self) -> Option<&str> {
        match self {
            Self::Refused { message, .. } => Some(message),
            _ => None,
        }
    }
}

fn format_rejection(rejection: &ShortcutRejection, refused: Option<&Shortcut>) -> String {
    match rejection {
        ShortcutRejection::Error(error) => shortcut_error_message(error, refused),
        ShortcutRejection::Message(_) => shortcut_rejection_message(rejection, refused),
    }
}

/// Why a recorder's chord can't be used, for a settings row's problem line.
pub fn problem(state: &ShortcutRecorderState) -> Option<String> {
    RecorderPhase::of(state).problem().map(str::to_owned)
}

/// Chords something else already owns (another action in the app, the OS), refused with a
/// sentence that names the owner: "⌘K is used by Quick Jump."
#[derive(Clone, Debug, Default)]
pub struct Reserved {
    entries: Vec<(Shortcut, String)>,
}

impl Reserved {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, shortcut: Shortcut, owner: impl Into<String>) -> Self {
        self.entries.push((shortcut, owner.into()));
        self
    }

    /// [`Self::with`] from a spec such as `"mod+k"`; a spec that doesn't parse reserves nothing.
    pub fn with_spec(self, spec: &str, owner: impl Into<String>) -> Self {
        match spec.parse::<Shortcut>() {
            Ok(shortcut) => self.with(shortcut, owner),
            Err(_) => self,
        }
    }

    /// Reserves another recorder's currently committed chord, if it has one.
    pub fn with_state(self, state: &ShortcutRecorderState, owner: impl Into<String>) -> Self {
        match state.shortcut() {
            Some(shortcut) => self.with(shortcut.clone(), owner),
            None => self,
        }
    }

    pub fn owner(&self, shortcut: &Shortcut) -> Option<&str> {
        self.entries.iter().find(|(held, _)| held == shortcut).map(|(_, owner)| owner.as_str())
    }

    /// Refuses a chord something else owns. Clearing (`None`) is always allowed.
    pub fn check(&self, next: Option<&Shortcut>) -> Result<(), ShortcutRejection> {
        match next.and_then(|chord| self.owner(chord).map(|owner| (chord, owner))) {
            Some((chord, owner)) => {
                Err(ShortcutRejection::Message(format!("{} is used by {owner}.", chord_text(&chord.keycaps()))))
            }
            None => Ok(()),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The recorder: `ShortcutRecorder::new("dictation", &s.dictation, |s| &mut s.dictation)`, then
/// a layout, reserved chords, optional `on_validate` / `on_change`, and optional Reset/Clear.
pub struct ShortcutRecorder<S> {
    key: String,
    state: ShortcutRecorderState,
    access: ShortcutAccess<S>,
    layout: RecorderLayout,
    size: KeySize,
    label: Option<String>,
    width: f32,
    reserved: Reserved,
    validate: Option<ShortcutValidate<S>>,
    change: Option<ShortcutChange<S>>,
    reset: Option<Option<Shortcut>>,
    clearable: bool,
    disabled: bool,
}

impl<S: 'static> ShortcutRecorder<S> {
    pub fn new(
        key: impl Into<String>,
        state: &ShortcutRecorderState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut ShortcutRecorderState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            state: state.clone(),
            access: Rc::new(access),
            layout: RecorderLayout::Inline,
            size: KeySize::Small,
            label: None,
            width: 200.0,
            reserved: Reserved::new(),
            validate: None,
            change: None,
            reset: None,
            clearable: false,
            disabled: false,
        }
    }

    pub fn layout(mut self, layout: RecorderLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn inline(self) -> Self {
        self.layout(RecorderLayout::Inline)
    }

    /// A framed field `width` points wide.
    pub fn field(mut self, width: f32) -> Self {
        self.width = width;
        self.layout(RecorderLayout::Field)
    }

    pub fn size(mut self, size: KeySize) -> Self {
        self.size = size;
        self
    }

    /// What the shortcut does ("Toggle dictation"); assistive technology reads the keys as its
    /// value.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn reserved(mut self, reserved: Reserved) -> Self {
        self.reserved = reserved;
        self
    }

    /// Dynamic policy validation run after [`Self::reserved`] and before [`Self::on_change`].
    pub fn on_validate(
        mut self,
        validate: impl Fn(&mut S, Option<&Shortcut>, &mut Tx) -> Result<(), ShortcutRejection> + 'static,
    ) -> Self {
        self.validate = Some(Rc::new(validate));
        self
    }

    /// Registers `next` (None clears), or refuses it with the error the recorder then shows.
    /// Register the new chord before letting go of the old one, so a failure keeps it working.
    pub fn on_change(
        mut self,
        change: impl Fn(&mut S, Option<&Shortcut>, &mut Tx) -> Result<(), ShortcutError> + 'static,
    ) -> Self {
        self.change = Some(Rc::new(change));
        self
    }

    /// Offers "Reset" while the chord differs from `default`.
    pub fn reset_to(mut self, default: Option<Shortcut>) -> Self {
        self.reset = Some(default);
        self
    }

    /// [`Self::reset_to`] parsed from a shortcut spec such as `"alt+space"`.
    pub fn reset_to_spec(self, spec: &str) -> Self {
        self.reset_to(spec.parse().ok())
    }

    /// Offers "Clear" while a chord is set.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn build(self, p: Paint) -> El {
        let phase = RecorderPhase::of(&self.state);
        let content = match self.layout {
            RecorderLayout::Inline => inline_face(p, &phase, self.size),
            RecorderLayout::Field => field_face(p, &phase, self.size, self.width),
        };
        let (reserved, custom_validate, change_for_capture) =
            (self.reserved.clone(), self.validate.clone(), self.change.clone());

        let control = rune_headless::shortcut::ShortcutRecorder::from_rc(
            self.key.clone(),
            &self.state,
            content,
            Rc::clone(&self.access),
        )
        .label_opt(self.label.clone())
        .placeholders("Not set", "Press shortcut")
        .disabled(self.disabled)
        .on_validate(move |s: &mut S, next, tx| {
            let result = reserved
                .check(next)
                .and_then(|()| custom_validate.as_ref().map_or(Ok(()), |validate| validate(s, next, tx)));
            if let Err(ref rejection) = result {
                tx.announce(format_rejection(rejection, next), LiveRegion::Assertive);
            }
            result
        })
        .on_change_rc(change_for_capture.map(|change| -> ShortcutChange<S> {
            Rc::new(move |s: &mut S, next, tx| {
                let res = change(s, next, tx);
                if let Err(ref err) = res {
                    tx.announce(shortcut_error_message(err, next), LiveRegion::Assertive);
                }
                res
            })
        }))
        .build()
        // A click focuses it even where clicks light no ring: focus carries Escape to it, and
        // losing focus to another recorder stops it, so only one ever listens.
        .focus_on_press();
        // At rest the tray sits on the rail; listening, the ring stays inside it, off the card edge.
        let bleed = self.layout == RecorderLayout::Inline && !phase.is_listening();
        let control = if bleed { control.mr(-KEYS.focus_pad) } else { control };

        let current = self.state.shortcut().cloned();
        let mut actions = Vec::new();
        if !phase.is_listening() && !self.disabled {
            if let Some(default) = self.reset.clone().filter(|default| *default != current) {
                actions.push(quiet(
                    p,
                    "reset",
                    "Reset",
                    commit(&self.access, &self.reserved, &self.validate, &self.change, default),
                ));
            }
            if self.clearable && current.is_some() {
                actions.push(quiet(
                    p,
                    "clear",
                    "Clear",
                    commit(&self.access, &self.reserved, &self.validate, &self.change, None),
                ));
            }
        }
        let line = row().key(format!("{}-line", self.key)).gap(6.0).center_y().children(actions).child(control);
        match (self.layout, phase.problem()) {
            (RecorderLayout::Field, Some(message)) => {
                col().key(format!("{}-field", self.key)).gap(6.0).items_end().child(line).child(
                    text(message.to_owned())
                        .key("error")
                        .role("alert")
                        .font(p.description())
                        .color(p.tone(Tone::Danger))
                        .w(self.width),
                )
            }
            _ => line,
        }
    }
}

/// Validates and commits a programmatic `Reset` or `Clear` through `reserved`, `validate`, and
/// `change`. Any refusal surfaces on the recorder state and announces assertively instead of
/// silently failing or creating a duplicate chord.
fn apply_commit<S>(
    s: &mut S,
    tx: &mut Tx,
    access: &ShortcutAccess<S>,
    reserved: &Reserved,
    validate: &Option<ShortcutValidate<S>>,
    change: &Option<ShortcutChange<S>>,
    next: Option<Shortcut>,
) {
    let result = reserved
        .check(next.as_ref())
        .and_then(|()| validate.as_ref().map_or(Ok(()), |validate| validate(s, next.as_ref(), tx)))
        .and_then(|()| {
            change.as_ref().map_or(Ok(()), |change| change(s, next.as_ref(), tx).map_err(ShortcutRejection::Error))
        });
    match result {
        Ok(()) => *access(s) = ShortcutRecorderState::new(next),
        Err(rejection) => {
            tx.announce(format_rejection(&rejection, next.as_ref()), LiveRegion::Assertive);
            let st = access(s);
            st.begin();
            st.finish_validation(next, Err(rejection));
        }
    }
}

fn commit<S: 'static>(
    access: &ShortcutAccess<S>,
    reserved: &Reserved,
    validate: &Option<ShortcutValidate<S>>,
    change: &Option<ShortcutChange<S>>,
    next: Option<Shortcut>,
) -> impl Fn(&mut S, &mut Tx) + 'static {
    let (access, reserved, validate, change) = (Rc::clone(access), reserved.clone(), validate.clone(), change.clone());
    move |s: &mut S, tx: &mut Tx| apply_commit(s, tx, &access, &reserved, &validate, &change, next.clone())
}

fn quiet<S: 'static>(p: Paint, key: &str, label: &str, press: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    Button::new(label).tone(ButtonTone::GhostMuted).size(ButtonSize::Small).key(key).on_press_tx(press).build(p)
}

/// Keycap legends a platform draws for modifiers, which keep their place in the tray by name.
const MODIFIERS: [&str; 10] = ["⌘", "⇧", "⌥", "⌃", "Ctrl", "Alt", "Shift", "Super", "Win", "Fn"];

/// `keys` as tray keys: modifiers by their legend, the final non-modifier key by `"key"` (so
/// changing only the key rolls its legend over), and any earlier non-modifier keys uniquely
/// indexed so keys never collide.
pub fn held_keys(keys: &[String], down: bool) -> Vec<Held> {
    let last_non_mod = keys.iter().rposition(|legend| !MODIFIERS.contains(&legend.as_str()));
    keys.iter()
        .enumerate()
        .map(|(index, legend)| {
            let id = if MODIFIERS.contains(&legend.as_str()) {
                legend.clone()
            } else if Some(index) == last_non_mod {
                "key".to_owned()
            } else {
                format!("key-{index}")
            };
            Held { id, legend: legend.clone(), down }
        })
        .collect()
}

/// The words a recorder shows while it listens with nothing held, and in an empty slot.
const PROMPT: &str = "Press shortcut…";
const EMPTY: &str = "Record shortcut";
/// What an empty field says on its left, where a chord's keys would rest.
const UNSET: &str = "Not set";

/// The quiet words at the far end of an idle field, saying what a click does. A listening
/// field shows Escape's keycap there instead.
fn field_hint(phase: &RecorderPhase) -> Option<&'static str> {
    match phase {
        RecorderPhase::Idle { keys } if keys.is_empty() => Some("Click to record"),
        RecorderPhase::Idle { .. } => Some("Click to change"),
        _ => None,
    }
}

/// The listening mark: a breathing accent dot (a still one under Reduce Motion), or a still
/// danger dot on a refusal. It keeps one key and one place, so a refusal and the next try only
/// change its colour.
fn mark(p: Paint, phase: &RecorderPhase) -> Option<El> {
    match phase {
        RecorderPhase::Idle { .. } => None,
        RecorderPhase::Listening { .. } if p.reduced_motion => Some(p.dot(Tone::Accent).key("mark")),
        RecorderPhase::Listening { .. } => Some(p.pulsing_dot(Tone::Accent).key("mark")),
        RecorderPhase::Refused { .. } => Some(p.dot(Tone::Danger).key("mark")),
    }
}

fn prompt(p: Paint) -> El {
    text(PROMPT).key("prompt").font(p.strong()).color(p.accent())
}

/// The keys a phase shows, if any: the committed or refused chord at rest, or what is held now.
fn shown_keys(phase: &RecorderPhase) -> Option<Vec<Held>> {
    match phase {
        RecorderPhase::Idle { keys } | RecorderPhase::Refused { keys, .. } if !keys.is_empty() => {
            Some(held_keys(keys, false))
        }
        // Held modifiers sink into the tray as they would on the keyboard.
        RecorderPhase::Listening { held } if !held.is_empty() => Some(held_keys(held, true)),
        _ => None,
    }
}

/// The ring a recorder wears while it listens or refuses: a one-point line and a soft halo
/// outside it. At rest both are clear, so every state change is a colour spring and never moves
/// the layout.
fn rings(p: Paint, phase: &RecorderPhase) -> [Shadow; 2] {
    let k = p.k;
    let c = &k.c;
    let (line, halo) = match phase {
        RecorderPhase::Idle { .. } => (Color::TRANSPARENT, Color::TRANSPARENT),
        RecorderPhase::Listening { .. } => (c.border_focus, k.alpha(c.border_focus, 0.22)),
        RecorderPhase::Refused { .. } => (c.danger.fg, k.alpha(c.danger.fg, 0.2)),
    };
    [Shadow { spread: 1.0, color: line, ..Shadow::default() }, Shadow { spread: 3.5, color: halo, ..Shadow::default() }]
}

/// Clear space beside a mark or a line of copy at the recorder's rounded end, equal to the
/// space above and below the mark, so it sits concentric with the end cap.
fn lead(p: Paint, size: KeySize) -> f32 {
    (size.tray_h() - p.m.dot) / 2.0
}

/// A listening inline recorder's quiet Escape cap, concentric with the face's rounded end.
const ESC_CAP: f32 = 18.0;
fn escape_cap(p: Paint, size: KeySize) -> El {
    let inset = ((size.tray_h() - ESC_CAP) / 2.0).max(0.0);
    let cap = mini_caps(p, "esc-cap", &["esc"], ESC_CAP);
    row().key("esc").h(size.tray_h()).pr(inset).center_y().child(cap).a11y_hidden()
}

fn inline_face(p: Paint, phase: &RecorderPhase, size: KeySize) -> El {
    let k = p.k;
    let c = &k.c;
    let slot = match (phase, shown_keys(phase)) {
        (_, Some(keys)) => tray_held(p, "tray", size, &keys),
        (RecorderPhase::Idle { .. }, None) => tray_empty(p, "slot", size, EMPTY),
        (_, None) => row().key("slot").h(size.tray_h()).center_y().child(prompt(p)),
    };
    let esc = phase.is_listening().then(|| escape_cap(p, size));
    let marked = mark(p, phase);
    let mut face = row()
        .key("face")
        .padding(KEYS.focus_pad)
        .gap(8.0)
        .center_y()
        .radius(size.button_radius())
        .continuous_corners()
        .focus_ring(2.0, 0.0, c.border_focus);
    if marked.is_some() {
        face = face.pl(lead(p, size) + KEYS.focus_pad);
    }
    let [line, halo] = rings(p, phase);
    let face = face.children(marked).child(slot).children(esc);
    let face = face.box_shadow(line).box_shadow(halo).motion(key_motion(p, KEY_UP));
    match phase {
        // The kit's hover: in at once, out on a short ease.
        RecorderPhase::Idle { .. } => k.interactive(face),
        RecorderPhase::Listening { .. } => face.fill(k.alpha(c.border_focus, 0.07)),
        RecorderPhase::Refused { .. } => face.fill(k.alpha(c.danger.fg, 0.08)),
    }
}

/// The field is one long well, as tall and as round as a text field or a picker beside it: its
/// keys rest at its start as in a tray, and a quiet hint (or Escape's keycap while listening)
/// balances them at the far end. Every phase keeps the well's height, so nothing moves when it
/// starts or stops listening.
fn field_face(p: Paint, phase: &RecorderPhase, size: KeySize, width: f32) -> El {
    let k = p.k;
    let keys = shown_keys(phase);
    let marked = mark(p, phase);
    let inset = KEYS.tray_pad + KEYS.focus_pad;
    let start = if keys.is_some() && marked.is_none() { inset } else { lead(p, size) + KEYS.focus_pad };
    let body = match (keys, phase) {
        (Some(keys), _) => {
            row().key("keys").gap(KEYS.gap).center_y().motion(key_motion(p, KEY_UP)).children(held_caps(p, size, &keys))
        }
        (None, RecorderPhase::Idle { .. }) => {
            row().key("keys").child(text(UNSET).key("empty").font(p.description()).color(p.muted()))
        }
        (None, _) => row().key("keys").child(prompt(p)),
    };
    let trailing = match field_hint(phase) {
        Some(hint) => text(hint).key("hint").font(p.description()).color(p.faint()).truncate().shrink().min_w(0.0),
        None => Keybind::new(&["esc"]).build(k).key("hint"),
    };
    let lead_group = row().key("lead").gap(8.0).center_y().children(marked).child(body);
    let [line, halo] = rings(p, phase);
    let radius = p.m.radii.md;
    // The ring hangs outside the well, which clips its keys.
    let well = well(
        p,
        row()
            .key("well")
            .w_full()
            .h(size.tray_h() + 2.0 * KEYS.focus_pad)
            .pl(start)
            .pr(lead(p, size) + KEYS.focus_pad)
            .gap(8.0)
            .center_y()
            .justify_between(),
        radius,
    )
    .child(lead_group)
    .child(trailing.a11y_hidden());
    let well = if matches!(phase, RecorderPhase::Idle { .. }) { k.interactive(well) } else { well };
    row()
        .key("face")
        .w(width)
        .radius(radius)
        .continuous_corners()
        .focus_ring(2.0, 1.0, k.c.border_focus)
        .box_shadow(line)
        .box_shadow(halo)
        .child(well)
}
#[cfg(test)]
#[path = "shortcut_recorder_tests.rs"]
mod tests;
