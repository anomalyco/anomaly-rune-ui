use rune::{Mods, PhysicalInput, PhysicalKeyCode, Shortcut};
use rune_headless::shortcut::ShortcutStep;

use super::*;

fn press(key: PhysicalKeyCode, mods: Mods) -> PhysicalInput {
    PhysicalInput::Key { key, mods, pressed: true, repeat: false, text: None, consumed_mods: Mods::default() }
}

fn release(key: PhysicalKeyCode, mods: Mods) -> PhysicalInput {
    PhysicalInput::Key { key, mods, pressed: false, repeat: false, text: None, consumed_mods: Mods::default() }
}

fn primary() -> Mods {
    Mods { cmd: true, ctrl: !cfg!(target_os = "macos"), ..Mods::default() }
}

fn chord(spec: &str) -> Shortcut {
    spec.parse().expect("test chord parses")
}

/// Feeds one input through the recorder as the headless control does, validating proposals
/// against `reserved`.
fn feed(state: &mut ShortcutRecorderState, event: PhysicalInput, reserved: &Reserved) -> ShortcutStep {
    let step = state.step_physical(&event, false, false);
    if let ShortcutStep::Propose(next) = &step {
        state.finish_validation(next.clone(), reserved.check(next.as_ref()));
    }
    step
}

#[test]
fn a_capture_listens_previews_held_keys_refuses_a_conflict_and_commits() {
    let reserved = Reserved::new().with(chord("mod+k"), "Quick Jump");
    let mut state = ShortcutRecorderState::new(Some(chord("alt+space")));
    let before = state.keycaps();
    assert_eq!(RecorderPhase::of(&state), RecorderPhase::Idle { keys: before.clone() });

    state.begin();
    assert_eq!(RecorderPhase::of(&state), RecorderPhase::Listening { held: Vec::new() });

    feed(&mut state, PhysicalInput::Modifiers(primary()), &reserved);
    match RecorderPhase::of(&state) {
        RecorderPhase::Listening { held } => assert_eq!(held.len(), 1, "the primary modifier shows held: {held:?}"),
        other => panic!("still listening, got {other:?}"),
    }

    let step = feed(&mut state, press(PhysicalKeyCode::KeyK, primary()), &reserved);
    assert_eq!(step, ShortcutStep::Propose(Some(chord("mod+k"))));
    let phase = RecorderPhase::of(&state);
    assert!(phase.is_listening());
    let message = phase.problem().expect("the conflict is shown");
    assert!(message.contains("Quick Jump"), "{message}");
    assert_eq!(state.shortcut(), Some(&chord("alt+space")), "a refusal keeps the old chord");
    assert_eq!(problem(&state).as_deref(), Some(message));

    // Another modifier starts a new chord, putting the refusal away.
    feed(&mut state, release(PhysicalKeyCode::KeyK, primary()), &reserved);
    let both = Mods { shift: true, ..primary() };
    feed(&mut state, PhysicalInput::Modifiers(both), &reserved);
    assert!(matches!(RecorderPhase::of(&state), RecorderPhase::Listening { .. }));

    let step = feed(&mut state, press(PhysicalKeyCode::KeyJ, both), &reserved);
    assert_eq!(step, ShortcutStep::Propose(Some(chord("mod+shift+j"))));
    assert_eq!(state.shortcut(), Some(&chord("mod+shift+j")));
    assert_eq!(RecorderPhase::of(&state), RecorderPhase::Idle { keys: chord("mod+shift+j").keycaps() });
}

#[test]
fn escape_cancels_and_backspace_proposes_a_clear() {
    let reserved = Reserved::new();
    let mut state = ShortcutRecorderState::new(Some(chord("mod+e")));
    state.begin();
    feed(&mut state, press(PhysicalKeyCode::Escape, Mods::default()), &reserved);
    assert!(!state.is_recording());
    assert_eq!(state.shortcut(), Some(&chord("mod+e")));

    state.begin();
    let step = feed(&mut state, press(PhysicalKeyCode::Backspace, Mods::default()), &reserved);
    assert_eq!(step, ShortcutStep::Propose(None));
    assert_eq!(state.shortcut(), None);
    assert_eq!(RecorderPhase::of(&state), RecorderPhase::Idle { keys: Vec::new() });
}

#[test]
fn a_chord_without_a_modifier_is_refused_before_anyone_is_asked() {
    let mut state = ShortcutRecorderState::new(None);
    state.begin();
    let step = feed(&mut state, press(PhysicalKeyCode::KeyA, Mods::default()), &Reserved::new());
    assert_eq!(step, ShortcutStep::Consumed);
    assert!(RecorderPhase::of(&state).problem().is_some());
    assert_eq!(state.shortcut(), None);
}

#[test]
fn reserved_chords_name_their_owner_and_never_block_a_clear() {
    let other = ShortcutRecorderState::new(Some(chord("alt+space")));
    let reserved = Reserved::new()
        .with_spec("mod+k", "Quick Jump")
        .with_spec("not a chord", "Nobody")
        .with_state(&other, "Toggle dictation");
    assert_eq!(reserved.len(), 2);
    assert_eq!(reserved.owner(&chord("mod+k")), Some("Quick Jump"));
    assert_eq!(reserved.owner(&chord("alt+space")), Some("Toggle dictation"));
    assert!(reserved.check(None).is_ok());
    assert!(reserved.check(Some(&chord("mod+j"))).is_ok());
    match reserved.check(Some(&chord("mod+k"))) {
        Err(ShortcutRejection::Message(message)) => assert!(message.ends_with("is used by Quick Jump.")),
        other => panic!("refused with a message, got {other:?}"),
    }
}

#[test]
fn reset_commit_refuses_conflicts_and_surfaces_the_problem() {
    let mut state = ShortcutRecorderState::new(Some(chord("mod+shift+j")));
    let reserved = Reserved::new().with(chord("alt+space"), "Capture screenshot");
    let access: ShortcutAccess<ShortcutRecorderState> = Rc::new(|s| s);
    let mut tx = Tx::default();
    apply_commit(&mut state, &mut tx, &access, &reserved, &None, &None, Some(chord("alt+space")));
    assert_eq!(state.shortcut(), Some(&chord("mod+shift+j")), "conflicting reset keeps current chord");
    let msg = problem(&state).expect("conflict surfaces on state");
    assert!(msg.contains("Capture screenshot"), "{msg}");
}

#[test]
fn held_keys_keep_modifiers_in_place_and_never_collide() {
    let keys: Vec<String> = ["⌘", "⇧", "K"].map(str::to_owned).to_vec();
    let held = held_keys(&keys, true);
    let ids: Vec<&str> = held.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["⌘", "⇧", "key"]);
    assert!(held.iter().all(|h| h.down));
    assert!(held_keys(&keys, false).iter().all(|h| !h.down));

    let multi: Vec<String> = ["A", "B"].map(str::to_owned).to_vec();
    let ids: Vec<String> = held_keys(&multi, false).into_iter().map(|h| h.id).collect();
    assert_eq!(ids, ["key-0", "key"]);
}
