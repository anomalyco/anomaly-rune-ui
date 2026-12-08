//! A shortcut recorder drawn with the 3D keycaps: press it (or focus it and press Enter or Space)
//! to listen, hold modifiers to see them sink into the tray, press a key to propose the chord.
//! Escape cancels and Backspace clears. Capture is `rune-headless`'s recorder machine
//! ([`ShortcutRecorderState`]); this module adds the look, reserved-chord conflicts, and
//! Clear and Reset.

use std::rc::Rc;

use rune::{El, Shadow, Shortcut, ShortcutError, Tx, col, row, text};
use rune_headless::shortcut::{ShortcutAccess, ShortcutChange};
pub use rune_headless::{ShortcutRecorderState, ShortcutRejection, shortcut_error_message, shortcut_rejection_message};
use rune_kit::{Button, ButtonVariant, ControlSize, Keybind};

use crate::keycaps::{Held, KeySize, tray_held, tray_placeholder};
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
        if let Some(rejection) = state.rejection() {
            let message = match rejection {
                ShortcutRejection::Error(error) => shortcut_error_message(error, state.refused()),
                ShortcutRejection::Message(_) => shortcut_rejection_message(rejection, state.refused()),
            };
            return Self::Refused { keys: state.keycaps(), message };
        }
        if state.is_recording() {
            Self::Listening { held: state.keycaps() }
        } else {
            Self::Idle { keys: state.keycaps() }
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

    pub fn owner(&self, shortcut: &Shortcut) -> Option<&str> {
        self.entries.iter().find(|(held, _)| held == shortcut).map(|(_, owner)| owner.as_str())
    }

    /// Refuses a chord something else owns. Clearing (`None`) is always allowed.
    pub fn check(&self, next: Option<&Shortcut>) -> Result<(), ShortcutRejection> {
        match next.and_then(|chord| self.owner(chord).map(|owner| (chord, owner))) {
            Some((chord, owner)) => {
                Err(ShortcutRejection::Message(format!("{} is used by {owner}.", chord.keycaps().concat())))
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
/// a layout, reserved chords, `on_change` (which registers the chord, or refuses it) and an
/// optional Reset target.
pub struct ShortcutRecorder<S> {
    key: String,
    state: ShortcutRecorderState,
    access: ShortcutAccess<S>,
    layout: RecorderLayout,
    size: KeySize,
    label: Option<String>,
    width: f32,
    reserved: Reserved,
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
        let reserved = self.reserved.clone();
        let control = rune_headless::shortcut::ShortcutRecorder::from_rc(
            self.key.clone(),
            &self.state,
            content,
            Rc::clone(&self.access),
        )
        .label_opt(self.label.clone())
        .placeholders("Not set", "Type a shortcut")
        .disabled(self.disabled)
        .on_validate(move |_: &mut S, next, _| reserved.check(next))
        .on_change_rc(self.change.clone())
        .build();

        let current = self.state.shortcut().cloned();
        let mut actions = Vec::new();
        if !phase.is_listening() && !self.disabled {
            if let Some(default) = self.reset.clone().filter(|default| *default != current) {
                actions.push(quiet(p, "reset", "Reset", commit(&self.access, &self.change, default)));
            }
            if self.clearable && current.is_some() {
                actions.push(quiet(p, "clear", "Clear", commit(&self.access, &self.change, None)));
            }
        }
        let line = row().key(format!("{}-line", self.key)).gap(6.0).center_y().children(actions).child(control);
        match (self.layout, phase.problem()) {
            (RecorderLayout::Field, Some(message)) => col()
                .key(format!("{}-field", self.key))
                .gap(6.0)
                .items_end()
                .child(line)
                .child(
                    text(message.to_owned())
                        .key("error")
                        .role("alert")
                        .font(p.description())
                        .color(p.tone(Tone::Danger))
                        .w(self.width),
                ),
            _ => line,
        }
    }
}

/// A press that commits `next` through `change` and, if it was taken, into the state.
fn commit<S: 'static>(
    access: &ShortcutAccess<S>,
    change: &Option<ShortcutChange<S>>,
    next: Option<Shortcut>,
) -> impl Fn(&mut S, &mut Tx) + 'static {
    let (access, change) = (Rc::clone(access), change.clone());
    move |s: &mut S, tx: &mut Tx| {
        let taken = match &change {
            Some(change) => change(s, next.as_ref(), tx).is_ok(),
            None => true,
        };
        if taken {
            *access(s) = ShortcutRecorderState::new(next.clone());
        }
    }
}

fn quiet<S: 'static>(p: Paint, key: &str, label: &str, press: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    Button::new(label)
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .on_press_tx(press)
        .build(p.k)
        .key(key)
}

/// Keycap legends a platform draws for modifiers, which keep their place in the tray by name.
const MODIFIERS: [&str; 10] = ["⌘", "⇧", "⌥", "⌃", "Ctrl", "Alt", "Shift", "Super", "Win", "Fn"];

/// `keys` as tray keys: modifiers by their legend, the last key by its slot, so changing only
/// the key rolls its legend over.
pub fn held_keys(keys: &[String], down: bool) -> Vec<Held> {
    keys.iter()
        .map(|legend| {
            let id = if MODIFIERS.contains(&legend.as_str()) { legend.clone() } else { "key".to_owned() };
            Held { id, legend: legend.clone(), down }
        })
        .collect()
}

fn keys_slot(p: Paint, phase: &RecorderPhase, size: KeySize) -> El {
    match phase {
        RecorderPhase::Idle { keys } if keys.is_empty() => tray_placeholder(p, "slot", size, "Not set"),
        RecorderPhase::Idle { keys } | RecorderPhase::Refused { keys, .. } => {
            tray_held(p, "tray", size, &held_keys(keys, false))
        }
        RecorderPhase::Listening { held } if held.is_empty() => row()
            .key("slot")
            .h(size.tray_h())
            .px(8.0)
            .gap(8.0)
            .center()
            .child(p.pulsing_dot(Tone::Accent))
            .child(text("Type a shortcut…").key("prompt").font(p.strong()).color(p.accent())),
        // Held modifiers sink into the tray as they would on the keyboard.
        RecorderPhase::Listening { held } => tray_held(p, "tray", size, &held_keys(held, true)),
    }
}

/// A one-point ring that never moves the layout.
fn ring(color: rune::Color) -> Shadow {
    Shadow { spread: 1.0, color, ..Shadow::default() }
}

fn inline_face(p: Paint, phase: &RecorderPhase, size: KeySize) -> El {
    let c = &p.k.c;
    let face = row()
        .key("face")
        .padding(KEYS.focus_pad)
        .center_y()
        .radius(size.button_radius())
        .continuous_corners()
        .focus_ring(2.0, 0.0, c.border_focus)
        .child(keys_slot(p, phase, size));
    match phase {
        RecorderPhase::Idle { .. } => face.hover(c.hover).press(c.pressed),
        RecorderPhase::Listening { .. } => face.fill(c.layer_02).box_shadow(ring(c.border_focus)),
        RecorderPhase::Refused { .. } => face.fill(c.danger.bg).box_shadow(ring(c.danger.border)),
    }
}

fn field_face(p: Paint, phase: &RecorderPhase, size: KeySize, width: f32) -> El {
    let k = p.k;
    let c = &k.c;
    let trailing = match phase {
        RecorderPhase::Idle { .. } => text("Record").key("hint").font(p.meta()).color(p.faint()),
        _ => Keybind::new(&["esc"]).build(k).key("hint"),
    };
    let mut field = row()
        .key("face")
        .w(width)
        .h(size.tray_h() + 2.0 * KEYS.focus_pad)
        .pl(KEYS.focus_pad)
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .justify_between()
        .radius(size.button_radius())
        .continuous_corners()
        .fill(c.bg_base)
        .focus_ring(2.0, 0.0, c.border_focus)
        .child(keys_slot(p, phase, size))
        .child(trailing.a11y_hidden());
    for shadow in k.shadow_layers(k.elevation.input()) {
        field = field.box_shadow(shadow);
    }
    match phase {
        RecorderPhase::Idle { .. } => field.hover(c.hover),
        RecorderPhase::Listening { .. } => field.box_shadow(ring(c.border_focus)),
        RecorderPhase::Refused { .. } => field.box_shadow(ring(c.danger.border)),
    }
}

#[cfg(test)]
#[path = "shortcut_recorder_tests.rs"]
mod tests;
