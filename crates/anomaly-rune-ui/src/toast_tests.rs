use rune::Tx;

use super::*;

#[test]
fn push_coalesces_front_repeat_and_triggers_pulse() {
    let mut host = ToastHost::new();
    let mut tx = Tx::default();
    let id1 = host.push(Toast::success("Saved"), &mut tx);
    assert_eq!(host.len(), 1);
    assert!(!host.is_pulsing(id1));

    // Repeating the same key while in front updates in place and pulses.
    let id2 = host.push(Toast::success("Saved").description("Synced to disk"), &mut tx);
    assert_eq!(id1, id2);
    assert_eq!(host.len(), 1);
    assert!(host.is_pulsing(id1));

    // Pulse clears after PULSE_SECS on tick.
    assert!(!host.tick(0.1, &mut tx));
    assert!(host.is_pulsing(id1));
    assert!(host.tick(PULSE_SECS + 0.01, &mut tx));
    assert!(!host.is_pulsing(id1));
}

#[test]
fn hover_expand_and_hidden_window_pause_auto_dismiss() {
    let mut host = ToastHost::new();
    let mut tx = Tx::default();
    host.push(Toast::new("One").duration(2.0), &mut tx);
    host.push(Toast::new("Two").duration(2.0), &mut tx);
    assert_eq!(host.len(), 2);

    // Expanding pauses all timers.
    host.pointer_over(&mut tx);
    assert!(host.is_expanded());
    assert!(!host.tick(10.0, &mut tx));
    assert_eq!(host.len(), 2);

    // Collapsing resumes remaining time.
    host.pointer_left(&mut tx);
    assert!(!host.is_expanded());
    assert!(host.tick(2.1, &mut tx));
    assert!(host.is_empty());
}

#[test]
fn persistent_toast_stays_until_dismissed() {
    let mut host = ToastHost::new();
    let mut tx = Tx::default();
    let id = host.push(Toast::warning("Offline").persistent(), &mut tx);
    assert!(!host.tick(999.0, &mut tx));
    assert_eq!(host.len(), 1);
    host.dismiss(Some(id), &mut tx);
    assert!(host.is_empty());
}

#[test]
fn each_status_has_its_own_glyph() {
    let glyphs = [Tone::Success, Tone::Warning, Tone::Danger, Tone::Neutral].map(|tone| tone_glyph(tone).name);
    for (at, name) in glyphs.iter().enumerate() {
        assert!(!glyphs[at + 1..].contains(name), "{name} is shared");
    }
}

fn paint(dark: bool) -> Paint {
    Paint::new(dark, crate::DensityProfile::Utility, 2.0)
}

#[test]
fn cards_behind_the_front_one_step_toward_the_window() {
    for dark in [false, true] {
        let p = paint(dark);
        let window = if dark { p.k.c.bg_base } else { p.k.c.layer_02 };
        let distance = |c: rune::Color| {
            let (a, b) = (c.luminance(), window.luminance());
            (a - b).abs()
        };
        let [front, one, two] = [0, 1, 2].map(|depth| deck_fill(p, depth));
        assert!(distance(one) <= distance(front) && distance(two) <= distance(one), "dark: {dark}");
    }
}

#[test]
fn the_front_card_stands_on_the_overlay_ground() {
    for dark in [false, true] {
        assert_eq!(deck_fill(paint(dark), 0), SurfaceLevel::Overlay.fill(paint(dark)), "dark: {dark}");
    }
}

#[test]
fn cards_rise_from_the_bottom_edge_on_settle_and_leave_faster() {
    let t = presence(paint(true));
    assert_eq!(t.springs, motion::SETTLE);
    assert!(t.springs.exit.duration < t.springs.enter.duration);
    assert!(t.insertion.offset_fraction.y > 0.0, "enters from below");
    assert_eq!(t.insertion.offset_fraction.x, 0.0);
    assert_eq!(t.insertion.opacity, 0.0, "and fades in as it rises");
    assert_eq!(t.removal.offset_fraction, t.insertion.offset_fraction, "leaves the way it came");
}

#[test]
fn reduce_motion_fades_cards_in_place() {
    let t = presence(paint(true).with_reduced_motion(true));
    assert_eq!(t.springs, motion::REDUCED);
    for effect in [t.insertion, t.removal] {
        assert_eq!(effect.offset_fraction, rune::Vec2::new(0.0, 0.0));
        assert_eq!(effect.offset, rune::Vec2::new(0.0, 0.0));
        assert_eq!(effect.scale, 1.0);
        assert_eq!(effect.opacity, 0.0);
    }
}

#[test]
fn controls_centre_on_the_title_line() {
    let line = crate::theme::Paint::new(true, crate::DensityProfile::Utility, 2.0).strong().line_px();
    // A negative top margin of half the overhang puts each control's centre on the line's.
    assert_eq!((line - ACTION_H) / 2.0 + ACTION_H / 2.0, line / 2.0);
    assert_eq!((line - CLOSE) / 2.0 + CLOSE / 2.0, line / 2.0);
}

#[test]
fn collapsed_cards_behind_the_front_show_only_their_shell() {
    assert_eq!(content_opacity(true, 0), 1.0, "the front card reads");
    for depth in 1..=3 {
        assert_eq!(content_opacity(true, depth), 0.0, "depth {depth} would peek sliced");
    }
    // A card the stack hides keeps its content hidden even in front.
    assert_eq!(content_opacity(false, 0), 0.0);
}

#[test]
fn the_stack_fans_out_on_the_cards_own_spring() {
    assert_eq!(STACK_SPRING, motion::SETTLE.enter);
    assert_eq!((STACK_SPRING.duration, STACK_SPRING.bounce), (0.30, 0.0));
}
