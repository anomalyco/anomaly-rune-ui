use rune::{Align, Side, Spring, SpringPair, Transition, Vec2, el};

use super::*;
use crate::theme::{DensityProfile, Paint};

fn paint(reduced: bool) -> Paint {
    Paint::new(true, DensityProfile::Utility, 2.0).with_reduced_motion(reduced)
}

const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];
const ALIGNS: [Align; 3] = [Align::Start, Align::Center, Align::End];

#[test]
fn every_named_pair_is_critically_damped_and_exits_faster() {
    for (name, pair) in [("SWIFT", SWIFT), ("SNAP", SNAP), ("SETTLE", SETTLE), ("DISCLOSURE", DISCLOSURE)] {
        assert_eq!(pair.enter.bounce, 0.0, "{name} enter bounces");
        assert_eq!(pair.exit.bounce, 0.0, "{name} exit bounces");
        let ratio = pair.exit.duration / pair.enter.duration;
        assert!((0.65..=0.80).contains(&ratio), "{name} exit is {ratio} of its entrance");
    }
    // Menus open instantly and close on a fade.
    const { assert!(MENU.exit.duration > MENU.enter.duration * 1000.0) };
    assert_eq!(MENU.enter, Spring::NONE);
    assert_eq!(REDUCED.enter.duration, 0.15);
    assert_eq!(REDUCED.exit.duration, 0.15);
}

#[test]
fn the_tokens_hold_their_documented_durations() {
    let d = |pair: SpringPair| (pair.enter.duration, pair.exit.duration);
    assert_eq!(d(SWIFT), (0.22, 0.15));
    assert_eq!(d(SNAP), (0.22, 0.16));
    assert_eq!(d(SETTLE), (0.30, 0.24));
    assert_eq!(d(DISCLOSURE), (0.20, 0.15));
    assert_eq!(MENU.exit.duration, 0.18);
    assert_eq!((FOLD.duration, FOLD.bounce), (0.24, 0.0));
}

#[test]
fn anchors_face_the_trigger_for_every_side_and_alignment() {
    let cases = [
        (Side::Bottom, Align::Start, (0.12, 0.0)),
        (Side::Bottom, Align::Center, (0.5, 0.0)),
        (Side::Bottom, Align::End, (0.88, 0.0)),
        (Side::Top, Align::Start, (0.12, 1.0)),
        (Side::Top, Align::Center, (0.5, 1.0)),
        (Side::Top, Align::End, (0.88, 1.0)),
        (Side::Right, Align::Start, (0.0, 0.12)),
        (Side::Right, Align::Center, (0.0, 0.5)),
        (Side::Right, Align::End, (0.0, 0.88)),
        (Side::Left, Align::Start, (1.0, 0.12)),
        (Side::Left, Align::Center, (1.0, 0.5)),
        (Side::Left, Align::End, (1.0, 0.88)),
    ];
    for (side, align, (x, y)) in cases {
        let a = anchor_for(side, align);
        assert!((a.x - x).abs() < 1e-6 && (a.y - y).abs() < 1e-6, "{side:?} {align:?}: {a:?}");
    }
}

#[test]
fn popovers_start_four_points_back_toward_their_trigger() {
    assert_eq!(popover_offset(Side::Bottom), Vec2::new(0.0, -4.0));
    assert_eq!(popover_offset(Side::Top), Vec2::new(0.0, 4.0));
    assert_eq!(popover_offset(Side::Left), Vec2::new(4.0, 0.0));
    assert_eq!(popover_offset(Side::Right), Vec2::new(-4.0, 0.0));
}

#[test]
fn a_popover_grows_from_its_trigger_on_snap() {
    for side in SIDES {
        for align in ALIGNS {
            let t = popover(paint(false), side, align);
            assert_eq!(t.springs, SNAP);
            assert_eq!(t.insertion.scale, ENTER_SCALE);
            assert_eq!(t.insertion.opacity, 0.0);
            assert_eq!(t.insertion.anchor, anchor_for(side, align));
            assert_eq!(t.insertion.offset, popover_offset(side));
            assert_eq!(t.removal, t.insertion, "it shrinks back into the trigger");
        }
    }
}

#[test]
fn modal_scrim_and_panel_share_one_spring() {
    let (scrim, panel) = (modal_scrim(paint(false)), modal_panel(paint(false)));
    assert_eq!(scrim.springs, SWIFT);
    assert_eq!(panel.springs, scrim.springs);
    assert_eq!(panel.insertion.scale, ENTER_SCALE);
    assert_eq!(panel.insertion.anchor, Vec2::new(0.5, 0.5));
    assert_eq!(panel.insertion.offset, Vec2::new(0.0, MODAL_RISE), "it rises into place");
    assert_eq!(panel.insertion.opacity, 0.0);
    assert_eq!(panel.removal, panel.insertion, "and sinks back the way it came");
    assert!(scrim.insertion.is_opacity_only());
    // The sheet leaves about a third quicker than it arrives.
    const { assert!(SWIFT.exit.duration < SWIFT.enter.duration * 0.70) };
}

#[test]
fn menus_open_instantly_and_shrink_toward_the_trigger_on_close() {
    let t = menu(paint(false), Side::Bottom, Align::Start);
    assert!(t.insertion.shows_nothing());
    assert_eq!(t.springs.enter, Spring::NONE);
    assert_eq!(t.springs.exit, MENU.exit);
    assert_eq!(t.removal.scale, ENTER_SCALE);
    assert_eq!(t.removal.opacity, 0.0);
    assert_eq!(t.removal.anchor, anchor_for(Side::Bottom, Align::Start));
}

#[test]
fn reduce_motion_drops_scale_and_travel_for_a_plain_fade() {
    let reduced = paint(true);
    let fades = [
        modal_scrim(reduced),
        modal_panel(reduced),
        popover(reduced, Side::Bottom, Align::End),
        popover(reduced, Side::Left, Align::Center),
    ];
    for t in fades {
        assert!(t.insertion.is_opacity_only(), "{t:?}");
        assert!(t.removal.is_opacity_only(), "{t:?}");
        assert_eq!(t.springs, REDUCED);
    }
    let m = menu(reduced, Side::Top, Align::End);
    assert!(m.insertion.shows_nothing());
    assert!(m.removal.is_opacity_only());
    assert_eq!(m.springs.exit, REDUCED.exit);
}

#[test]
fn the_shortcut_overlay_has_no_motion() {
    let t = shortcut_overlay();
    assert_eq!(t, Transition::none());
    assert_eq!(t.springs, SpringPair::NONE);
    assert!(t.springs.enter.duration < 1e-3 && t.springs.exit.duration < 1e-3);
    assert!(t.insertion.shows_nothing() && t.removal.shows_nothing());
}
#[test]
fn a_sliding_selection_leads_with_its_front_edge() {
    const { assert!(LEAD.duration < TRAIL.duration) };
    assert_eq!((LEAD.duration, TRAIL.duration), (0.11, 0.28));
    let ratio = TRAIL.duration / LEAD.duration;
    assert!(ratio >= 2.5, "the stretch reads at a glance: the trail takes {ratio:.2}× the lead");
    assert_eq!(LEAD.bounce, 0.0, "the front edge never overshoots its target");
    assert_eq!(TRAIL.bounce, 0.0, "the back edge gathers in without a wobble");
}

#[test]
fn a_press_sinks_three_percent_and_springs_back_without_overshoot() {
    assert_eq!(PRESS_SCALE, 0.97);
    assert_eq!((POP_PRESS.enter.duration, POP_PRESS.exit.duration), (0.14, 0.22));
    assert_eq!((POP_PRESS.enter.bounce, POP_PRESS.exit.bounce), (0.0, 0.0));
    // The press answers before the release settles.
    const { assert!(POP_PRESS.enter.duration < POP_PRESS.exit.duration) };
}

#[test]
fn tactile_press_sets_the_pop_curves_and_stays_off_under_reduce_motion() {
    let pressed = tactile_press(el().key("tile"), paint(false));
    let (down, up) = pressed.press_motion_curves().expect("the press carries its own curves");
    assert_eq!((down, up), (POP_PRESS.enter.into(), POP_PRESS.exit.into()));

    let still = tactile_press(el().key("tile"), paint(true));
    assert_eq!(still.press_motion_curves(), None, "Reduce Motion leaves the control as it was");
}
