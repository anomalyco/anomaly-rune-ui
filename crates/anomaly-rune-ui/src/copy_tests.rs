use rune::Tx;

use super::*;
use crate::theme::{DensityProfile, Paint};

struct Host {
    copy: CopyButtonState,
}

fn button(state: &CopyButtonState) -> CopyButton<Host> {
    CopyButton::new("copy", "value", state, |h: &mut Host| &mut h.copy)
}

#[test]
fn copy_button_state_ticks_for_default_duration() {
    let mut state = CopyButtonState::new();
    let mut tx = Tx::default();
    assert!(!state.is_copied());

    state.trigger_tx(COPY_DURATION, &mut tx);
    assert!(state.is_copied());
    assert!(!state.poll(COPY_DURATION - 0.1));
    assert!(state.is_copied());
    assert!(state.poll(COPY_DURATION));
    assert!(!state.is_copied());
}

#[test]
fn icon_only_buttons_are_square_on_every_rail() {
    for profile in DensityProfile::ALL {
        let h = profile.metrics().row_h_compact;
        let g = CopyGeometry::new(h, false, false);
        assert_eq!(g.width, Some(g.height), "{profile:?}");
        assert_eq!(g.height, h);
    }
    let inline = CopyGeometry::new(28.0, true, false);
    assert_eq!((inline.width, inline.height), (Some(COMPACT_H), COMPACT_H));
}

#[test]
fn labelled_glyph_sits_concentric_in_its_end() {
    for profile in DensityProfile::ALL {
        for compact in [false, true] {
            let g = CopyGeometry::new(profile.metrics().row_h_compact, compact, true);
            let vertical = (g.height - GLYPH_SLOT) / 2.0;
            assert_eq!(g.lead, vertical, "{profile:?} compact {compact}");
            assert!(g.trail >= g.lead, "text needs at least the glyph's clearance");
        }
    }
}

#[test]
fn compact_fits_a_caption_line_and_still_takes_a_pointer() {
    for profile in DensityProfile::ALL {
        assert!(COMPACT_H < profile.metrics().row_h_compact);
    }
}

#[test]
fn duration_ignores_nonsense() {
    let state = CopyButtonState::new();
    assert_eq!(button(&state).duration(f64::NAN).duration, COPY_DURATION);
    assert_eq!(button(&state).duration(-1.0).duration, COPY_DURATION);
    assert_eq!(button(&state).duration(2.5).duration, 2.5);
}

#[test]
fn builds_every_state_in_both_appearances() {
    let mut copied = CopyButtonState::new();
    copied.trigger_tx(COPY_DURATION, &mut Tx::default());
    let rest = CopyButtonState::new();
    for dark in [false, true] {
        let p = Paint::new(dark, DensityProfile::Utility, 2.0);
        for state in [&rest, &copied] {
            let _ = button(state).build(p);
            let _ = button(state).compact().build(p);
            let _ = button(state).show_label(true).build(p);
            let _ = button(state).disabled(true).build(p);
        }
    }
}

#[test]
fn the_glyph_grows_in_but_swaps_at_once_under_reduce_motion() {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let full = morph(p);
    assert_eq!(full.insertion.scale, 0.6);
    assert_eq!(full.springs.enter.bounce, 0.0, "the checkmark never overshoots");
    assert!(full.springs.exit.duration < full.springs.enter.duration, "the old glyph leaves first");

    let reduced = morph(p.with_reduced_motion(true));
    assert_eq!(reduced, rune::Transition::none());
    assert_eq!(reduced.insertion.scale, 1.0, "no grow under Reduce Motion");
}

#[test]
fn builds_under_reduce_motion() {
    let mut copied = CopyButtonState::new();
    copied.trigger_tx(COPY_DURATION, &mut Tx::default());
    for dark in [false, true] {
        let p = Paint::new(dark, DensityProfile::Utility, 2.0).with_reduced_motion(true);
        let _ = button(&copied).build(p);
        let _ = button(&copied).compact().show_label(true).build(p);
    }
}

#[test]
fn a_press_sinks_the_button_on_the_pop_springs() {
    let state = CopyButtonState::new();
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let pop = (crate::motion::POP_PRESS.enter.into(), crate::motion::POP_PRESS.exit.into());
    assert_eq!(button(&state).build(p).press_motion_curves(), Some(pop));
    assert_eq!(button(&state).show_label(true).build(p).press_motion_curves(), Some(pop));
    let disabled = button(&state).disabled(true).build(p);
    assert_eq!(disabled.press_motion_curves(), None, "nothing to press");
}

#[test]
fn the_label_trail_is_the_labelled_geometry_callers_bleed_by() {
    for profile in DensityProfile::ALL {
        let g = CopyGeometry::new(profile.metrics().row_h_compact, false, true);
        assert_eq!(g.trail, LABEL_TRAIL, "{profile:?}");
    }
}
