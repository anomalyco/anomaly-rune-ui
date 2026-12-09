use rune::{App, AppSpec, Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx, col};

use super::*;
use crate::theme::{DensityProfile, Paint};

#[derive(Default)]
struct Host {
    confirm: ConfirmState,
    deleted: u32,
    dark: bool,
}

fn button(state: ConfirmState) -> ConfirmButton<Host> {
    ConfirmButton::new("delete", "Delete", state, |h: &mut Host| &mut h.confirm)
}

fn armed_at(now: f64) -> ConfirmState {
    let mut state = ConfirmState::Idle;
    state.arm(now, &mut Tx::default());
    state
}

#[test]
fn rests_until_pressed() {
    let state = ConfirmState::default();
    assert_eq!(state, ConfirmState::Idle);
    assert!(!state.is_armed());
}

#[test]
fn first_press_arms_and_second_confirms_then_rests() {
    let mut state = ConfirmState::Idle;
    let mut tx = Tx::default();
    assert!(!state.press(10.0, &mut tx), "the first press only asks");
    assert_eq!(state, ConfirmState::Armed { until: 10.0 + ARMED_SECS });
    assert!(state.press(11.5, &mut tx), "a second press inside the window confirms");
    assert_eq!(state, ConfirmState::Idle, "confirming rests the button");
    assert!(!state.press(12.0, &mut tx), "the next press asks again");
    assert!(state.is_armed());
}

#[test]
fn arming_lasts_exactly_the_window() {
    let mut state = armed_at(2.0);
    assert!(!state.tick(2.0 + ARMED_SECS - 0.001), "still waiting just before the deadline");
    assert!(state.is_armed());
    assert!(state.tick(2.0 + ARMED_SECS), "relaxes at the deadline");
    assert_eq!(state, ConfirmState::Idle);
    assert!(!state.tick(100.0), "an idle button never asks for a frame");
}

#[test]
fn a_late_second_press_asks_again_instead_of_confirming() {
    let mut state = armed_at(0.0);
    let mut tx = Tx::default();
    assert!(!state.press(ARMED_SECS + 0.5, &mut tx), "a stale question is never confirmed");
    assert_eq!(state, ConfirmState::Armed { until: 2.0 * ARMED_SECS + 0.5 });
}

#[test]
fn ticking_idle_changes_nothing() {
    let mut state = ConfirmState::Idle;
    for now in [0.0, 1.0, 1e9, f64::INFINITY] {
        assert!(!state.tick(now));
        assert_eq!(state, ConfirmState::Idle);
    }
}

#[test]
fn disarm_reports_whether_it_was_armed() {
    let mut state = armed_at(0.0);
    assert!(state.disarm(), "Escape on an armed button changes what shows");
    assert!(!state.disarm(), "and on a resting one does nothing");
    assert_eq!(state, ConfirmState::Idle);
}

#[test]
fn the_armed_label_asks_with_the_verb() {
    assert_eq!(button(ConfirmState::Idle).armed_label(), "Confirm delete?");
    let reset = ConfirmButton::new("reset", "Reset…", ConfirmState::Idle, |h: &mut Host| &mut h.confirm);
    assert_eq!(reset.armed_label(), "Confirm reset?");
    let keys = ConfirmButton::new("keys", "SSH keys", ConfirmState::Idle, |h: &mut Host| &mut h.confirm);
    assert_eq!(keys.armed_label(), "Confirm SSH keys?", "an acronym keeps its capitals");
    assert_eq!(button(ConfirmState::Idle).confirm_label("Really?").armed_label(), "Really?");
}

#[test]
fn the_morph_never_overshoots() {
    assert_eq!(MORPH.bounce, 0.0);
}

#[test]
fn builds_every_state_in_both_appearances_and_under_reduce_motion() {
    for dark in [false, true] {
        for reduced in [false, true] {
            let p = Paint::new(dark, DensityProfile::Utility, 2.0).with_reduced_motion(reduced);
            for state in [ConfirmState::Idle, armed_at(0.0)] {
                let _ = button(state).build(p);
                let _ = button(state).danger_at_rest(true).build(p);
                let _ = button(state).disabled(true).build(p);
            }
        }
    }
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let p = Paint::new(s.dark, DensityProfile::Utility, cx.env().scale);
    let delete = button(s.confirm).on_confirm(|h: &mut Host, _| h.deleted += 1).build(p);
    col().key("root").padding(20.0).child(delete)
}

fn poll(s: &mut Host, now: f64, _: &mut Tx) -> bool {
    s.confirm.tick(now)
}

fn runtime() -> Runtime<Host> {
    let spec = AppSpec { poll: Some(poll), ..AppSpec::new("confirm", (320.0, 120.0), Host::default, view) };
    let mut rt = App::new(spec).headless_runtime((320.0, 120.0), Env::new(true, 2.0));
    rt.frame(0.0);
    rt
}

#[test]
fn pressing_twice_runs_the_action_once() {
    let mut rt = runtime();
    rt.click("delete");
    rt.frame(0.1);
    assert!(rt.state.confirm.is_armed(), "the first press arms");
    assert_eq!(rt.state.deleted, 0, "and deletes nothing");
    rt.click("delete");
    rt.frame(0.2);
    assert_eq!(rt.state.deleted, 1, "the second press confirms");
    assert!(!rt.state.confirm.is_armed(), "and rests the button");
}

#[test]
fn escape_disarms_an_armed_button() {
    let mut rt = runtime();
    rt.click("delete");
    rt.frame(0.1);
    assert!(rt.state.confirm.is_armed());
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(0.2);
    assert!(!rt.state.confirm.is_armed(), "Escape backs out of the question");
    assert_eq!(rt.state.deleted, 0);
}

#[test]
fn an_unanswered_question_relaxes_on_its_own() {
    let mut rt = runtime();
    rt.click("delete");
    rt.frame(0.1);
    assert!(rt.state.confirm.is_armed());
    rt.frame(0.1 + ARMED_SECS + 0.1);
    rt.frame(0.1 + ARMED_SECS + 0.2);
    assert!(!rt.state.confirm.is_armed(), "the poll hook relaxes it after the window");
    assert_eq!(rt.state.deleted, 0);
}