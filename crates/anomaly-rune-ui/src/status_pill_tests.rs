use super::*;
use crate::color::{stevens, wcag};
use crate::theme::DensityProfile;

const TONES: [Tone; 6] = [Tone::Muted, Tone::Neutral, Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger];

fn paints() -> [Paint; 2] {
    [Paint::new(true, DensityProfile::Utility, 2.0), Paint::new(false, DensityProfile::Utility, 2.0)]
}

#[test]
fn every_tone_reads_on_its_own_wash() {
    for p in paints() {
        let card = p.k.c.bg_base;
        for tone in TONES {
            let colors = PillColors::of(p, tone);
            let ground = rune_kit::over(colors.fill, card);
            let (ratio, phi) = (wcag(colors.ink, ground), stevens(colors.ink, ground));
            // A muted pill is quiet on purpose; every other tone is status copy.
            let (min_wcag, min_phi) = if tone == Tone::Muted { (3.0, 34.0) } else { (4.5, 55.0) };
            assert!(ratio >= min_wcag, "dark {} {tone:?}: WCAG {ratio:.2}", p.dark());
            assert!(phi.abs() >= min_phi, "dark {} {tone:?}: |Φ| {:.1}", p.dark(), phi.abs());
        }
    }
}

#[test]
fn washes_tint_rather_than_paint_and_rims_take_the_light() {
    for p in paints() {
        let card = p.k.c.bg_base;
        for tone in TONES {
            let colors = PillColors::of(p, tone);
            assert!(colors.fill.a <= WASH + 1e-6, "dark {} {tone:?}: a wash, never a block", p.dark());
            assert!(wcag(rune_kit::over(colors.fill, card), card) <= 1.2, "{tone:?}");
            let (top, bottom) = colors.rim;
            let seen = |c: Color| crate::color::lightness(rune_kit::over(c, card));
            assert!(seen(top) > seen(bottom), "dark {} {tone:?}: lit from above", p.dark());
        }
    }
}

#[test]
fn semantic_tones_keep_their_roles_and_dots_stay_crisp() {
    for p in paints() {
        for tone in [Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger] {
            let (colors, state) = (PillColors::of(p, tone), p.state(tone).map(|s| (s.fg, s.icon)));
            assert_eq!(Some((colors.ink, colors.dot)), state, "{tone:?}");
            assert!(wcag(colors.dot, p.k.c.bg_base) >= 3.0, "{tone:?}: a dot is a graphic");
        }
        assert_eq!(PillColors::of(p, Tone::Neutral).ink, p.text());
        assert_eq!(PillColors::of(p, Tone::Muted).ink, p.muted());
    }
}

#[test]
fn builds_every_tone_in_every_mode() {
    for p in paints() {
        for tone in TONES {
            for (dot, tabular, compact) in [(false, false, false), (true, false, false), (false, true, true), (true, true, true)] {
                let _ = StatusPill::new("3").key("count").tone(tone).dot(dot).tabular(tabular).compact(compact).build(p);
            }
        }
    }
}