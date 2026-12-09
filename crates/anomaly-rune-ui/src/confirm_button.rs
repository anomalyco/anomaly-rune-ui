//! A confirm-in-place button for everyday destructive actions ("Delete", "Reset") that don't
//! deserve a modal: the first press arms it, the second, within [`ARMED_SECS`], confirms.
//!
//! At rest it is a plain push button. Armed, it widens on a critically damped spring into a
//! calm danger-tinted pill (an 8 % danger wash, a top-lit rim cut 24 % toward danger, danger
//! ink) while its label rolls in place from "Delete" to "Confirm delete?". It disarms on its
//! own after [`ARMED_SECS`], on Escape, and when it loses focus; assistive technology hears the
//! armed step as it happens. Under Reduce Motion the change lands at once.
//!
//! The host keeps a [`ConfirmState`] and ticks it from its poll hook, so an idle window draws
//! nothing and the armed pill relaxes on its own:
//!
//! ```ignore
//! fn poll(s: &mut App, now: f64, _: &mut Tx) -> bool {
//!     s.delete.tick(now)
//! }
//!
//! ConfirmButton::new("delete-vault", "Delete", s.delete, |s: &mut App| &mut s.delete)
//!     .on_confirm(|s: &mut App, tx| s.delete_vault(tx))
//!     .build(p)
//! ```

use std::rc::Rc;

use rune::{El, LiveRegion, Spring, Tx, row};
use rune_kit::{ButtonMetrics, ButtonSkin, ButtonVariant, ControlSize, RollingText, State};

use crate::color::mix_srgb;
use crate::surface;
use crate::theme::Paint;

/// How long an armed button waits for its second press, in seconds on [`Tx::clock`].
pub const ARMED_SECS: f64 = 4.0;
/// The morph between rest and armed: width, corners, fill, rim and the label's roll share it.
pub const MORPH: Spring = Spring::new(0.24, 0.0);
/// The armed pill's wash: this much of the danger signal over whatever ground it sits on.
const ARMED_WASH: f32 = 0.08;
/// How far the armed rim is cut from the page toward the danger signal, before the overhead
/// light lifts its top edge and settles its bottom.
const ARMED_RIM: f32 = 0.24;
/// The armed pill's hover and press overlays, in the danger signal.
const ARMED_HOVER: f32 = 0.05;
const ARMED_PRESS: f32 = 0.10;
/// How far a press sinks the button.
const PRESS_SCALE: f32 = 0.97;

/// Where a confirm-in-place button stands: at rest, or armed until a deadline on [`Tx::clock`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ConfirmState {
    #[default]
    Idle,
    /// Waiting for the second press until `until` (seconds on [`Tx::clock`]).
    Armed { until: f64 },
}

impl ConfirmState {
    pub const fn is_armed(&self) -> bool {
        matches!(self, Self::Armed { .. })
    }

    /// Arms for [`ARMED_SECS`] from `now`, and asks the window to wake when that runs out so
    /// [`Self::tick`] can relax it.
    pub fn arm(&mut self, now: f64, tx: &mut Tx) {
        let until = now + ARMED_SECS;
        *self = Self::Armed { until };
        tx.wake_at(until);
    }

    /// Back to rest at once (Escape, focus moving away, the action done elsewhere). Returns
    /// `true` when it was armed.
    pub fn disarm(&mut self) -> bool {
        let was = self.is_armed();
        *self = Self::Idle;
        was
    }

    /// Relaxes an armed button whose time ran out. Returns `true` only when that changed what
    /// shows, so a poll hook built on it asks for no frames while nothing happens.
    pub fn tick(&mut self, now: f64) -> bool {
        match *self {
            Self::Armed { until } if now >= until => self.disarm(),
            _ => false,
        }
    }

    /// A press: the first arms and returns `false`; a second before the deadline confirms,
    /// returns `true` and rests the button. A press after the deadline (before a tick caught
    /// it) arms afresh rather than confirming a stale question.
    pub fn press(&mut self, now: f64, tx: &mut Tx) -> bool {
        match *self {
            Self::Armed { until } if now < until => {
                *self = Self::Idle;
                true
            }
            _ => {
                self.arm(now, tx);
                false
            }
        }
    }
}

type ConfirmAccess<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut ConfirmState>;
type ConfirmCallback<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// A push button that asks once, in place, before a destructive action. See the module docs.
pub struct ConfirmButton<S> {
    key: String,
    label: String,
    confirm_label: Option<String>,
    state: ConfirmState,
    access: ConfirmAccess<S>,
    on_confirm: Option<ConfirmCallback<S>>,
    danger_at_rest: bool,
    disabled: bool,
}

impl<S: 'static> ConfirmButton<S> {
    /// `key` must be unique in the window and stable between builds (it also keys the rolling
    /// label); `state` is the host's [`ConfirmState`] as it stands, `access` reaches it.
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        state: ConfirmState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut ConfirmState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            confirm_label: None,
            state,
            access: Rc::new(access),
            on_confirm: None,
            danger_at_rest: false,
            disabled: false,
        }
    }

    /// The armed label. Defaults to "Confirm delete?" for "Delete".
    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = Some(label.into());
        self
    }

    /// Sets the resting label in danger ink, for an action that is destructive at a glance.
    pub fn danger_at_rest(mut self, on: bool) -> Self {
        self.danger_at_rest = on;
        self
    }

    /// Dims the button and stops it taking focus or presses; a disabled button never shows
    /// armed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs on the confirming (second) press.
    pub fn on_confirm(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    /// The label the armed button shows and says.
    pub fn armed_label(&self) -> String {
        self.confirm_label.clone().unwrap_or_else(|| default_confirm_label(&self.label))
    }

    pub fn build(self, p: Paint) -> El {
        let k = p.k;
        let c = &k.c;
        let armed = self.state.is_armed() && !self.disabled;
        let confirm = self.armed_label();
        let shown = if armed { confirm.clone() } else { self.label.clone() };
        // The theme's large push button, so the resting button matches its neighbours exactly.
        let metrics = k.metrics.button.unwrap_or_else(|| ButtonMetrics::kit(k)).get(ControlSize::Large);
        let skin = ButtonSkin::for_variant(k, ButtonVariant::Neutral);
        let ink = if armed || self.danger_at_rest { c.danger.fg } else { skin.ink };
        let spring = if p.reduced_motion { Spring::NONE } else { MORPH };

        let label = RollingText::new(format!("{}.label", self.key), shown.clone())
            .font(p.strong())
            .color(ink)
            .spring(MORPH)
            .reduced_motion(p.reduced_motion)
            .build(k)
            .a11y_hidden();
        // Its edges spring on the label's own curve, so the padding holds as the label widens.
        let base = row()
            .key(self.key.clone())
            .h(metrics.height)
            .px(metrics.padding_x)
            .center()
            .motion(spring)
            .width_leads()
            .role("button")
            .label(shown)
            .child(label);

        if self.disabled {
            let rest = skin.paint(k, base.radius(metrics.radius), State::Disabled, false);
            return k.disabled_dim_alpha(rest, true, skin.disabled_opacity).disabled(true);
        }

        let mut button = if armed {
            let danger = c.danger;
            let (top, bottom) = surface::callout_rim(p, mix_srgb(c.bg_base, danger.icon, ARMED_RIM));
            let pill = base
                .radius(metrics.height / 2.0)
                .continuous_corners()
                .fill(danger.icon.alpha(ARMED_WASH))
                .border_gradient(surface::RIM, top, bottom)
                .focusable(true);
            k.interactive_with(
                k.focus_ring(pill, 2.0, 2.0),
                danger.icon.alpha(ARMED_HOVER),
                danger.icon.alpha(ARMED_PRESS),
            )
            .description("Press again to confirm.")
        } else {
            skin.paint(k, base.radius(metrics.radius).continuous_corners(), State::Rest, true)
        };
        if !p.reduced_motion {
            button = button.press_scale(PRESS_SCALE);
        }
        button = button.keyboard_focus_only();

        let access = Rc::clone(&self.access);
        let on_confirm = self.on_confirm;
        let hint = format!("{confirm} Press again to confirm.");
        button = button.on_press_tx(move |s: &mut S, tx: &mut Tx| {
            if access(s).press(tx.clock(), tx) {
                if let Some(ref confirmed) = on_confirm {
                    confirmed(s, tx);
                }
            } else {
                tx.announce(hint.clone(), LiveRegion::Assertive);
            }
        });
        if armed {
            let on_escape = Rc::clone(&self.access);
            let on_blur = Rc::clone(&self.access);
            button = button
                .on_escape(move |s: &mut S, _: &mut Tx| {
                    on_escape(s).disarm();
                })
                .on_focus_lost(move |s: &mut S, _: &mut Tx| {
                    on_blur(s).disarm();
                });
        }
        button
    }
}

/// "Delete" → "Confirm delete?": the verb, lower-cased after "Confirm", asked.
fn default_confirm_label(label: &str) -> String {
    let verb = label.trim().trim_end_matches('…');
    let mut chars = verb.chars();
    let lowered = match (chars.next(), chars.clone().next()) {
        // An acronym ("SSH keys") keeps its capitals.
        (Some(_), Some(second)) if second.is_uppercase() => verb.to_owned(),
        (Some(first), _) => first.to_lowercase().chain(chars).collect(),
        (None, _) => String::new(),
    };
    format!("Confirm {lowered}?")
}

#[cfg(test)]
#[path = "confirm_button_tests.rs"]
mod tests;