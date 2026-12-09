//! One motion grammar for every overlay and control: critically damped springs (no bounce,
//! nothing overshoots), exits a fifth to a third quicker than entrances, and surfaces that
//! grow out of whatever opened them.
//!
//! - **Asymmetric springs.** An entrance has to be seen; an exit only has to get out of the
//!   way, so every [`SpringPair`] here leaves faster than it arrives.
//! - **Origin-aware.** A popover scales about the corner that faces its trigger
//!   ([`anchor_for`]) and glides a few points away from it ([`popover_offset`]), so it reads as
//!   coming out of the control and shrinks back into it. Springs retarget mid-flight, so a quick
//!   reopen reverses smoothly instead of restarting.
//! - **Frequency-aware.** A context menu opens in the frame it is asked for; a shortcut overlay
//!   (⌘K) has no motion at all.
//! - **Reduce Motion.** Every constructor drops scale and travel for a crisp opacity-only fade
//!   ([`REDUCED`]) when [`Paint::reduced_motion`] is set.
//! - **Tactile.** A pressed control sinks to [`PRESS_SCALE`] at once and springs back without
//!   overshoot ([`POP_PRESS`], [`tactile_press`]); a sliding selection's leading edge runs ahead
//!   of its trailing one ([`LEAD`], [`TRAIL`]), so it stretches as it travels and settles whole.

use rune::{Align, Effect, El, Side, Spring, SpringPair, Transition, Vec2};

use crate::theme::Paint;

/// Dialogs and modals, switch thumbs, a picker's chevron: `0.22s` in, `0.15s` out, so a sheet
/// leaves about a third quicker than it arrives.
pub const SWIFT: SpringPair = SpringPair::new(Spring::new(0.22, 0.0), Spring::new(0.15, 0.0));
/// Pointer-opened popovers, pickers and dropdowns: `0.22s` in, `0.16s` out.
pub const SNAP: SpringPair = SpringPair::new(Spring::new(0.22, 0.0), Spring::new(0.16, 0.0));
/// High-frequency context menus: open in the frame asked for, leave on a crisp `0.18s` fade.
pub const MENU: SpringPair = SpringPair::new(Spring::NONE, Spring::new(0.18, 0.0));
/// Larger travel (the sidebar's glide, toasts): `0.30s` in, `0.24s` out.
pub const SETTLE: SpringPair = SpringPair::new(Spring::new(0.30, 0.0), Spring::new(0.24, 0.0));
/// Feathered folds inside cards: `0.20s` open, `0.15s` shut.
pub const DISCLOSURE: SpringPair = SpringPair::new(Spring::new(0.20, 0.0), Spring::new(0.15, 0.0));
/// Reflow inside an overlay (a field's error folding open, the sheet around it growing): `0.24s`
/// both ways, one spring, so a change that reverses mid-fold keeps its velocity and never jolts.
pub const FOLD: Spring = Spring::new(0.24, 0.0);
/// Reduce Motion: an opacity-only `0.15s` fade both ways.
pub const REDUCED: SpringPair = SpringPair::new(Spring::new(0.15, 0.0), Spring::new(0.15, 0.0));

/// How much an entering surface is scaled down when it starts: just enough to read as growing.
pub const ENTER_SCALE: f32 = 0.96;
/// How far a modal rises as it arrives: it starts this many points low and settles into place.
pub const MODAL_RISE: f32 = 6.0;
/// How far a popover glides out of its trigger.
pub const POPOVER_TRAVEL: f32 = 4.0;
/// Where along a side a start- or end-aligned popover grows from: close to the corner, not on
/// it, so the scale reads as coming out of the trigger's body rather than its outer corner.
const CORNER: f32 = 0.12;

/// How far a pressed control sinks: enough to feel under the finger, never enough to read as a
/// resize.
pub const PRESS_SCALE: f32 = 0.97;
/// A pressed control goes down in `0.14s` and springs back over `0.22s`, both critically damped.
/// Unlike an overlay, the release is the slower half: the press answers the finger at once, and
/// the return is the part the eye follows.
pub const POP_PRESS: SpringPair = SpringPair::new(Spring::new(0.14, 0.0), Spring::new(0.22, 0.0));
/// A sliding selection's leading edge (the one facing where it travels): `0.11s`, so it snaps
/// ahead toward the pick.
pub const LEAD: Spring = Spring::new(0.11, 0.0);
/// A sliding selection's trailing edge: `0.28s`, two and a half times the lead, so the shape
/// visibly stretches toward its target and gathers in behind itself, like a drop of liquid
/// crossing a groove, without a bounce at either end.
pub const TRAIL: Spring = Spring::new(0.28, 0.0);

/// Gives a pressable `el` the tactile press: it sinks to [`PRESS_SCALE`] on [`POP_PRESS`] while
/// held. Paint-only (layout and hit testing keep the resting size), and left off entirely under
/// Reduce Motion.
pub fn tactile_press(el: El, p: Paint) -> El {
    if p.reduced_motion {
        return el;
    }
    el.press_scale(PRESS_SCALE).press_motion(POP_PRESS.enter, POP_PRESS.exit)
}

/// The Reduce Motion form of every transition here: a plain fade.
fn reduced() -> Transition {
    Transition::opacity().springs(REDUCED)
}

/// A modal's scrim: a fade on [`SWIFT`], in step with [`modal_panel`].
pub fn modal_scrim(p: Paint) -> Transition {
    if p.reduced_motion {
        return reduced();
    }
    Transition::opacity().springs(SWIFT)
}

/// A modal's sheet: it grows from `0.96` about its centre while rising [`MODAL_RISE`] points into
/// place, fading in on the same springs as [`modal_scrim`] so backdrop and sheet breathe as one
/// surface; it leaves the same way, quicker, sinking back as it goes.
pub fn modal_panel(p: Paint) -> Transition {
    if p.reduced_motion {
        return reduced();
    }
    Transition::scale_anchor(ENTER_SCALE, Vec2::new(0.5, 0.5))
        .combined(Transition::offset(0.0, MODAL_RISE))
        .springs(SWIFT)
}

/// The transform origin of a surface placed on `side` of its trigger and aligned `align` along
/// that side, in units of the surface's own size: the point that faces the trigger.
///
/// Below a trigger the surface grows down from its top edge (`y = 0`), above it up from its
/// bottom edge (`y = 1`); beside it, out from the edge nearest the trigger. Along the side, a
/// start-aligned surface grows from near its start corner, a centred one from its middle.
pub fn anchor_for(side: Side, align: Align) -> Vec2 {
    let along = match align {
        Align::Start => CORNER,
        Align::Center => 0.5,
        Align::End => 1.0 - CORNER,
    };
    match side {
        Side::Bottom => Vec2::new(along, 0.0),
        Side::Top => Vec2::new(along, 1.0),
        Side::Right => Vec2::new(0.0, along),
        Side::Left => Vec2::new(1.0, along),
    }
}

/// Where a popover on `side` of its trigger starts: [`POPOVER_TRAVEL`] points back toward the
/// trigger, so it emerges away from it.
pub fn popover_offset(side: Side) -> Vec2 {
    match side {
        Side::Bottom => Vec2::new(0.0, -POPOVER_TRAVEL),
        Side::Top => Vec2::new(0.0, POPOVER_TRAVEL),
        Side::Left => Vec2::new(POPOVER_TRAVEL, 0.0),
        Side::Right => Vec2::new(-POPOVER_TRAVEL, 0.0),
    }
}

/// A pointer-opened popover, picker or dropdown: grows from `0.96` about the corner facing its
/// trigger, glides out [`POPOVER_TRAVEL`] points and fades in on [`SNAP`]; leaves the same way,
/// quicker, back into the trigger.
pub fn popover(p: Paint, side: Side, align: Align) -> Transition {
    if p.reduced_motion {
        return reduced();
    }
    let travel = popover_offset(side);
    Transition::scale_anchor(ENTER_SCALE, anchor_for(side, align))
        .combined(Transition::offset(travel.x, travel.y))
        .springs(SNAP)
}

/// A context menu: whole in the frame it opens, then a crisp shrink-and-fade toward its
/// trigger on close ([`MENU`]).
pub fn menu(p: Paint, side: Side, align: Align) -> Transition {
    let removal = if p.reduced_motion {
        Effect::opacity(0.0)
    } else {
        Effect { scale: ENTER_SCALE, anchor: anchor_for(side, align), ..Effect::opacity(0.0) }
    };
    let exit = if p.reduced_motion { REDUCED.exit } else { MENU.exit };
    Transition {
        insertion: Effect::IDENTITY,
        removal,
        springs: SpringPair::new(Spring::NONE, exit),
        ..Transition::identity()
    }
}

/// A keyboard-summoned overlay (⌘K): no motion either way, so typing never waits on a fade.
pub fn shortcut_overlay() -> Transition {
    Transition::none()
}

#[cfg(test)]
#[path = "motion_tests.rs"]
mod tests;