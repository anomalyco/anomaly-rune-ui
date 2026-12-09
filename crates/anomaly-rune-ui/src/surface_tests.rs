use rune::Color;

use super::*;
use crate::color::lightness;
use crate::theme::{DensityProfile, Paint};

fn paints() -> [Paint; 2] {
    [Paint::new(true, DensityProfile::Utility, 2.0), Paint::new(false, DensityProfile::Utility, 2.0)]
}

/// The rim's visible brightness over `ground`: what the eye compares along the edge.
fn seen(rim: Color, ground: Color) -> f32 {
    lightness(rune_kit::over(rim, ground))
}

#[test]
fn every_level_is_lit_from_above_in_both_appearances() {
    for p in paints() {
        for level in SurfaceLevel::ALL {
            let (top, bottom) = level.rim(p);
            let ground = level.fill(p);
            let (t, b) = (seen(top, ground), seen(bottom, ground));
            assert!(t > b, "{level:?} dark={}: top {t} should read brighter than bottom {b}", p.dark());
        }
    }
}

#[test]
fn higher_surfaces_cast_longer_shadows() {
    for p in paints() {
        let reach = |level: SurfaceLevel| level.drops(p).iter().map(|d| d.0 + d.1).fold(0.0, f32::max);
        assert!(reach(SurfaceLevel::Card) < reach(SurfaceLevel::Floating));
        assert!(reach(SurfaceLevel::Floating) < reach(SurfaceLevel::Overlay));
    }
}

#[test]
fn the_catch_light_is_dark_only_and_stays_subtle() {
    let [dark, light] = paints();
    for level in SurfaceLevel::ALL {
        assert!(level.catch_light(light).is_none());
        if let Some(glint) = level.catch_light(dark) {
            assert!(glint.inset && glint.y == 0.5 && glint.color.a <= 0.08);
        }
    }
    assert!(SurfaceLevel::Panel.catch_light(dark).is_some());
}

#[test]
fn floating_and_overlay_rise_off_the_page_in_dark() {
    let [dark, light] = paints();
    assert!(lightness(SurfaceLevel::Floating.fill(dark)) > lightness(SurfaceLevel::Card.fill(dark)));
    assert_eq!(SurfaceLevel::Overlay.fill(light), SurfaceLevel::Card.fill(light));
}

#[test]
fn callout_rims_keep_their_hue_and_take_the_light_on_top() {
    for p in paints() {
        for tone in [crate::Tone::Accent, crate::Tone::Success, crate::Tone::Warning, crate::Tone::Danger] {
            let Some(state) = p.state(tone) else { continue };
            let (top, bottom) = callout_rim(p, state.border);
            assert!(lightness(top) > lightness(state.border) && lightness(state.border) > lightness(bottom));
            assert!(crate::color::delta_e(top, state.border) < 0.12, "{tone:?} rim stays in its family");
        }
    }
}

#[test]
fn apply_builds_every_level() {
    for p in paints() {
        for level in SurfaceLevel::ALL {
            let _ = apply(rune::col().key("s"), p, level, p.m.radii.lg);
        }
    }
}