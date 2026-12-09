use rune::{App, AppSpec, Color, Cx, El, Env, Runtime, Tx, col};

use super::*;
use crate::color::{lightness, mix_srgb, stevens, wcag};
use crate::surface::SurfaceLevel;
use crate::theme::DensityProfile;

/// WCAG 2.1 floor and Stevens |Φ| floor: body copy, and quiet or status copy.
const BODY: (f32, f32) = (7.0, 75.0);
const QUIET: (f32, f32) = (4.5, 55.0);

fn paints() -> [Paint; 2] {
    [Paint::new(true, DensityProfile::Utility, 2.0), Paint::new(false, DensityProfile::Utility, 2.0)]
}

fn gate(what: &str, fg: Color, bg: Color, (min_wcag, min_phi): (f32, f32)) {
    let (ratio, phi) = (wcag(fg, bg), stevens(fg, bg));
    assert!(ratio >= min_wcag, "{what}: WCAG {ratio:.2} < {min_wcag}");
    assert!(phi.abs() >= min_phi, "{what}: |Φ| {:.1} < {min_phi}", phi.abs());
}

/// The grounds a button sits on: a lifted card, the panel, the window, and a modal's glass over
/// the panel.
fn grounds(p: Paint) -> [(&'static str, Color); 4] {
    let c = &p.k.c;
    let glass = SurfaceLevel::Overlay.fill(p);
    [
        ("card", SurfaceLevel::Card.fill(p)),
        ("panel", c.bg_base),
        ("window", c.bg_deep),
        ("overlay", mix_srgb(c.bg_base, glass.alpha(1.0), glass.a)),
    ]
}

fn floor(tone: ButtonTone) -> (f32, f32) {
    match tone {
        ButtonTone::Primary | ButtonTone::Neutral | ButtonTone::Ghost => BODY,
        ButtonTone::GhostMuted | ButtonTone::Danger => QUIET,
    }
}

#[test]
fn every_tone_reads_at_rest_hovered_and_pressed_on_every_ground() {
    for p in paints() {
        for tone in ButtonTone::ALL {
            let m = tone.material(p);
            for (ground, bg) in grounds(p) {
                let states = ["rest", "hover", "pressed"].into_iter().zip(m.seen(bg)).zip(m.inks());
                for ((state, fill), ink) in states {
                    let what = format!("dark {} {tone:?} {state} on {ground}", p.dark());
                    gate(&what, ink, fill, floor(tone));
                    // A glyph is a graphic beside its label (WCAG 1.4.11); it brightens with it.
                    let glyph = if state == "rest" { m.icon } else { m.lit.unwrap_or(m.icon) };
                    assert!(wcag(glyph, fill) >= 3.0, "{what}: icon");
                }
            }
        }
    }
}

#[test]
fn the_primary_is_an_inverse_surface_never_a_muddy_grey() {
    for p in paints() {
        let m = ButtonTone::Primary.material(p);
        let card = p.k.c.bg_base;
        let l = lightness(m.fill);
        if p.dark() {
            // Light enough to lead the view, matte enough never to glare off a dark window.
            assert!((0.88..0.94).contains(&l), "dark primary reads as soft off-white: L {l:.3}");
        } else {
            assert!(l < 0.25, "light primary reads near-black: L {l:.3}");
        }
        // The shape itself stands off the card (WCAG 1.4.11), as a primary should.
        let shape = wcag(m.fill, card);
        assert!(shape >= 12.0, "dark {}: primary against the card {shape:.2}:1", p.dark());
        gate(&format!("dark {} primary ink", p.dark()), m.ink, m.fill, BODY);
    }
}

#[test]
fn tones_take_the_exact_fills_they_were_drawn_with() {
    let hex = |p: Paint, tone: ButtonTone| {
        let m = tone.material(p);
        m.seen(p.k.c.bg_base).map(|c| c.hex())
    };
    let [dark, light] = paints();
    assert_eq!(hex(dark, ButtonTone::Primary), ["#e4e4e7ff", "#efefefff", "#d6d6daff"]);
    assert_eq!(hex(light, ButtonTone::Primary), ["#1a1a1cff", "#2c2c30ff", "#111113ff"]);
    assert_eq!(hex(dark, ButtonTone::Neutral), ["#262628ff", "#2f2f32ff", "#212123ff"]);
    assert_eq!(hex(light, ButtonTone::Neutral), ["#ffffffff", "#f6f6f7ff", "#eeeeeeff"]);
    assert_eq!(ButtonTone::Primary.material(dark).ink.hex(), "#111111ff");
    assert_eq!(ButtonTone::Primary.material(light).ink.hex(), "#ffffffff");
}

#[test]
fn hover_lifts_toward_the_light_and_a_press_settles() {
    for p in paints() {
        for tone in [ButtonTone::Primary, ButtonTone::Neutral] {
            let [rest, hover, pressed] = tone.material(p).seen(p.k.c.bg_base).map(lightness);
            let what = format!("dark {} {tone:?}", p.dark());
            assert!(pressed < rest, "{what}: a press settles below rest");
            // Paper can only darken; every other surface brightens under the pointer.
            if !p.dark() && tone == ButtonTone::Neutral {
                assert!(pressed < hover && hover < rest, "{what}");
            } else {
                assert!(hover > rest, "{what}: hover lifts");
            }
            // A step the eye sees, never a jump to another colour.
            assert!((hover - rest).abs() < 0.08 && (rest - pressed).abs() < 0.08, "{what}");
        }
    }
}

#[test]
fn the_danger_wash_steps_from_twelve_to_eighteen_to_twenty_two_percent() {
    for p in paints() {
        let c = &p.k.c;
        let [rest, hover, pressed] = ButtonTone::Danger.material(p).seen(c.bg_base);
        let (r, h, pr) = DANGER_WASH;
        for (state, seen, share) in [("rest", rest, r), ("hover", hover, h), ("pressed", pressed, pr)] {
            let want = mix_srgb(c.bg_base, c.danger.icon, share);
            let off = crate::color::delta_e(seen, want);
            assert!(off < 0.004, "dark {} danger {state}: ΔE {off:.4} from a {share} wash", p.dark());
        }
    }
}

#[test]
fn every_rim_is_lit_from_above() {
    for p in paints() {
        for tone in ButtonTone::ALL {
            let m = tone.material(p);
            let Some((top, bottom)) = m.rim else {
                assert!(matches!(tone, ButtonTone::Ghost | ButtonTone::GhostMuted), "{tone:?} needs an edge");
                continue;
            };
            let [fill, ..] = m.seen(p.k.c.bg_base);
            let seen = |rim: Color| lightness(rune_kit::over(rim, fill));
            assert!(seen(top) > seen(bottom), "dark {} {tone:?}: the top edge catches the light", p.dark());
        }
    }
}

#[test]
fn dark_rims_stay_quiet_and_nothing_glints() {
    let [dark, _] = paints();
    for tone in [ButtonTone::Primary, ButtonTone::Neutral] {
        let m = tone.material(dark);
        let (top, _) = m.rim.expect("a raised button has an edge");
        assert!(top.a <= 0.25, "{tone:?}: a machined edge, never a glowing one ({})", top.a);
        assert!(m.glint.is_none(), "{tone:?}: no catch-light stacked on the rim in dark");
    }
}

#[test]
fn ghosts_have_no_surface_until_the_pointer_arrives() {
    for p in paints() {
        for tone in [ButtonTone::Ghost, ButtonTone::GhostMuted] {
            let m = tone.material(p);
            assert_eq!(m.fill.a, 0.0);
            assert!(m.rim.is_none() && m.glint.is_none() && m.contact.is_none());
            assert!(m.hover.a > 0.0 && m.pressed.a > m.hover.a, "{tone:?}: a wash that deepens under a press");
        }
        let (ghost, muted) = (ButtonTone::Ghost.material(p), ButtonTone::GhostMuted.material(p));
        assert_eq!((ghost.ink, muted.ink), (p.text(), p.muted()));
        assert_eq!(muted.lit, Some(p.text()), "a muted ghost brightens to body ink under the pointer");
    }
}

#[test]
fn sizes_are_the_kits_push_buttons_so_rows_never_change_height() {
    for profile in DensityProfile::ALL {
        for dark in [false, true] {
            let p = Paint::new(dark, profile, 2.0);
            let table = p.k.metrics.button.unwrap_or_else(|| ButtonMetrics::kit(p.k));
            assert_eq!(ButtonSize::Regular.height(p), table.large.height);
            assert_eq!(ButtonSize::Small.height(p), table.regular.height);
            assert_eq!(ButtonSize::Regular.height(p), 28.0, "{profile:?}");
            assert_eq!(ButtonSize::Small.height(p), 24.0, "{profile:?}");
            assert_eq!((ButtonSize::Regular.padding_x(), ButtonSize::Small.padding_x()), (12.0, 8.0));
            assert_eq!((ButtonSize::Regular.radius(p), ButtonSize::Small.radius(p)), (p.m.radii.md, p.m.radii.sm));
        }
    }
}

#[test]
fn inner_edges_moves_every_outer_hairline_inside_and_keeps_soft_drops() {
    let ring = Shadow { spread: 0.5, color: Color::WHITE.alpha(0.2), ..Shadow::default() };
    let sliver = Shadow { y: -0.5, color: Color::WHITE.alpha(0.1), ..Shadow::default() };
    let drop = Shadow { y: 1.0, blur: 2.0, color: Color::BLACK.alpha(0.4), ..Shadow::default() };
    let glint = Shadow { y: 0.5, color: Color::WHITE.alpha(0.1), inset: true, ..Shadow::default() };
    let moved = inner_edges(&[sliver, ring, drop, glint]);
    assert_eq!(moved[0], glint, "a sliver above becomes a glint along the top inner edge");
    assert_eq!(moved[1], Shadow { inset: true, ..ring });
    assert_eq!((moved[2], moved[3]), (drop, glint));
}

#[derive(Default)]
struct Host {
    presses: u32,
    dark: bool,
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let p = Paint::new(s.dark, DensityProfile::Utility, cx.env().scale);
    let live = Button::new("Save").tone(ButtonTone::Primary).key("save").on_press(|h: &mut Host| h.presses += 1);
    let off = Button::new("Off").key("off").disabled(true).on_press(|h: &mut Host| h.presses += 100);
    let tx = Button::new("Allow…").key("allow").label("Allow Microphone").min_width(120.0).on_press_tx(
        |h: &mut Host, _: &mut Tx| {
            h.presses += 10;
        },
    );
    col().key("root").padding(20.0).gap(8.0).child(live.build(p)).child(off.build(p)).child(tx.build(p))
}

fn runtime() -> Runtime<Host> {
    let spec = AppSpec::new("buttons", (320.0, 200.0), Host::default, view);
    let mut rt = App::new(spec).headless_runtime((320.0, 200.0), Env::new(true, 2.0));
    rt.frame(0.0);
    rt
}

fn info(rt: &Runtime<Host>, key: &str) -> rune::ElementInfo {
    match rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)) {
        Some(found) => found,
        None => panic!("no element keyed {key}"),
    }
}

#[test]
fn a_button_presses_says_its_name_and_a_disabled_one_does_neither() {
    let mut rt = runtime();
    rt.click("save");
    rt.frame(0.1);
    assert_eq!(rt.state.presses, 1);
    rt.click("allow");
    rt.frame(0.2);
    assert_eq!(rt.state.presses, 11, "on_press_tx runs too");
    rt.click("off");
    rt.frame(0.3);
    assert_eq!(rt.state.presses, 11, "a disabled button ignores the press");

    let (save, off, allow) = (info(&rt, "save"), info(&rt, "off"), info(&rt, "allow"));
    assert_eq!((save.role, save.label.as_deref(), save.focusable), ("button", Some("Save"), true));
    assert_eq!(allow.label.as_deref(), Some("Allow Microphone"), "the spoken label carries its context");
    assert!(allow.rect[2] >= 120.0, "min_width holds: {:?}", allow.rect);
    assert!(!off.focusable, "a disabled button never takes focus");
    assert!((off.layer_opacity - DISABLED_ALPHA).abs() < 1e-6 && save.layer_opacity == 1.0);
    assert_eq!(save.rect[3], 28.0, "a regular button is the kit's large push button");
    assert_eq!(save.radius, 6.0);
}

#[test]
fn builds_every_tone_size_and_state_in_both_appearances() {
    for dark in [false, true] {
        for reduced in [false, true] {
            let p = Paint::new(dark, DensityProfile::Utility, 2.0).with_reduced_motion(reduced);
            for tone in ButtonTone::ALL {
                for size in ButtonSize::ALL {
                    for disabled in [false, true] {
                        let _ = Button::new("Save")
                            .tone(tone)
                            .size(size)
                            .icon(p.k.glyph.check)
                            .disabled(disabled)
                            .on_press(|_: &mut Host| {})
                            .build(p);
                    }
                }
                let _ = dress(rune::row(), p, tone, p.m.radii.md, true);
            }
        }
    }
}