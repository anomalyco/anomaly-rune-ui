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
