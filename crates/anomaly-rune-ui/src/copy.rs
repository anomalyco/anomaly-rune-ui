//! Copy-to-clipboard button with a `1.2s` spring morph to a success checkmark, built directly
//! on [`rune_kit::CopyButtonState`] (zero duplicated timer machine).

use std::rc::Rc;

use rune::{El, LiveRegion, Spring, SpringPair, Transition, Tx, el, icon, row, text};
pub use rune_kit::CopyButtonState;

use crate::theme::{Paint, Tone};

/// Default confirmation window (seconds on `Tx::clock`).
pub const COPY_DURATION: f64 = 1.2;

/// Tactile spring pop for the checkmark entering, snappy exit for the copy glyph leaving.
const TICK_IN: Spring = Spring::new(0.14, 0.18);
const TICK_OUT: Spring = Spring::new(0.10, 0.0);

type CopyAccess<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState>;
type CopyCallback<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// A compact copy button (icon-only or labeled) that copies `value` via [`Tx::copy`],
/// announces politely, and morphs its glyph into a green checkmark for `1.2s`.
pub struct CopyButton<S> {
    key: String,
    value: String,
    state: CopyButtonState,
    access: CopyAccess<S>,
    label: String,
    copied_label: String,
    show_label: bool,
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
            duration: COPY_DURATION,
            on_copy: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn copied_label(mut self, label: impl Into<String>) -> Self {
        self.copied_label = label.into();
        self
    }

    /// Shows the resting/copied text label beside the morphing glyph (`false` by default).
    pub fn show_label(mut self, show: bool) -> Self {
        self.show_label = show;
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
        let copied = self.state.is_copied();
        let active_label = if copied { self.copied_label.clone() } else { self.label.clone() };
        let morph = Transition::scale(0.6).springs(SpringPair::new(TICK_IN, TICK_OUT));

        let glyph = if copied {
            icon(k.glyph.check, 14.0)
                .key("glyph-check")
                .color(p.tone_mark(Tone::Success))
                .transition(morph)
        } else {
            icon(k.glyph.copy, 14.0)
                .key("glyph-copy")
                .color(c.icon_muted)
                .transition(morph)
        };
        let slot = el().key("glyph-slot").size(16.0, 16.0).center().child(glyph).a11y_hidden();

        let access = self.access;
        let payload = self.value;
        let duration = self.duration;
        let announce = self.copied_label;
        let on_copy = self.on_copy;

        let mut btn = row()
            .key(self.key)
            .role("button")
            .label(active_label.clone())
            .h(p.m.row_h_compact)
            .px(if self.show_label { 8.0 } else { 6.0 })
            .gap(6.0)
            .center()
            .radius(p.m.radii.sm)
            .continuous_corners()
            .focusable(true)
            .focus_ring(2.0, 0.0, c.border_focus)
            .child(slot)
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                tx.copy(payload.clone());
                access(s).trigger_tx(duration, tx);
                tx.announce(announce.clone(), LiveRegion::Polite);
                if let Some(ref cb) = on_copy {
                    cb(s, tx);
                }
            });

        if self.show_label {
            btn = btn.child(
                text(active_label)
                    .key("label")
                    .font(p.meta())
                    .color(if copied { p.success() } else { p.muted() })
                    .a11y_hidden(),
            );
        }

        k.interactive(btn)
    }
}

#[cfg(test)]
#[path = "copy_tests.rs"]
mod tests;
