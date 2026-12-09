use super::*;

#[test]
fn every_profile_keeps_its_rails_and_radii_in_order() {
    for profile in DensityProfile::ALL {
        let m = profile.metrics();
        assert_eq!(m.card_edge(), m.gutter - m.row_px, "{profile:?}");
        assert!(m.card_edge() >= 12.0, "{profile:?}: a card keeps room for its shadow");
        assert!(m.row_h_compact < m.row_h && m.row_h < m.row_h_described, "{profile:?}");
        let r = m.radii;
        assert!(r.xs < r.sm && r.sm < r.md && r.md < r.lg && r.lg < r.xl, "{profile:?}: {r:?}");
        assert_eq!(m.title_rail(), m.row_px + m.icon_lead);
        assert!(m.card_w(860.0) > 480.0, "{profile:?}: desktop cards stay usable at 860 pt");
        assert!(m.compact_card_w(WINDOW.min.0) >= 440.0, "{profile:?}: compact cards stay usable at smallest window");
        assert_eq!(m.card_w(4000.0), m.content_max);
    }
}

#[test]
fn tracking_tightens_as_type_grows_and_opens_at_micro_sizes() {
    for dark in [false, true] {
        let p = Paint::new(dark, DensityProfile::Utility, 2.0);
        // Largest to smallest: each step is tracked no tighter than the one above it.
        let ladder = [
            ("headline", p.headline()),
            ("display", p.display()),
            ("title", p.title()),
            ("label", p.label()),
            ("row title", p.row_title()),
            ("description", p.description()),
            ("meta", p.meta()),
            ("tag", p.tag()),
        ];
        for pair in ladder.windows(2) {
            let ((big, a), (small, b)) = (pair[0], pair[1]);
            assert!(a.size >= b.size, "{big} {} pt sits above {small} {} pt", a.size, b.size);
            assert!(a.tracking <= b.tracking, "{big} {} tracked looser than {small} {}", a.tracking, b.tracking);
        }
        let shape = |s: TextStyle| (s.size, s.weight, s.line_height, s.tracking);
        assert_eq!(shape(p.headline()), (22.0, 600.0, 28.0, -0.35));
        assert_eq!(shape(p.display()), (18.0, 600.0, 24.0, -0.22));
        assert_eq!((p.title().size, p.title().tracking), (14.0, -0.10));
        assert_eq!((p.label().size, p.label().line_height, p.label().tracking), (13.0, 16.0, -0.04));
        assert_eq!((p.row_title().size, p.row_title().tracking), (13.0, -0.04));
        assert_eq!(shape(p.description()), (12.0, 440.0, 16.0, 0.0));
        for micro in [p.meta(), p.tag()] {
            assert_eq!((micro.size, micro.tracking), (11.0, 0.04), "11 pt labels breathe");
        }
        // Never so tight that letters touch: under 2% of the size even at the top.
        assert!(p.headline().tracking / p.headline().size > -0.02);
    }
}

#[test]
fn controls_press_on_the_pop_springs() {
    for dark in [false, true] {
        let k = kit(dark, DensityProfile::Utility);
        let pop = (motion::POP_PRESS.enter.into(), motion::POP_PRESS.exit.into());
        assert_eq!(k.motion.press, Some(pop));
    }
}

#[test]
fn profiles_round_trip_through_their_index() {
    for profile in DensityProfile::ALL {
        assert_eq!(DensityProfile::from_index(profile.index()), profile);
    }
    assert_eq!(DensityProfile::from_index(99), DensityProfile::Utility);
}

#[test]
fn density_reads_as_density() {
    let (u, v, w) = (UTILITY, VAULT, WORKSPACE);
    assert!(v.row_h < u.row_h && u.row_h < w.row_h);
    assert!(v.gutter < u.gutter && u.gutter < w.gutter);
    assert!(v.section_gap < u.section_gap && u.section_gap < w.section_gap);
    // The Vault is the roundest: its cards and modals take Deadbolt's larger corners.
    assert!(v.radii.xl >= u.radii.xl && v.radii.lg >= u.radii.lg);
}

#[test]
fn modal_widths_step_up_and_fit_their_target_windows() {
    assert!(ModalWidth::Narrow.px() < ModalWidth::Medium.px());
    assert!(ModalWidth::Medium.px() < ModalWidth::Wide.px());
    assert!(ModalWidth::Narrow.px() + 2.0 * MODAL.margin <= WINDOW.min.0);
    assert!(ModalWidth::Wide.px() + 2.0 * MODAL.margin <= 860.0);
}

#[test]
fn kits_carry_the_profile_radii_and_button_metrics_for_both_appearances() {
    for dark in [false, true] {
        for profile in DensityProfile::ALL {
            let k = kit(dark, profile);
            let r = profile.metrics().radii;
            assert_eq!(k.dark, dark);
            assert_eq!((k.radius.sm, k.radius.md, k.radius.lg, k.radius.xl), (r.sm, r.md, r.lg, r.xl));
            let large_btn = k.metrics.button.expect("button metrics configured").large;
            assert_eq!(large_btn.padding_x, 12.0);
            assert_eq!(large_btn.radius, r.md);
            assert!(k.segments_fit_labels && k.popover_escape);
            assert!(std::ptr::eq(k, kit(dark, profile)), "the kit is built once");
        }
    }
}

#[test]
fn text_holds_its_contrast_in_light_and_dark() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Utility).c;
        let base = contrast(c.text_base, c.bg_base);
        let muted = contrast(c.text_muted, c.bg_base);
        let faint = contrast(c.text_faint, c.bg_base);
        assert!(base >= 7.0, "dark {dark}: body text {base:.2}:1");
        assert!(muted >= 4.5, "dark {dark}: muted text {muted:.2}:1");
        assert!(faint >= 2.0, "dark {dark}: faint text {faint:.2}:1");
        assert!(base > muted && muted > faint, "dark {dark}: the ramp steps down");
        let danger = contrast(c.danger.fg, c.bg_base);
        assert!(danger >= 3.0, "dark {dark}: problem lines {danger:.2}:1");
    }
}

#[test]
fn light_is_light_and_dark_is_dark() {
    let light = kit(false, DensityProfile::Utility).c;
    let dark = kit(true, DensityProfile::Utility).c;
    assert!(light.bg_base.luminance() > 0.7, "light card {:?}", light.bg_base);
    assert!(dark.bg_base.luminance() < 0.05, "dark card {:?}", dark.bg_base);
    assert!(light.text_base.luminance() < dark.text_base.luminance());
    // The page sits behind its cards: deeper in both appearances.
    assert!(light.bg_deep.luminance() <= light.bg_base.luminance());
    assert!(dark.bg_deep.luminance() <= dark.bg_base.luminance());
}

#[test]
fn contrast_is_symmetric_and_bounded() {
    let (black, white) = (Color::BLACK, Color::WHITE);
    assert!((contrast(black, white) - 21.0).abs() < 0.01);
    assert!((contrast(white, black) - 21.0).abs() < 0.01);
    assert!((contrast(white, white) - 1.0).abs() < 0.001);
}

#[test]
fn paint_guards_its_hairline() {
    let p = Paint::new(true, DensityProfile::Vault, 2.0);
    assert_eq!(p.hair, 0.5);
    assert_eq!(p.m, VAULT);
    assert_eq!(Paint::new(false, DensityProfile::Utility, 0.0).hair, 1.0);
}

#[test]
fn the_panel_is_chrome_the_same_in_every_profile() {
    for profile in DensityProfile::ALL {
        let m = profile.metrics();
        assert_eq!((m.header_h, m.panel_inset), (HEADER_H, PANEL_INSET), "{profile:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Colour: neutral parity with OpenCode, and the dual contrast and colour-vision gates.

use crate::color::{Cvd, delta_e, lightness, panel_ring, panel_shadow, simulate, stevens, wcag};

/// WCAG 2.1 floor and Stevens |Φ| floor for each ink tier.
const BODY: (f32, f32) = (7.0, 75.0);
const QUIET: (f32, f32) = (4.5, 55.0);
const FAINT: (f32, f32) = (3.0, 34.0);
/// Machado ΔE_OK a colour-blind reader needs between two status colours (about two JNDs).
const CVD_SEPARATION: f32 = 0.045;

fn gate(what: &str, fg: Color, bg: Color, (min_wcag, min_phi): (f32, f32)) {
    let (ratio, phi) = (wcag(fg, bg), stevens(fg, bg));
    assert!(ratio >= min_wcag, "{what}: WCAG {ratio:.2} < {min_wcag}");
    assert!(phi.abs() >= min_phi, "{what}: |Φ| {:.1} < {min_phi}", phi.abs());
}

fn roles(c: &rune_kit::Palette) -> [(&'static str, rune_kit::StateColors); 4] {
    [("success", c.success), ("warning", c.warning), ("danger", c.danger), ("info", c.info)]
}

fn chroma(c: Color) -> f32 {
    let [_, a, b, _] = c.to_oklab();
    (a * a + b * b).sqrt()
}

#[test]
fn neutrals_are_opencodes_exactly() {
    let hexes = |dark: bool| {
        let c = kit(dark, DensityProfile::Utility).c;
        [c.bg_deep, c.bg_base, c.layer_01, c.layer_02].map(|c| c.hex())
    };
    assert_eq!(hexes(true), ["#080808ff", "#161616ff", "#242424ff", "#2e2e2eff"]);
    assert_eq!(hexes(false), ["#fafafaff", "#ffffffff", "#fafafaff", "#f2f2f2ff"]);
    assert_eq!(panel_ring(true).hex(), "#ffffff29");
    assert_eq!(panel_ring(false).hex(), "#00000014");
    assert_eq!(panel_shadow(true).hex(), "#0000004d");
    assert_eq!(panel_shadow(false).hex(), "#00000014");
}

#[test]
fn stevens_contrast_knows_polarity() {
    let (black, white) = (Color::BLACK, Color::WHITE);
    assert!(stevens(black, white) > 100.0, "dark on light is positive");
    assert!(stevens(white, black) < -100.0, "light on dark is negative");
    assert!(stevens(white, white).abs() < 1e-3);
}

#[test]
fn neutral_inks_clear_both_gates_on_every_ground_they_sit_on() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Utility).c;
        let card = crate::surface::SurfaceLevel::Card.fill(Paint::new(dark, DensityProfile::Utility, 2.0));
        for (ground, bg) in [("card", card), ("panel", c.bg_base), ("window", c.bg_deep)] {
            gate(&format!("dark {dark} text on {ground}"), c.text_base, bg, BODY);
            gate(&format!("dark {dark} muted on {ground}"), c.text_muted, bg, QUIET);
            gate(&format!("dark {dark} faint on {ground}"), c.text_faint, bg, FAINT);
        }
    }
}

#[test]
fn status_inks_clear_both_gates_on_the_card_and_on_their_own_wash() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Utility).c;
        for (role, s) in roles(&c) {
            gate(&format!("dark {dark} {role} ink on card"), s.fg, c.bg_base, QUIET);
            gate(&format!("dark {dark} {role} ink on its wash"), s.fg, s.bg, QUIET);
            // A callout's title and description sit on the wash.
            gate(&format!("dark {dark} text on {role} wash"), c.text_base, s.bg, BODY);
            gate(&format!("dark {dark} muted on {role} wash"), c.text_muted, s.bg, QUIET);
            // A status dot is a graphic: WCAG 1.4.11 asks 3:1 against the card.
            let dot = wcag(s.icon, c.bg_base);
            assert!(dot >= 3.0, "dark {dark} {role} signal {dot:.2}:1");
        }
    }
}

#[test]
fn washes_are_quiet_and_rims_restrained() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Utility).c;
        for (role, s) in roles(&c) {
            let (wash, rim) = (delta_e(s.bg, c.bg_base), delta_e(s.border, c.bg_base));
            assert!((0.02..=0.07).contains(&wash), "dark {dark} {role} wash ΔE {wash:.3}");
            assert!(rim > wash && rim <= 0.16, "dark {dark} {role} rim ΔE {rim:.3}");
            assert!(wcag(s.bg, c.bg_base) <= 1.2, "dark {dark} {role}: the wash is a tint, not a block");
            assert!(wcag(s.border, c.bg_base) <= 1.6, "dark {dark} {role}: the rim is a hairline, not a frame");
        }
    }
}

#[test]
fn signals_are_crisper_than_inks() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Utility).c;
        for (role, s) in roles(&c) {
            assert!(chroma(s.icon) > chroma(s.fg), "dark {dark} {role}: a dot needs more chroma than words");
        }
    }
}

#[test]
fn the_status_triple_stays_apart_under_deuteranopia_and_protanopia() {
    for dark in [false, true] {
        let status = StatusPalette::for_appearance(dark);
        let [ok, warn, danger] = status.triple();
        let pairs = [("ok/warn", ok, warn), ("ok/danger", ok, danger), ("warn/danger", warn, danger)];
        for (pair, a, b) in pairs {
            for cvd in Cvd::ALL {
                for (material, x, y) in [("ink", a.ink, b.ink), ("signal", a.signal, b.signal)] {
                    let d = delta_e(simulate(x, cvd), simulate(y, cvd));
                    assert!(d >= CVD_SEPARATION, "dark {dark} {pair} {material} under {cvd:?}: ΔE {d:.3}");
                }
            }
        }
        // Never one lightness for green and red: Danger steps away from Ok.
        let step = (lightness(ok.ink) - lightness(danger.ink)).abs();
        assert!(step >= 0.05, "dark {dark}: Ok and Danger inks only {step:.3} apart in L");
    }
}

#[test]
fn the_kit_carries_the_status_palette() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Workspace).c;
        let status = StatusPalette::for_appearance(dark);
        assert_eq!(c.success.fg, status.success.ink);
        assert_eq!(c.danger.icon, status.danger.signal);
        let info = status.info.over(c.bg_base);
        assert_eq!((c.info.bg, c.info.border), (info.bg, info.border));
    }
}

fn hue(c: Color) -> f32 {
    let [_, a, b, _] = c.to_oklab();
    b.atan2(a).to_degrees()
}

#[test]
fn the_accent_is_calm_and_its_marks_still_read() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Utility).c;
        let accent = Accent::for_appearance(dark);
        assert_eq!((c.bg_accent, c.border_focus), (accent.fill, accent.focus));
        assert_eq!((c.text_accent, c.icon_accent), (accent.ink, accent.ink));
        // OpenCode's indigo carries C ≈ 0.23; the track stays a colour, never a glow.
        let calm = chroma(c.bg_accent);
        assert!(calm <= 0.15, "dark {dark}: accent chroma {calm:.3}");
        // One hue family with the info role, so a live dot and an on switch agree.
        let drift = (hue(c.bg_accent) - hue(c.info.icon)).abs();
        assert!(drift <= 12.0, "dark {dark}: accent and info hues {drift:.1}° apart");
        // An on switch is a graphic (WCAG 1.4.11): track on the card, knob on the track.
        let card = crate::surface::SurfaceLevel::Card.fill(Paint::new(dark, DensityProfile::Utility, 2.0));
        let track = wcag(c.bg_accent, card).min(wcag(c.bg_accent, c.bg_base));
        let knob = wcag(c.knob_on, c.bg_accent);
        assert!(track >= 3.0 && knob >= 3.0, "dark {dark}: track {track:.2}:1, knob {knob:.2}:1");
        for (ground, bg) in [("card", card), ("panel", c.bg_base), ("window", c.bg_deep)] {
            let ring = wcag(c.border_focus, bg);
            assert!(ring >= 3.0, "dark {dark}: focus ring on {ground} {ring:.2}:1");
            gate(&format!("dark {dark} accent ink on {ground}"), c.text_accent, bg, QUIET);
        }
    }
}

#[test]
fn a_checked_checkbox_reads_as_on_not_disabled() {
    for dark in [false, true] {
        let k = kit(dark, DensityProfile::Utility);
        let checked = k.metrics.checkbox.expect("Anomaly sets its checked checkbox colours");
        assert_eq!((checked.fill, checked.border), (k.c.bg_accent, k.c.bg_accent));
        // A graphic (WCAG 1.4.11): the box on the card, and its mark on the box.
        let fill = wcag(checked.fill, k.c.bg_base);
        let mark = wcag(checked.mark, checked.fill);
        assert!(fill >= 3.0 && mark >= 3.0, "dark {dark}: box {fill:.2}:1, mark {mark:.2}:1");
        // Neutral buttons keep OpenCode's own fill.
        assert_eq!(k.c.bg_button_neutral, rune_theme_opencode::kit(dark).c.bg_button_neutral);
    }
}

#[test]
fn a_danger_button_reads_on_its_neutral_fill() {
    for dark in [false, true] {
        let c = kit(dark, DensityProfile::Utility).c;
        let fill = rune_kit::over(c.bg_button_neutral, c.bg_base);
        gate(&format!("dark {dark} danger button label"), c.danger.fg, fill, QUIET);
        // A destructive label stays a word in the status family, not a neon block.
        assert!(chroma(c.danger.fg) <= 0.16, "dark {dark}: danger ink chroma {:.3}", chroma(c.danger.fg));
    }
}
#[test]
fn a_raw_kit_contrast_button_is_the_primary_never_a_muddy_grey() {
    for dark in [false, true] {
        let k = kit(dark, DensityProfile::Utility);
        let primary = crate::button::ButtonTone::Primary.material(Paint::new(dark, DensityProfile::Utility, 2.0));
        assert_eq!((k.c.bg_contrast, k.c.text_contrast), (primary.fill, primary.ink), "dark {dark}");
        gate(&format!("dark {dark} contrast ink"), k.c.text_contrast, k.c.bg_contrast, BODY);
        // The contrast ink also labels an accent badge.
        let badge = wcag(k.c.text_contrast, k.c.bg_accent);
        assert!(badge >= 4.5, "dark {dark}: badge ink on the accent {badge:.2}:1");
    }
}

#[test]
fn kit_buttons_and_fields_draw_their_edges_inside_the_shape() {
    for dark in [false, true] {
        let k = kit(dark, DensityProfile::Utility);
        let base = &rune_theme_opencode::kit(dark).elevation;
        let e = &k.elevation;
        let layers = [
            ("button_neutral", e.button_neutral.as_slice(), base.button_neutral.as_slice()),
            ("button_contrast", e.button_contrast.as_slice(), base.button_contrast.as_slice()),
            ("input", e.input(), base.input()),
        ];
        for (name, ours, theirs) in layers {
            assert_eq!(ours.len(), theirs.len(), "dark {dark} {name}: every layer kept");
            for s in ours {
                let outer_hairline = !s.inset && s.blur == 0.0;
                assert!(!outer_hairline, "dark {dark} {name}: an outer hairline haloes the corners: {s:?}");
            }
            // The soft drops that ground the shape are untouched.
            let drops = |l: &[rune::Shadow]| l.iter().filter(|s| !s.inset && s.blur > 0.0).count();
            assert_eq!(drops(ours), drops(theirs), "dark {dark} {name}");
        }
    }
}
