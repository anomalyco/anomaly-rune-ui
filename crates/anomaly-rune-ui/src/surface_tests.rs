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
#[test]
fn a_control_field_lights_a_step_while_active_and_keeps_its_contact_line() {
    for p in paints() {
        let (rest, lit) = (control_fill(p, false), control_fill(p, true));
        assert_ne!(rest, lit, "dark: {}", p.dark());
        let seen = |c: Color| lightness(rune_kit::over(c, p.k.c.bg_base));
        // Lit reads as nearer the light: brighter in dark, a hover wash over paper in light.
        if p.dark() {
            assert!(seen(lit) > seen(rest));
        } else {
            assert!(seen(lit) < seen(rest));
            assert_eq!(rest, p.k.c.bg_base, "at rest a light field is paper");
        }
        // The lift is a step, never a fill that competes with the content around it.
        assert!((seen(lit) - seen(rest)).abs() < 0.06, "dark: {}", p.dark());
        let contact = control_contact(p);
        assert!(contact.a > 0.0 && contact.a <= 0.3);
    }
}

#[test]
fn a_control_rim_is_lit_from_above_and_quieter_than_a_floating_surface() {
    for p in paints() {
        // The field's own wash is translucent: what the rim sits on is that wash over the card.
        let ground = rune_kit::over(control_fill(p, false), p.k.c.bg_base);
        let (top, bottom) = control_rim(p);
        assert!(seen(top, ground) > seen(bottom, ground), "dark: {}", p.dark());
        let (floating_top, _) = SurfaceLevel::Floating.rim(p);
        assert!(top.a <= floating_top.a + 0.021, "a field's rim never outshines a popover's");
    }
}

#[test]
fn control_field_and_mini_caps_build_in_both_appearances() {
    for p in paints() {
        for active in [false, true] {
            let _ = control_field(rune::row().key("field"), p, p.m.radii.md, active);
        }
        for h in [16.0, 18.0, 20.0] {
            let _ = mini_caps(p, "keys", &["⌘", "k"], h);
        }
        let none: [&str; 0] = [];
        let _ = mini_caps(p, "keys", &none, 18.0);
        assert!(tint(p, 0.07, 0.045).a > 0.0);
    }
}