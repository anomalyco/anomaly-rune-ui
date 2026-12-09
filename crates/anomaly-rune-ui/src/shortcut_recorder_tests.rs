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

#[test]
fn chords_read_as_glyphs_or_joined_names() {
    let glyphs: Vec<String> = ["⇧", "⌘", "K"].map(str::to_owned).to_vec();
    let names: Vec<String> = ["Ctrl", "Shift", "K"].map(str::to_owned).to_vec();
    assert_eq!(crate::keycaps::chord_text(&glyphs), "⇧⌘K");
    assert_eq!(crate::keycaps::chord_text(&names), "Ctrl+Shift+K");
    match Reserved::new().with_spec("mod+k", "Quick Jump").check(Some(&chord("mod+k"))) {
        Err(ShortcutRejection::Message(message)) => {
            assert_eq!(
                message,
                format!("{} is used by Quick Jump.", crate::keycaps::chord_text(&chord("mod+k").keycaps()))
            );
            assert!(!message.contains("CtrlK"), "names never run together: {message}");
        }
        other => panic!("refused with a message, got {other:?}"),
    }
}

#[test]
fn each_phase_shows_its_keys_sunk_only_while_held() {
    assert_eq!(shown_keys(&RecorderPhase::Idle { keys: Vec::new() }), None);
    assert_eq!(shown_keys(&RecorderPhase::Listening { held: Vec::new() }), None);
    let keys: Vec<String> = ["⌘", "K"].map(str::to_owned).to_vec();
    let idle = shown_keys(&RecorderPhase::Idle { keys: keys.clone() }).expect("a set chord shows");
    assert!(idle.iter().all(|key| !key.down));
    let held = shown_keys(&RecorderPhase::Listening { held: keys.clone() }).expect("held keys show");
    assert!(held.iter().all(|key| key.down));
    let refused = RecorderPhase::Refused { keys, message: "taken".to_owned() };
    assert!(shown_keys(&refused).expect("a refused chord shows").iter().all(|key| !key.down));
}

#[test]
fn only_the_control_caret_is_nudged_onto_the_face_centre() {
    use crate::keycaps::KeySize;
    for size in [KeySize::Small, KeySize::Large] {
        let caret = size.legend_nudge("⌃");
        assert!(caret > 1.0 && caret < 2.5, "{size:?} caret nudge {caret}");
        for legend in ["⌘", "⌥", "⇧", "↩", "K", "Space", "Ctrl"] {
            assert_eq!(size.legend_nudge(legend), 0.0, "{legend}");
        }
    }
}

#[test]
fn an_idle_field_says_what_a_click_does_and_a_listening_one_shows_escape() {
    let keys: Vec<String> = ["⌥", "Space"].map(str::to_owned).to_vec();
    assert_eq!(field_hint(&RecorderPhase::Idle { keys: keys.clone() }), Some("Click to change"));
    assert_eq!(field_hint(&RecorderPhase::Idle { keys: Vec::new() }), Some("Click to record"));
    assert_eq!(field_hint(&RecorderPhase::Listening { held: keys.clone() }), None);
    assert_eq!(field_hint(&RecorderPhase::Refused { keys, message: "taken".to_owned() }), None);
}

#[test]
fn every_phase_builds_in_both_layouts_appearances_and_motion_settings() {
    use crate::theme::DensityProfile;
    let idle = ShortcutRecorderState::new(Some(chord("alt+space")));
    let mut listening = idle.clone();
    listening.begin();
    let mut refused = idle.clone();
    refused.begin();
    refused.finish_validation(Some(chord("mod+k")), Err(ShortcutRejection::Message("taken".to_owned())));
    assert!(matches!(RecorderPhase::of(&refused), RecorderPhase::Refused { .. }));
    for dark in [false, true] {
        for reduced in [false, true] {
            let p = Paint::new(dark, DensityProfile::Utility, 2.0).with_reduced_motion(reduced);
            for state in [&idle, &listening, &refused] {
                let recorder = || ShortcutRecorder::new("r", state, |s: &mut ShortcutRecorderState| s);
                let _ = recorder().build(p);
                let _ = recorder().field(220.0).reset_to_spec("mod+j").clearable(true).build(p);
            }
        }
    }
}

/// Two inline recorders side by side, in a window where a click never lights a focus ring.
struct Pair {
    a: ShortcutRecorderState,
    b: ShortcutRecorderState,
}

fn pair_view(s: &Pair, cx: &mut rune::Cx<Pair>) -> El {
    cx.keyboard_focus_only();
    let p = Paint::new(true, crate::theme::DensityProfile::Utility, 2.0);
    row()
        .key("root")
        .padding(24.0)
        .gap(48.0)
        .child(ShortcutRecorder::new("rec-a", &s.a, |s: &mut Pair| &mut s.a).label("A").build(p))
        .child(ShortcutRecorder::new("rec-b", &s.b, |s: &mut Pair| &mut s.b).label("B").build(p))
}

fn pair() -> rune::Runtime<Pair> {
    let state = Pair { a: ShortcutRecorderState::new(Some(chord("alt+space"))), b: ShortcutRecorderState::new(None) };
    let mut rt = rune::Runtime::new(state, pair_view, (640.0, 160.0), rune::Env::new(true, 2.0));
    rt.frame(0.0);
    rt
}

#[test]
fn a_click_focuses_the_recorder_so_only_one_listens_and_escape_reaches_it() {
    let mut rt = pair();
    rt.click("rec-a");
    rt.frame(0.016);
    assert!(rt.state.a.is_recording() && !rt.state.b.is_recording(), "A listens alone");
    assert!(rt.has_focus(), "the click focused A, even with keyboard-only focus rings");

    rt.click("rec-b");
    rt.frame(0.016);
    assert!(!rt.state.a.is_recording(), "B took focus, so A stopped listening");
    assert!(rt.state.b.is_recording(), "only B listens");
    assert_eq!(rt.state.a.shortcut(), Some(&chord("alt+space")), "A keeps its chord");

    rt.physical_input(press(PhysicalKeyCode::Escape, Mods::default()));
    rt.frame(0.016);
    assert!(!rt.state.b.is_recording(), "Escape stops B");
    assert!(!rt.state.a.is_recording());
}

#[test]
fn a_listening_inline_recorder_shows_escape_and_stays_inside_its_rail() {
    let mut rt = pair();
    let right = |rt: &rune::Runtime<Pair>, key: &str| {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect[0] + e.rect[2])
    };
    // How far the face reaches past the end of its own line.
    let bleed = |rt: &rune::Runtime<Pair>| {
        right(rt, "rec-a").expect("the face is drawn") - right(rt, "rec-a-line").expect("its line is drawn")
    };
    assert!(right(&rt, "esc").is_none(), "at rest there's nothing to cancel");
    assert!(bleed(&rt) > 0.0, "at rest the tray sits on the rail, its hover fill reaching past it");

    rt.click("rec-a");
    rt.settle_all();
    rt.frame(0.016);
    assert!(rt.state.a.is_recording());
    assert!(bleed(&rt).abs() < 0.01, "listening, the ring stays inside the rail: {}", bleed(&rt));
    let (face, esc) = (right(&rt, "rec-a").expect("the face"), right(&rt, "esc").expect("Escape's keycap shows"));
    assert!(esc < face, "Escape's cap sits inside the face's end ({esc} vs {face})");
}
