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

/// `fill` composited over an opaque `backdrop` the way the window blends it (in sRGB).
fn glass_over(fill: Color, backdrop: Color) -> Color {
    crate::color::mix_srgb(backdrop, fill.alpha(1.0), fill.a)
}

/// What a level's surface shows over the page it floats on: its own fill, or its glass over
/// the blurred page.
fn ground(level: SurfaceLevel, p: Paint) -> Color {
    glass_over(level.fill(p), p.k.c.bg_base)
}

#[test]
fn every_level_is_lit_from_above_in_both_appearances() {
    for p in paints() {
        for level in SurfaceLevel::ALL {
            let (top, bottom) = level.rim(p);
            let ground = ground(level, p);
            let (t, b) = (seen(top, ground), seen(bottom, ground));
            // A card's whisper rim may run flat; it is never lit from below.
            if level == SurfaceLevel::Card {
                assert!(t >= b, "{level:?} dark={}: top {t} never darker than bottom {b}", p.dark());
            } else {
                assert!(t > b, "{level:?} dark={}: top {t} should read brighter than bottom {b}", p.dark());
            }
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
fn dark_rims_stay_understated_and_firm_up_only_a_little_with_height() {
    let [dark, _] = paints();
    let mut last = 0.0;
    for level in [SurfaceLevel::Card, SurfaceLevel::Panel, SurfaceLevel::Floating, SurfaceLevel::Overlay] {
        let (top, bottom) = level.rim(dark);
        // A quiet line, never a glowing edge: no rim's top passes 15% white, and its bottom
        // stays within a few points of its top so the sides never read as a gradient.
        assert!(top.a <= 0.15, "{level:?} top {}", top.a);
        assert!(top.a - bottom.a <= 0.051, "{level:?} {} → {}", top.a, bottom.a);
        assert!(top.a >= last, "{level:?}: a higher surface's rim is never quieter");
        last = top.a;
    }
}

#[test]
fn floating_and_overlay_rise_off_the_page_in_dark() {
    let [dark, light] = paints();
    for level in [SurfaceLevel::Floating, SurfaceLevel::Overlay] {
        assert!(lightness(ground(level, dark)) > lightness(SurfaceLevel::Panel.fill(dark)), "{level:?}");
        // In light the glass is paper: only its rim and shadow say how high it sits.
        assert!(lightness(ground(level, light)) >= lightness(SurfaceLevel::Panel.fill(light)) - 0.01, "{level:?}");
    }
}

#[test]
fn a_card_sits_gently_lifted_off_the_panel_in_both_appearances() {
    let [dark, light] = paints();
    assert_eq!(SurfaceLevel::Card.fill(dark).hex(), "#1b1b1dff");
    assert_eq!(SurfaceLevel::Card.fill(light).hex(), "#f7f7f8ff");
    // In dark the capsule lifts toward the light; in light it is a pale tray on the white page.
    let (card, panel) = (SurfaceLevel::Card.fill(dark), SurfaceLevel::Panel.fill(dark));
    assert!(lightness(card) > lightness(panel), "dark card {card:?} over panel {panel:?}");
    let (card, panel) = (SurfaceLevel::Card.fill(light), SurfaceLevel::Panel.fill(light));
    assert!(lightness(card) < lightness(panel), "light card {card:?} on panel {panel:?}");
    for p in paints() {
        let (card, panel) = (SurfaceLevel::Card.fill(p), SurfaceLevel::Panel.fill(p));
        // A soft step the eye finds, never a slab: well under the overlay's lift.
        let lift = crate::color::delta_e(card, panel);
        assert!((0.005..0.03).contains(&lift), "dark {}: a card stands {lift:.3} off the panel", p.dark());
        // No drop shadow fringes the capsule, and its whisper rim stays a hair.
        assert!(SurfaceLevel::Card.drops(p).is_empty(), "dark {}: a card casts no shadow", p.dark());
        let (top, bottom) = SurfaceLevel::Card.rim(p);
        assert!(top.a <= 0.08 && bottom.a <= 0.08, "dark {}: rim {} / {}", p.dark(), top.a, bottom.a);
        // The overlay still sits above the panel: a longer fall and a firmer rim (in light its
        // paper matches the page, so only those say how high it sits).
        let reach = |level: SurfaceLevel| level.drops(p).iter().map(|d| d.0 + d.1).fold(0.0, f32::max);
        assert!(reach(SurfaceLevel::Overlay) > reach(SurfaceLevel::Panel), "dark {}", p.dark());
        assert!(SurfaceLevel::Overlay.rim(p).1.a > SurfaceLevel::Card.rim(p).1.a, "dark {}", p.dark());
    }
}

#[test]
fn a_dark_overlay_plainly_floats_above_the_panel_behind_it() {
    let [dark, _] = paints();
    let panel = dark.k.c.bg_base;
    let (overlay, floating) = (ground(SurfaceLevel::Overlay, dark), ground(SurfaceLevel::Floating, dark));
    // The highest surface is the lightest ground in a dark window.
    assert!(lightness(overlay) > lightness(floating), "overlay {overlay:?} floating {floating:?}");
    // A calm step off the panel, clearly lifted but never a bright slab.
    let lift = crate::color::delta_e(overlay, panel);
    assert!((0.02..0.06).contains(&lift), "a modal stands {lift:.3} off the panel");
    assert_eq!(SurfaceLevel::Overlay.fill(dark).alpha(1.0).hex(), "#1d1d1fff");
}

#[test]
fn only_floating_and_overlay_surfaces_are_frosted_glass() {
    for p in paints() {
        for level in [SurfaceLevel::Panel, SurfaceLevel::Card] {
            assert_eq!(level.backdrop_blur(), None, "{level:?}");
            assert_eq!(level.fill(p).a, 1.0, "{level:?} stays opaque");
        }
        let (floating, overlay) = (SurfaceLevel::Floating, SurfaceLevel::Overlay);
        let (Some(near), Some(high)) = (floating.backdrop_blur(), overlay.backdrop_blur()) else {
            panic!("the glass levels blur what is behind them");
        };
        // A soft blur near the pointer; a tighter one under the overlay, whose dense tint carries
        // it, so a bright shape behind never spreads into a smudge under its rows.
        assert!((16.0..=20.0).contains(&near), "floating blur {near}");
        assert!((10.0..=16.0).contains(&high) && high < near, "overlay blur {high}");
        // Dense enough to read as a surface, open enough for the window's colour to breathe.
        for level in [floating, overlay] {
            let a = level.fill(p).a;
            assert!((0.90..=0.98).contains(&a), "{level:?} dark={}: alpha {a}", p.dark());
        }
        assert!(overlay.fill(p).a > floating.fill(p).a, "an overlay holding a whole task is the denser glass");
    }
}

#[test]
fn words_on_the_glass_keep_their_contrast_over_any_backdrop() {
    use crate::color::wcag;
    for p in paints() {
        let c = &p.k.c;
        // The page itself, and the harshest thing that could sit behind the glass: a blurred
        // field of the opposite extreme.
        let worst = if p.dark() { Color::WHITE } else { Color::BLACK };
        for level in [SurfaceLevel::Floating, SurfaceLevel::Overlay] {
            for backdrop in [c.bg_deep, c.bg_base, c.layer_02, worst] {
                let glass = glass_over(level.fill(p), backdrop);
                let body = wcag(p.text(), glass);
                assert!(body >= 7.0, "{level:?} dark={}: body text {body:.2}:1", p.dark());
            }
            for backdrop in [c.bg_deep, c.bg_base, c.layer_02] {
                let glass = glass_over(level.fill(p), backdrop);
                let quiet = wcag(p.muted(), glass);
                assert!(quiet >= 4.5, "{level:?} dark={}: muted text {quiet:.2}:1", p.dark());
            }
        }
    }
}

#[test]
fn a_bright_heading_or_focus_ring_behind_the_overlay_leaves_no_blotch() {
    use crate::color::delta_e;
    // The page behind ⌘K: its background, a white heading and a blue focus ring. Through the
    // overlay's glass, each may tint it no more than a hair apart from the plain page.
    for p in paints() {
        let c = &p.k.c;
        let calm = glass_over(SurfaceLevel::Overlay.fill(p), c.bg_base);
        for bright in [c.text_base, c.border_focus, Color::WHITE, Color::BLACK] {
            let smudge = glass_over(SurfaceLevel::Overlay.fill(p), bright);
            let seen = delta_e(calm, smudge);
            assert!(seen < 0.035, "dark={}: {bright:?} shows through as {seen:.3}", p.dark());
        }
    }
}

#[test]
fn the_header_rule_is_invisible_at_rest_and_whole_once_scrolled() {
    let (from, to) = SCROLL_RULE;
    assert_eq!(scroll_rule_opacity(0.0), 0.0);
    assert_eq!(scroll_rule_opacity(from), 0.0);
    assert_eq!(scroll_rule_opacity(to), 1.0);
    assert_eq!(scroll_rule_opacity(400.0), 1.0);
    // Rubber-banding past the top and nonsense never show it.
    assert_eq!(scroll_rule_opacity(-30.0), 0.0);
    assert_eq!(scroll_rule_opacity(f32::NAN), 0.0);
    let mid = scroll_rule_opacity((from + to) / 2.0);
    assert!((mid - 0.5).abs() < 1e-6, "a straight ramp: {mid}");
    let mut last = 0.0;
    for step in 0..=40 {
        let at = scroll_rule_opacity(step as f32 * 0.5);
        assert!(at >= last, "never steps back while scrolling down");
        last = at;
    }
}

#[derive(Default)]
struct Pane;

fn long_pane(_: &Pane, _: &mut rune::Cx<Pane>) -> rune::El {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let rows = (0..40).map(|at| rune::el().key(format!("row-{at}")).w_full().h(48.0));
    let body = rune::col().key("content").children(rows);
    rune::row()
        .key("root")
        .w_full()
        .h_full()
        .child(crate::settings::SettingsShell::new("General", body).build(p))
        .child(apply(rune::col().key("glass").size(80.0, 40.0), p, SurfaceLevel::Floating, 8.0))
}

#[test]
fn the_header_rule_follows_the_body_scroll_without_a_view_rebuild() {
    let mut rt = rune::Runtime::new(Pane, long_pane, (960.0, 640.0), rune::Env::new(true, 2.0));
    rt.frame(0.0);
    let info = |rt: &rune::Runtime<Pane>, key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key));
    let rule = |rt: &rune::Runtime<Pane>| info(rt, "header-rule").map(|e| e.opacity);
    assert_eq!(rule(&rt), Some(0.0), "at rest the header and body are one sheet");
    let glass = info(&rt, "glass").map(|e| e.backdrop_blur);
    assert_eq!(glass, SurfaceLevel::Floating.backdrop_blur(), "floating surfaces frost what is behind");
    rt.update(|_, tx| tx.scroll_to_y("body", 400.0));
    for at in 1..=30 {
        rt.frame(at as f64 / 60.0);
    }
    assert_eq!(rule(&rt), Some(1.0), "scrolled, the hairline separates the header");

    rt.update(|_, tx| tx.scroll_to_y("body", 0.0));
    for at in 31..=60 {
        rt.frame(at as f64 / 60.0);
    }
    assert_eq!(rule(&rt), Some(0.0), "back at the top it is gone again");
}

#[test]
fn the_settings_shell_builds_at_rest_and_scrolled() {
    for p in paints() {
        for y in [0.0, 10.0, 400.0, f32::NAN] {
            let _ = crate::settings::SettingsShell::new("General", rune::col().key("content")).scroll_y(y).build(p);
        }
        let _ = crate::settings::scroll_body(p, "body", rune::col().key("content"));
    }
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

/// What the window paints for a rim `c` authored for sRGB blending, over `ground`: the sRGB
/// pixel a browser would show, which a linear-light window must reproduce.
fn srgb_pixel(c: Color, ground: Color) -> Color {
    crate::color::mix_srgb(ground, c.alpha(1.0), c.a)
}

/// Linear-light source-over: what a window that blends in linear light paints for `c` on `bg`.
fn linear_over(c: Color, bg: Color) -> Color {
    let m = |f: f32, b: f32| c.a * f + (1.0 - c.a) * b;
    Color { r: m(c.r, bg.r), g: m(c.g, bg.g), b: m(c.b, bg.b), a: 1.0 }
}

/// A paint for a window that blends in sRGB (`true`) or in linear light (`false`), its kit
/// resolved for that mode. Call the surface functions under the same `with_blend`, as a view
/// does.
fn paint_blending(srgb: bool, dark: bool) -> Paint {
    rune::theme::with_blend(srgb, || Paint::new(dark, DensityProfile::Utility, 2.0))
}

fn linear<R>(f: impl FnOnce() -> R) -> R {
    rune::theme::with_blend(false, f)
}

#[test]
fn rims_paint_the_same_edge_whichever_way_the_window_blends() {
    assert!(rune::theme::with_blend(true, rune::theme::blends_srgb), "a window blends in sRGB by default");
    assert!(!linear(rune::theme::blends_srgb));
    for dark in [false, true] {
        let srgb = paint_blending(true, dark);
        let linear_p = paint_blending(false, dark);
        for level in SurfaceLevel::ALL {
            let (a_top, a_bottom) = level.rim(srgb);
            let (l_top, l_bottom) = linear(|| level.rim(linear_p));
            assert!((a_top, a_bottom) != (l_top, l_bottom), "{level:?} dark={dark}: a linear window re-solves the rim");
            let ground = ground(level, srgb);
            for (authored, resolved) in [(a_top, l_top), (a_bottom, l_bottom)] {
                let want = srgb_pixel(authored, ground);
                let got = linear_over(resolved, ground);
                let off = crate::color::delta_e(got, want);
                assert!(off < 0.01, "{level:?} dark={dark}: the linear rim lands {off:.4} off the sRGB pixel");
            }
        }
    }
}

#[test]
fn in_an_srgb_window_the_rims_are_the_alphas_they_were_authored_as() {
    let [dark, light] = paints();
    let (top, bottom) = SurfaceLevel::Overlay.rim(dark);
    assert_eq!((top, bottom), (Color::WHITE.alpha(0.15), Color::WHITE.alpha(0.10)), "sRGB blending is the identity");
    let (top, bottom) = SurfaceLevel::Card.rim(light);
    assert_eq!((top, bottom), (Color::BLACK.alpha(0.08), Color::BLACK.alpha(0.08)));
}

#[test]
fn controls_and_their_shadows_are_blend_correct_too() {
    for dark in [false, true] {
        let srgb = paint_blending(true, dark);
        let linear_p = paint_blending(false, dark);
        let page = srgb.k.c.bg_base;
        for active in [false, true] {
            let authored = control_fill(srgb, active);
            let resolved = linear(|| control_fill(linear_p, active));
            if authored.a < 1.0 {
                assert_ne!(authored, resolved, "dark={dark} active={active}: a wash re-solves");
                let off = crate::color::delta_e(linear_over(resolved, page), srgb_pixel(authored, page));
                assert!(off < 0.01, "dark={dark} active={active}: a control's wash keeps its pixel, {off:.4} off");
            }
        }
        let ground = page;
        let (a_top, a_bottom) = control_rim(srgb);
        let (l_top, l_bottom) = linear(|| control_rim(linear_p));
        assert_ne!((a_top, a_bottom), (l_top, l_bottom));
        for (authored, resolved) in [(a_top, l_top), (a_bottom, l_bottom)] {
            let off = crate::color::delta_e(linear_over(resolved, ground), srgb_pixel(authored, ground));
            assert!(off < 0.01, "a control's rim keeps its pixel: {off:.4}");
        }
        let authored = control_contact(srgb);
        let resolved = linear(|| control_contact(linear_p));
        let off = crate::color::delta_e(linear_over(resolved, page), srgb_pixel(authored, page));
        assert!(off < 0.01, "the contact line keeps its pixel: {off:.4}");
    }
}