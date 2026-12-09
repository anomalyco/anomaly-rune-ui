//! Copy-to-clipboard button whose glyph morphs into a success checkmark on a `0.14s`
//! critically damped spring (an instant swap under Reduce Motion) and holds it for
//! [`COPY_DURATION`], built directly on [`rune_kit::CopyButtonState`] (zero duplicated timer
//! machine). Hover arrives at once and leaves on the kit's short ease, as every control does, and
//! a press sinks the button on the shared tactile spring ([`crate::motion::tactile_press`]).

use std::rc::Rc;

use rune::{El, LiveRegion, Spring, SpringPair, Transition, Tx, el, icon, row, text};
pub use rune_kit::CopyButtonState;

use crate::motion;
use crate::theme::{Paint, Tone};

/// Default confirmation window (seconds on `Tx::clock`).
pub const COPY_DURATION: f64 = 1.2;

/// How long the glyph morph takes, in seconds.
pub const MORPH_SECS: f32 = 0.14;

/// The checkmark settles in without overshoot; the copy glyph leaves a little faster.
const TICK_IN: Spring = Spring::new(MORPH_SECS, 0.0);
const TICK_OUT: Spring = Spring::new(0.10, 0.0);

/// The glyph and the square it centres in.
const GLYPH: f32 = 14.0;
const GLYPH_SLOT: f32 = 16.0;
/// An inline button's height: beside an 11-point caption, inside its line's rhythm.
const COMPACT_H: f32 = 22.0;
// Still a comfortable pointer target.
const _: () = assert!(COMPACT_H >= 20.0);
/// A labelled button's text inset from its trailing edge. Its hover fill reaches this far past
/// the label, so a caller that wants the label (not the fill) to end on a rail bleeds the button
/// out by it: `.mr(-LABEL_TRAIL)`.
pub const LABEL_TRAIL: f32 = 8.0;
/// A labelled button's glyph-to-label gap.
const LABEL_GAP: f32 = 5.0;
/// Opacity of a button that can't be pressed now.
const DISABLED_ALPHA: f32 = 0.45;

/// How the copy glyph and the checkmark trade places: a small grow-in without overshoot, or an
/// instant swap under Reduce Motion (no scale, no fade).
pub(crate) fn morph(p: Paint) -> Transition {
    if p.reduced_motion {
        return Transition::none();
    }
    Transition::scale(0.6).springs(SpringPair::new(TICK_IN, TICK_OUT))
}

type CopyAccess<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState>;
type CopyCallback<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// A copy button's box: its height, and its insets before the glyph and after the label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CopyGeometry {
    pub height: f32,
    /// Icon-only buttons are square: `width == Some(height)`.
    pub width: Option<f32>,
    pub lead: f32,
    pub trail: f32,
    pub gap: f32,
}

impl CopyGeometry {
    /// The glyph sits concentric in its end: equal clearance above, below and before it, so a
    /// labelled button's lead inset is its vertical inset.
    pub(crate) fn new(row_h_compact: f32, compact: bool, labelled: bool) -> Self {
        let height = if compact { COMPACT_H } else { row_h_compact };
        let inset = ((height - GLYPH_SLOT) / 2.0).max(0.0);
        if labelled {
            Self { height, width: None, lead: inset, trail: LABEL_TRAIL, gap: LABEL_GAP }
        } else {
            Self { height, width: Some(height), lead: 0.0, trail: 0.0, gap: 0.0 }
        }
    }
}

/// A copy button (icon-only by default, or labelled) that copies `value` via [`Tx::copy`],
/// announces politely, and morphs its glyph into a green checkmark for [`COPY_DURATION`].
pub struct CopyButton<S> {
    key: String,
    value: String,
    state: CopyButtonState,
    access: CopyAccess<S>,
    label: String,
    copied_label: String,
    show_label: bool,
    compact: bool,
    disabled: bool,
    duration: f64,
    on_copy: Option<CopyCallback<S>>,
}

impl<S: 'static> CopyButton<S> {
    pub fn new(
        key: impl Into<String>,
        value: impl Into<String>,
        state: &CopyButtonState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            state: state.clone(),
            access: Rc::new(access),
            label: "Copy".to_owned(),
            copied_label: "Copied".to_owned(),
            show_label: false,
            compact: false,
            disabled: false,
            duration: COPY_DURATION,
            on_copy: None,
        }
    }

    /// The accessible name at rest (and the visible label with [`Self::show_label`]).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// The accessible name, visible label and announcement once copied.
    pub fn copied_label(mut self, label: impl Into<String>) -> Self {
        self.copied_label = label.into();
        self
    }

    /// Shows the resting/copied text label beside the morphing glyph (`false` by default).
    pub fn show_label(mut self, show: bool) -> Self {
        self.show_label = show;
        self
    }

    /// A 22-point button for an inline caption line (a version stamp, a path) rather than a
    /// row's control rail.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Dims the button and stops it taking focus or presses (nothing to copy yet).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn duration(mut self, secs: f64) -> Self {
        if secs.is_finite() && secs >= 0.0 {
            self.duration = secs;
        }
        self
    }

    /// Optional callback invoked after copying (for example to push a confirmation toast).
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    pub fn build(self, p: Paint) -> El {
        let k = p.k;
        let c = &k.c;
        let copied = self.state.is_copied() && !self.disabled;
        let active_label = if copied { self.copied_label.clone() } else { self.label.clone() };
        let g = CopyGeometry::new(p.m.row_h_compact, self.compact, self.show_label);

        let glyph = if copied {
            icon(k.glyph.check, GLYPH).key("glyph-check").color(p.tone_mark(Tone::Success))
        } else {
            icon(k.glyph.copy, GLYPH).key("glyph-copy").color(c.icon_muted)
        };
        let slot = el()
            .key("glyph-slot")
            .size(GLYPH_SLOT, GLYPH_SLOT)
            .center()
            .child(glyph.transition(morph(p)))
            .a11y_hidden();

        let mut btn = row()
            .key(self.key)
            .role("button")
            .label(active_label.clone())
            .h(g.height)
            .gap(g.gap)
            .center()
            .radius(p.m.radii.sm)
            .continuous_corners()
            .child(slot);
        btn = match g.width {
            Some(w) => btn.w(w),
            None => btn.pl(g.lead).pr(g.trail),
        };
        if self.show_label {
            btn = btn.child(
                text(active_label)
                    .key("label")
                    .font(p.meta())
                    .color(if copied { p.success() } else { p.muted() })
                    .a11y_hidden(),
            );
        }

        if self.disabled {
            return btn.disabled(true).opacity(DISABLED_ALPHA);
        }

        let access = self.access;
        let payload = self.value;
        let duration = self.duration;
        let announce = self.copied_label;
        let on_copy = self.on_copy;
        let btn = btn
            .focusable(true)
            .keyboard_focus_only()
            .focus_ring(2.0, 0.0, c.border_focus)
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                tx.copy(payload.clone());
                access(s).trigger_tx(duration, tx);
                tx.announce(announce.clone(), LiveRegion::Polite);
                if let Some(ref cb) = on_copy {
                    cb(s, tx);
                }
            });
        k.interactive(motion::tactile_press(btn, p))
    }
}

#[cfg(test)]
#[path = "copy_tests.rs"]
mod tests;
