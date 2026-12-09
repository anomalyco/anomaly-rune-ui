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
