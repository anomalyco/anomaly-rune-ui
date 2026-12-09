//! A status pill: a short word or count in a semantic tone (`Synced`, `Beta`, `3`, `v2.4.1`).
//!
//! It is a callout in miniature, under the same overhead light: a few percent of the role's
//! signal as its wash, a hairline rim lifted along the top ([`surface::callout_rim`]) and the
//! role's verified ink for its words, so a pill tints the row it sits in rather than shouting
//! over it. Muted and Neutral pills are a quiet translucent neutral on the control rim. An
//! optional dot carries the role's crisper signal, for something live or at a glance.
//!
//! ```ignore
//! StatusPill::new("Synced").tone(Tone::Success).dot(true).build(p)
//! StatusPill::new(unread.to_string()).compact(true).tabular(true).build(p)
//! ```

use rune::{Color, El, TextStyle, el, row, text};

use crate::color::WASH;
use crate::surface;
use crate::theme::{Paint, Tone};

/// A pill's height: regular beside a title, compact for a sidebar count or an inline badge.
pub const PILL_H: f32 = 20.0;
pub const COMPACT_H: f32 = 16.0;
/// The status dot: crisp at a size where colour still reads.
pub const DOT: f32 = 6.0;
/// The words' inset from the pill's ends.
const PX: f32 = 8.0;
const COMPACT_PX: f32 = 5.0;
/// A dot is round and light, so the pill's leading inset gives it this much back.
const DOT_OPTICAL: f32 = 1.0;
const DOT_GAP: f32 = 5.0;
const COMPACT_DOT_GAP: f32 = 4.0;
/// The compact legend: a half step under the tag size, so a count sits inside 16 points.
const COMPACT_SIZE: f32 = 10.5;

const _: () = assert!(COMPACT_H < PILL_H && DOT < COMPACT_H);

/// A pill's materials in one tone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PillColors {
    /// Translucent: it tints whatever ground the pill sits on.
    pub fill: Color,
    /// The rim's `(top, bottom)`: brighter where the light lands.
    pub rim: (Color, Color),
    pub ink: Color,
    pub dot: Color,
}

impl PillColors {
    pub fn of(p: Paint, tone: Tone) -> Self {
        match p.state(tone) {
            Some(state) => Self {
                fill: state.icon.alpha(WASH),
                rim: surface::callout_rim(p, state.border),
                ink: state.fg,
                dot: state.icon,
            },
            None => {
                let (fill, ink) = match tone {
                    Tone::Neutral => (surface::tint(p, 0.06, 0.05), p.text()),
                    _ => (surface::tint(p, 0.045, 0.035), p.muted()),
                };
                Self { fill, rim: surface::control_rim(p), ink, dot: p.tone_mark(tone) }
            }
        }
    }
}

/// A short status word or count. Build it in the view; it sizes to its label.
#[derive(Clone, Debug)]
pub struct StatusPill {
    key: String,
    label: String,
    tone: Tone,
    dot: bool,
    tabular: bool,
    compact: bool,
}

impl StatusPill {
    /// A muted pill reading `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            key: "status-pill".to_owned(),
            label: label.into(),
            tone: Tone::Muted,
            dot: false,
            tabular: false,
            compact: false,
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A leading dot in the role's signal.
    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    /// Tabular figures, for a count that changes in place.
    pub fn tabular(mut self, tabular: bool) -> Self {
        self.tabular = tabular;
        self
    }

    /// The 16-point pill, for sidebar counts and inline version badges.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn build(self, p: Paint) -> El {
        let colors = PillColors::of(p, self.tone);
        let (h, px, gap) =
            if self.compact { (COMPACT_H, COMPACT_PX, COMPACT_DOT_GAP) } else { (PILL_H, PX, DOT_GAP) };
        let font = TextStyle { line_height: 12.0, ..p.tag() };
        let font = if self.compact { TextStyle { size: COMPACT_SIZE, ..font } } else { font };
        let font = if self.tabular { p.tabular(font) } else { font };
        let dot = self.dot.then(|| {
            el().key("dot").size(DOT, DOT).radius(DOT / 2.0).fill(colors.dot).a11y_hidden()
        });
        let (top, bottom) = colors.rim;
        row()
            .key(self.key)
            .h(h)
            // A lone digit sits in a circle, never a sliver.
            .min_w(h)
            .pl(if self.dot { px - DOT_OPTICAL } else { px })
            .pr(px)
            .gap(gap)
            .center()
            .radius(h / 2.0)
            .continuous_corners()
            .fill(colors.fill)
            .border_gradient(surface::RIM, top, bottom)
            .children(dot)
            .child(text(self.label).key("label").font(font).color(colors.ink))
    }
}

#[cfg(test)]
#[path = "status_pill_tests.rs"]
mod tests;