//! A segmented control whose selection moves like a bead of liquid metal: a raised pill in a
//! recessed groove that stretches toward the segment you pick and gathers in behind itself.
//!
//! - **One light.** The groove is cut into the card (shadowed along its top inner edge, a
//!   catch of light along its bottom); the pill sits proud of it with the same top-lit rim and
//!   contact shadow as every control ([`crate::surface`]), on a corner concentric with the
//!   groove's.
//! - **Liquid travel.** The pill shares its segment's grid cell, so layout places it exactly
//!   wherever the segment is (equal, label-protecting or content-sized segments alike) and it
//!   never misaligns on the first frame. When it moves, its leading edge springs on
//!   [`motion::LEAD`] and its trailing edge on [`motion::TRAIL`]: it stretches, then settles
//!   whole. Under Reduce Motion it lands at once.
//! - **Pointer glides, keyboard lands.** A click animates; `←` `→` `↑` `↓` `Home` `End`, `Space`
//!   and `Return` pick in the frame they're pressed, the way a native radio group answers keys.
//! - **Accessible.** A WAI-ARIA `radiogroup` of `radio` segments with `aria-checked`, one tab
//!   stop on the checked segment, focus rings only for the keyboard.
//!
//! ```ignore
//! Segmented::new("density", &["Utility", "Vault", "Workspace"], Some(s.profile.index()))
//!     .label("Density")
//!     .width(Some(sidebar_w))
//!     .compact(sidebar_w < 200.0)
//!     .on_pick(|s: &mut App, index, _| s.profile = DensityProfile::from_index(index))
//!     .build(p)
//! ```

use std::rc::Rc;

use rune::{
    Anim, Color, Curve, Direction, Easing, El, GridTrack, Key, KeyEvent, KeyHandler, Mods, Shadow, Spring,
    TextStyle, Tx, TxHandler, el, row, text,
};
use rune_headless::{Segmented as RadioSegments, SegmentedItem};

use crate::motion;
use crate::surface::{self, RIM};
use crate::theme::Paint;

/// Between the groove's edge and the pill: the pill's corner is the groove's less this.
pub const INSET: f32 = 2.0;
/// A segment's side padding in a [`Segmented::compact`] control: every density's label still
/// reads whole in a sidebar dragged down to its narrowest, in every profile.
pub const COMPACT_PX: f32 = 3.0;
/// How long an unselected label takes to dim again after the pointer leaves it.
const HOVER_OUT: f32 = 0.10;
/// The dark pill's white fill and its top catch-light: lit enough that the pill, and the
/// stretch as it travels, read at a glance against the recessed groove.
pub(crate) const PILL_DARK: f32 = 0.14;
pub(crate) const PILL_GLINT_DARK: f32 = 0.09;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Width {
    /// Each segment exactly as wide as its label needs.
    Fit,
    /// A fixed width in points, shared equally while every label fits its share.
    Points(f32),
    /// The parent's width, shared equally.
    Fill,
}

type PressWire = Box<dyn Fn(usize) -> TxHandler>;
type KeyWire = Box<dyn Fn(Nav) -> KeyHandler>;

/// The caller's pick, wired once for presses and once for keys.
struct Pick {
    press: PressWire,
    keys: KeyWire,
}

/// What a key handler needs to know about the control: its segments' keys and selection.
#[derive(Clone)]
struct Nav {
    keys: Rc<[String]>,
    selected: Option<usize>,
}

impl Nav {
    /// The segment a key picks, from the focused segment (or the selection), or `None` to let
    /// the key pass on.
    fn target(&self, ev: &KeyEvent, tx: &Tx) -> Option<usize> {
        let focused = tx.focused().and_then(|k| self.keys.iter().position(|key| key == k));
        step(focused.or(self.selected), self.keys.len(), ev, tx.key_direction())
    }

    /// Lands `index` this frame: focus follows the pick, as in a native radio group.
    fn land(&self, index: usize, tx: &mut Tx) {
        tx.instant();
        if let Some(key) = self.keys.get(index) {
            tx.focus(key.clone(), true);
        }
    }
}

/// The segment a plain key moves a radio group's selection to, from `from` among `count`:
/// `→`/`↓` the next and `←`/`↑` the previous (wrapping, mirrored for `←`/`→` right to left),
/// `Home` the first, `End` the last, `Space`/`Return` the one it's on. `None` for any other key,
/// a key with a modifier (a window shortcut), or an empty control.
pub fn step(from: Option<usize>, count: usize, ev: &KeyEvent, dir: Direction) -> Option<usize> {
    if count == 0 || ev.mods != Mods::default() {
        return None;
    }
    let at = from.filter(|&i| i < count);
    let next = |i: Option<usize>| i.map_or(0, |i| (i + 1) % count);
    let prev = |i: Option<usize>| i.map_or(count - 1, |i| (i + count - 1) % count);
    let rtl = dir == Direction::Rtl;
    match &ev.key {
        Key::Right if rtl => Some(prev(at)),
        Key::Left if rtl => Some(next(at)),
        Key::Right | Key::Down => Some(next(at)),
        Key::Left | Key::Up => Some(prev(at)),
        Key::Home => Some(0),
        Key::End => Some(count - 1),
        Key::Enter => Some(at.unwrap_or(0)),
        Key::Text(t) if t == " " => Some(at.unwrap_or(0)),
        _ => None,
    }
}

/// A row of mutually exclusive segments over a sliding, stretching selection pill.
pub struct Segmented {
    key: String,
    labels: Vec<String>,
    selected: Option<usize>,
    label: Option<String>,
    width: Width,
    compact: bool,
    pick: Option<Pick>,
}

impl Segmented {
    /// A control keyed `key` with one segment per label; `selected` out of range selects none.
    pub fn new<L: AsRef<str>>(key: impl Into<String>, labels: &[L], selected: Option<usize>) -> Self {
        let labels: Vec<String> = labels.iter().map(|l| l.as_ref().to_owned()).collect();
        let selected = selected.filter(|&i| i < labels.len());
        Self { key: key.into(), labels, selected, label: None, width: Width::Fit, compact: false, pick: None }
    }

    /// The accessible name of the choice the segments make ("Density").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// A fixed width in points, shared equally while every label fits its share (a label that
    /// wouldn't keeps its own width and the rest share what's left); `None` fills the parent.
    /// Without either, each segment is as wide as its label ([`Self::fit`]).
    pub fn width(mut self, width: Option<f32>) -> Self {
        self.width = match width {
            Some(w) if w.is_finite() && w > 0.0 => Width::Points(w),
            Some(_) => self.width,
            None => Width::Fill,
        };
        self
    }

    /// Each segment exactly as wide as its label (the default).
    pub fn fit(mut self) -> Self {
        self.width = Width::Fit;
        self
    }

    /// Tighter side padding ([`COMPACT_PX`]) for a narrow column, such as a sidebar dragged in.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Called with the segment's index when one is picked, by pointer or keyboard. A pointer pick
    /// glides the pill there; a key pick lands it in the same frame.
    pub fn on_pick<S: 'static>(mut self, f: impl Fn(&mut S, usize, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        let press_f = f.clone();
        let press: PressWire = Box::new(move |i| {
            let f = press_f.clone();
            TxHandler::new(move |s: &mut S, tx: &mut Tx| f(s, i, tx))
        });
        let keys: KeyWire = Box::new(move |nav: Nav| {
            let f = f.clone();
            KeyHandler::new(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| match nav.target(ev, tx) {
                Some(i) => {
                    nav.land(i, tx);
                    f(s, i, tx);
                    true
                }
                None => false,
            })
        });
        self.pick = Some(Pick { press, keys });
        self
    }

    /// A segment's side padding.
    fn padding_x(&self, p: Paint) -> f32 {
        if self.compact { COMPACT_PX } else { p.m.segment_px }
    }

    /// The width each segment needs to show its label whole, set in the selected weight so a
    /// pick never moves a boundary.
    pub(crate) fn needs(&self, p: Paint) -> Vec<f32> {
        let (font, pad) = (selected_font(p), 2.0 * self.padding_x(p));
        self.labels.iter().map(|l| rune::text::measure(l, &[], font, None).0.ceil() + pad).collect()
    }

    /// The room a fixed width leaves the segments inside the groove.
    fn room(w: f32) -> f32 {
        (w - 2.0 * INSET).max(0.0)
    }

    /// Whether every label reads whole: always for [`Self::fit`] and a filling control (whose
    /// width layout decides), and at a fixed width when the labels together fit inside it.
    pub fn labels_fit(&self, p: Paint) -> bool {
        match self.width {
            Width::Points(w) => self.needs(p).iter().sum::<f32>() <= Self::room(w) + 0.01,
            Width::Fit | Width::Fill => true,
        }
    }

    /// The grid's columns: content-sized for [`Self::fit`], equal shares for a filling control,
    /// and equal shares that never cut a label for a fixed width that holds them all (equal
    /// shares that cut them when it can't).
    pub(crate) fn tracks(&self, p: Paint) -> Vec<GridTrack> {
        let needs = self.needs(p);
        match self.width {
            Width::Fit => needs.into_iter().map(GridTrack::fixed).collect(),
            Width::Points(_) if self.labels_fit(p) => needs.into_iter().map(|n| GridTrack::new(n, 1.0)).collect(),
            Width::Points(_) | Width::Fill => needs.iter().map(|_| GridTrack::new(0.0, 1.0)).collect(),
        }
    }

    fn segment_key(&self, i: usize) -> String {
        format!("{}-{i}", self.key)
    }

    pub fn build(self, p: Paint) -> El {
        let c = &p.k.c;
        let height = p.m.row_h_compact;
        let inner_h = height - 2.0 * INSET;
        let inner_r = (p.m.radii.md - INSET).max(0.0);
        let pad = self.padding_x(p);

        let mut groove = row().key(self.key.clone()).h(height).padding(INSET).grid_columns(&self.tracks(p));
        groove = match self.width {
            Width::Points(w) => groove.w(w),
            Width::Fill => groove.w_full(),
            Width::Fit => groove,
        };
        groove = recess(groove, p);
        if let Some(sel) = self.selected {
            groove = groove.child(pill(p, inner_h, inner_r).key(format!("{}-pill", self.key)).grid_place(sel, 1, 0, 1));
        }
        let keys: Rc<[String]> = (0..self.labels.len()).map(|i| self.segment_key(i)).collect();
        let nav = Nav { keys: keys.clone(), selected: self.selected };
        groove = match &self.pick {
            Some(pick) => groove.on_key_handler((pick.keys)(nav)),
            // Without a pick, the keys still walk focus along the segments.
            None => groove.on_key_handler(KeyHandler::any(move |ev, tx| match nav.target(ev, tx) {
                Some(i) => {
                    nav.land(i, tx);
                    true
                }
                None => false,
            })),
        };

        let items = self.labels.iter().enumerate().map(|(i, label)| {
            let on = self.selected == Some(i);
            let mut ink = text(label.clone())
                .key("label")
                .font(if on { selected_font(p) } else { p.row_title() })
                .color(if on { c.text_base } else { c.text_muted })
                .truncate()
                .a11y_hidden();
            if !on {
                ink = ink.group_color(c.text_base);
            }
            let seg = row()
                .key(keys[i].clone())
                .grid_place(i, 1, 0, 1)
                .h(inner_h)
                .min_w(0.0)
                .px(pad)
                .center()
                .radius(inner_r)
                .continuous_corners()
                .hover_group()
                .hover_motion(Anim::INSTANT, Curve::tween(HOVER_OUT, Easing::EASE_OUT))
                .keyboard_focus_only()
                .focus_ring(2.0, 0.0, c.border_focus)
                .child(ink);
            let item = SegmentedItem::new(keys[i].clone(), label.clone()).visual(seg);
            match &self.pick {
                Some(pick) => item.on_select_handler((pick.press)(i)),
                None => item,
            }
        });
        let mut group = RadioSegments::new(self.key.clone()).selected_opt(self.selected).container(groove).items(items);
        if let Some(label) = self.label {
            group = group.label(label);
        }
        group.build()
    }
}

/// The selected segment's type: the row title's size, a step heavier.
fn selected_font(p: Paint) -> TextStyle {
    TextStyle { weight: p.strong().weight, ..p.row_title() }
}

/// Cuts `groove` into the card: a recessed well on the md corner, shadowed along its top inner
/// edge and catching the light along its bottom, as a channel under an overhead light does.
fn recess(groove: El, p: Paint) -> El {
    let (fill, top, bottom, shade) = if p.dark() {
        (Color::BLACK.alpha(0.24), Color::BLACK.alpha(0.34), Color::WHITE.alpha(0.07), 0.32)
    } else {
        (Color::BLACK.alpha(0.045), Color::BLACK.alpha(0.09), Color::BLACK.alpha(0.035), 0.07)
    };
    groove
        .radius(p.m.radii.md)
        .continuous_corners()
        .fill(fill)
        .border_gradient(RIM, top, bottom)
        .box_shadow(Shadow { y: 1.0, blur: 2.0, color: Color::BLACK.alpha(shade), inset: true, ..Shadow::default() })
}

/// The selection: raised out of the groove on the control rim, a step lit in dark and paper in
/// light, with a tight contact shadow and a soft lift. Its edges lead and trail as it travels.
fn pill(p: Paint, h: f32, radius: f32) -> El {
    let dark = p.dark();
    let (top, bottom) = surface::control_rim(p);
    let fill = if dark { Color::WHITE.alpha(PILL_DARK) } else { p.k.c.bg_base };
    let (contact, lift) = if dark { (0.36, 0.20) } else { (0.08, 0.06) };
    let mut pill = el()
        .h(h)
        .radius(radius)
        .continuous_corners()
        .fill(fill)
        .border_gradient(RIM, top, bottom)
        .box_shadow(Shadow { y: 2.0, blur: 5.0, color: Color::BLACK.alpha(lift), ..Shadow::default() })
        .box_shadow(Shadow { y: 1.0, blur: 1.5, color: Color::BLACK.alpha(contact), ..Shadow::default() })
        .a11y_hidden();
    if dark {
        pill = pill.box_shadow(Shadow {
            y: 0.5,
            color: Color::WHITE.alpha(PILL_GLINT_DARK),
            inset: true,
            ..Shadow::default()
        });
    }
    if p.reduced_motion { pill.motion(Spring::NONE) } else { pill.motion(motion::LEAD).lead(motion::LEAD, motion::TRAIL) }
}

#[cfg(test)]
#[path = "segmented_tests.rs"]
mod tests;