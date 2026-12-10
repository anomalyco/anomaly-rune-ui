use rune::machine::{Attempt, Effects};
use rune::{App, AppSpec, Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx, col};

use super::*;
use crate::button::DISABLED_ALPHA;
use crate::color::lightness;
use crate::modal::{ModalSheet, ScrimBounds};
use crate::theme::DensityProfile;

const SECS: f64 = DEFAULT_SETTLE_SECS;

fn armed_attempt(guard: &SettleGuard) -> Attempt {
    match guard.phase() {
        SettlePhase::Armed { attempt, .. } => attempt,
        other => panic!("expected an armed guard, found {other:?}"),
    }
}

#[test]
fn a_new_guard_is_idle_and_closed() {
    let guard = SettleGuard::new();
    assert_eq!(guard, SettleGuard::default());
    assert_eq!(guard.phase(), SettlePhase::Idle);
    assert!(!guard.is_ready(), "no prompt, nothing to approve");
    assert_eq!(guard.remaining(0.0), SECS);
    assert_eq!(SECS, 0.4);
}

#[test]
fn arming_asks_for_a_wake_and_settles_idle_armed_ready() {
    let mut guard = SettleGuard::new();
    let due = 10.0 + SECS;
    assert_eq!(guard.arm(10.0), Effects::one(SettleEffect::WakeAt(due)), "the caller passes this to tx.wake_at");
    assert!(matches!(guard.phase(), SettlePhase::Armed { ready_at, .. } if ready_at == due));
    assert!(!guard.tick(10.0), "never ready the instant it appears");
    assert!(!guard.tick(due - 0.001), "nor a moment before the settle ends");
    assert!(!guard.is_ready());
    assert!(guard.tick(due), "ready once the settle ends");
    assert_eq!(guard.phase(), SettlePhase::Ready);
    assert!(!guard.tick(due + 5.0), "a ready guard asks for no more frames");
    assert!(guard.is_ready());
}

#[test]
fn a_replaced_prompt_settles_again_and_the_old_timer_is_stale() {
    let mut guard = SettleGuard::new();
    let _ = guard.arm(0.0);
    let first = armed_attempt(&guard);
    let _ = guard.arm(0.3);
    let second = armed_attempt(&guard);
    assert_ne!(first, second, "every arming is a fresh attempt");
    let stale = guard.step(SettleEvent::Due { attempt: first, now: 0.5 });
    assert!(stale.is_empty());
    assert!(!guard.is_ready(), "the first prompt's timer can't open the second");
    assert!(!guard.tick(0.3 + SECS - 0.01));
    assert!(guard.tick(0.3 + SECS));

    // Re-arming a ready guard closes it again: a new question needs a new settle.
    let _ = guard.arm(5.0);
    assert!(!guard.is_ready());
    assert!(matches!(guard.phase(), SettlePhase::Armed { .. }));
}

#[test]
fn a_timer_after_reset_or_too_early_changes_nothing() {
    let mut guard = SettleGuard::new();
    let _ = guard.arm(1.0);
    let attempt = armed_attempt(&guard);
    let early = guard.step(SettleEvent::Due { attempt, now: 1.1 });
    assert!(early.is_empty() && !guard.is_ready(), "an early wake leaves it settling");
    guard.reset();
    assert_eq!(guard.phase(), SettlePhase::Idle);
    let _ = guard.step(SettleEvent::Due { attempt, now: 99.0 });
    assert_eq!(guard.phase(), SettlePhase::Idle, "a dismissed prompt's timer can't open anything");
    assert!(!guard.tick(99.0));

    let _ = guard.arm(2.0);
    assert!(guard.tick(2.0 + SECS));
    guard.reset();
    assert!(!guard.is_ready(), "reset closes a ready guard");
}

#[test]
fn remaining_counts_down_and_clamps() {
    let mut guard = SettleGuard::new();
    let _ = guard.arm(1.0);
    assert!((guard.remaining(1.1) - (SECS - 0.1)).abs() < 1e-9);
    assert_eq!(guard.remaining(1.0 + SECS + 3.0), 0.0, "never negative");
    assert_eq!(guard.remaining(0.0), SECS, "a clock behind the prompt shows the whole settle");
    assert_eq!(guard.remaining(f64::NAN), SECS);
    let _ = guard.tick(1.0 + SECS);
    assert_eq!(guard.remaining(0.0), 0.0);
}

#[test]
fn durations_are_validated_and_a_broken_clock_never_opens_it() {
    assert_eq!(SettleGuard::with_duration(1.5).remaining(0.0), 1.5);
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(SettleGuard::with_duration(bad).remaining(0.0), SECS, "{bad} keeps the default");
    }
    let mut instant = SettleGuard::with_duration(0.0);
    assert_eq!(instant.arm(5.0), Effects::one(SettleEffect::WakeAt(5.0)));
    assert!(instant.tick(5.0));

    let mut guard = SettleGuard::new();
    for now in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(guard.arm(now).is_empty());
        assert_eq!(guard.phase(), SettlePhase::Idle);
        assert!(!guard.tick(1e12));
    }
}

#[test]
fn arm_tx_arms_at_the_transaction_clock() {
    let mut guard = SettleGuard::new();
    guard.arm_tx(&mut Tx::default());
    assert!(matches!(guard.phase(), SettlePhase::Armed { .. }));
}

#[test]
fn unverified_claims_sit_lower_than_the_verified_facts_in_both_appearances() {
    for dark in [true, false] {
        let p = Paint::new(dark, DensityProfile::Utility, 2.0);
        let ground = ground_of(p, SurfaceLevel::Overlay);
        let well = rune_kit::over(rune::theme::for_blend(Color::BLACK.alpha(if dark { WELL.0 } else { WELL.1 }), ground), ground);
        let facts = SurfaceLevel::Card.fill(p);
        assert!(lightness(well) < lightness(ground), "dark {dark}: the well sinks below the sheet");
        assert!(lightness(well) < lightness(facts), "dark {dark}: the facts sit above the claims");
    }
    // Enough lines to read a reason, too few to bury the actions.
    const { assert!(WELL_LINES >= 3) };
    const { assert!(WELL_LINES <= 8) };
    assert_eq!(HAIRLINE, 0.06);
}

#[test]
fn approval_waits_for_the_settle_and_a_chosen_candidate() {
    let card = || DecisionCard::new("grant", "Allow?");
    assert!(card().can_approve(), "nothing to wait for");
    assert!(!card().settle_ready(false).can_approve());
    assert!(card().settle_ready(true).can_approve());
    let pick = || card().candidate(CandidateOption::new("a", "Personal")).candidate(CandidateOption::new("b", "Work"));
    assert!(!pick().can_approve(), "a candidate list needs a choice");
    assert!(!pick().selected(Some("gone")).can_approve(), "a stale id is no choice");
    assert!(pick().selected(Some("b")).can_approve());
    assert!(!pick().selected(Some("b")).settle_ready(false).can_approve());
}

fn full(p: Paint, ready: bool, selected: Option<&str>) -> DecisionCard {
    DecisionCard::new("grant", "Allow access to “GitHub”?")
        .subtitle("Terminal wants to read a credential.")
        .icon(&rune_kit::glyphs::LOCK, Tone::Accent)
        .status(StatusPill::new("0.4s").tabular(true).build(p))
        .facts_label("Verified by the system")
        .fact("App", "Terminal")
        .fact_mono("Process", "/usr/bin/git")
        .unverified_note("Requested by caller · Unverified", "Verified: push to the release branch")
        .candidates_label("Accounts")
        .candidate(CandidateOption::new("personal", "Personal").subtitle("me@example.com").badge("Default"))
        .candidate(CandidateOption::new("work", "Work"))
        .selected(selected)
        .footer_lead(rune::text("Remember for this app"))
        .settle_ready(ready)
}

#[test]
fn builds_every_shape_in_both_appearances_and_under_reduce_motion() {
    for dark in [false, true] {
        for reduced in [false, true] {
            let p = Paint::new(dark, DensityProfile::Vault, 2.0).with_reduced_motion(reduced);
            for (ready, selected) in [(false, None), (true, Some("work"))] {
                let _ = full(p, ready, selected).on_approve(|_: &mut Host, _| {}).on_deny(|_: &mut Host, _| {}).build(p);
                let _ = full(p, ready, selected).approve_tone(ButtonTone::Danger).level(SurfaceLevel::Floating).build(p);
            }
            let _ = DecisionCard::new("bare", "Allow?").build(p);
            let well = DecisionCard::new("custom", "Allow?").unverified_well("Unverified", rune::text("Custom"));
            let panel = well.width(ModalWidth::Medium).on_deny(|_: &mut Host, _| {}).build_for_sheet(p);
            ModalSheet::new("sheet", panel).bounds(ScrimBounds::Window).mount(p, &mut Vec::new());
        }
    }
}

#[derive(Default)]
struct Host {
    guard: SettleGuard,
    pick: Option<String>,
    approved: u32,
    denied: u32,
    dark: bool,
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let p = Paint::new(s.dark, DensityProfile::Utility, cx.env().scale);
    let card = full(p, s.guard.is_ready(), s.pick.as_deref())
        .on_select(|s: &mut Host, id, _| s.pick = Some(id))
        .on_deny(|s: &mut Host, _| s.denied += 1)
        .on_approve(|s: &mut Host, _| s.approved += 1)
        .build(p);
    col().key("root").padding(20.0).child(card)
}

fn poll(s: &mut Host, now: f64, _: &mut Tx) -> bool {
    s.guard.tick(now)
}

fn runtime(dark: bool) -> Runtime<Host> {
    let spec = AppSpec { poll: Some(poll), ..AppSpec::new("decision", (520.0, 760.0), Host::default, view) };
    let mut rt = App::new(spec).headless_runtime((520.0, 760.0), Env::new(dark, 2.0));
    rt.frame(0.0);
    rt.update(move |s, tx| {
        s.dark = dark;
        s.guard.arm_tx(tx);
    });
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
fn approve_is_armored_while_settling_and_opens_after_a_choice() {
    for dark in [true, false] {
        let mut rt = runtime(dark);
        assert!(matches!(rt.state.guard.phase(), SettlePhase::Armed { .. }), "dark {dark}");
        rt.click("approve");
        rt.frame(0.1);
        assert_eq!(rt.state.approved, 0, "dark {dark}: a press in the first moment is ignored");
        let approve = info(&rt, "approve");
        assert!(!approve.focusable && (approve.layer_opacity - DISABLED_ALPHA).abs() < 1e-6);
        assert_eq!(approve.description.as_deref(), Some("Available in a moment."));

        rt.frame(SECS + 0.05);
        rt.frame(SECS + 0.1);
        assert!(rt.state.guard.is_ready(), "dark {dark}: the poll hook settles it");
        rt.click("approve");
        rt.frame(SECS + 0.2);
        assert_eq!(rt.state.approved, 0, "dark {dark}: still no account chosen");

        rt.click(&candidate_key("grant", 1));
        rt.frame(SECS + 0.3);
        assert_eq!(rt.state.pick.as_deref(), Some("work"), "dark {dark}");
        rt.click("approve");
        rt.frame(SECS + 0.4);
        assert_eq!(rt.state.approved, 1, "dark {dark}: settled and chosen, approve goes through");
        assert_eq!(rt.state.denied, 0);
        rt.click("deny");
        rt.frame(SECS + 0.5);
        assert_eq!(rt.state.denied, 1, "deny never waits");
    }
}

#[test]
fn the_card_says_what_is_verified_and_what_is_only_claimed() {
    let rt = runtime(true);
    let card = info(&rt, "grant");
    assert_eq!((card.role, card.label.as_deref()), ("alertdialog", Some("Allow access to “GitHub”?")));
    assert_eq!(info(&rt, "title").level, Some(1));
    let facts = info(&rt, "facts");
    assert_eq!((facts.role, facts.label.as_deref()), ("list", Some("Verified by the system")));
    assert_eq!(info(&rt, "fact-1").label.as_deref(), Some("Process: /usr/bin/git"));
    let well = info(&rt, "unverified");
    assert_eq!((well.role, well.label.as_deref()), ("note", Some("Requested by caller · Unverified")));
    assert!(lightness(well.fill) != lightness(facts.fill), "claims never wear the facts' material");
    let group = info(&rt, "candidates");
    assert_eq!((group.role, group.label.as_deref()), ("radiogroup", Some("Accounts")));
    let first = info(&rt, &candidate_key("grant", 0));
    assert_eq!((first.role, first.label.as_deref()), ("radio", Some("Personal, me@example.com")));
    assert!(first.focusable, "a choice is reachable from the keyboard");
    assert!(info(&rt, "footer-rule").rect[3] <= 0.5 + 1e-6, "a half-point hairline");
}

#[test]
fn arrows_move_the_choice_and_escape_denies() {
    let mut rt = runtime(true);
    rt.click(&candidate_key("grant", 0));
    rt.frame(0.1);
    assert_eq!(rt.state.pick.as_deref(), Some("personal"));
    rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
    rt.frame(0.2);
    assert_eq!(rt.state.pick.as_deref(), Some("work"));
    rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
    rt.frame(0.3);
    assert_eq!(rt.state.pick.as_deref(), Some("personal"), "the arrows wrap");
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(0.4);
    assert_eq!(rt.state.denied, 1, "Escape gives the safe answer");
    assert_eq!(rt.state.approved, 0);
}

#[test]
fn a_selected_candidate_is_tinted_with_the_accent() {
    let mut rt = runtime(false);
    let before = info(&rt, &candidate_key("grant", 1)).fill;
    rt.click(&candidate_key("grant", 1));
    rt.frame(0.1);
    let after = info(&rt, &candidate_key("grant", 1)).fill;
    assert!(after.a > before.a, "selection washes the row: {before:?} -> {after:?}");
}
#[test]
fn the_fact_label_column_fits_its_labels_within_the_range() {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let (min, max) = FACT_LABEL_RANGE;
    let card = |labels: &[&str]| labels.iter().fold(DecisionCard::new("c", "Allow?"), |card, label| card.fact(*label, "value"));
    assert_eq!(card(&[]).fact_label_width(p), 104.0, "nothing to measure keeps the old column");
    let short = card(&["App"]).fact_label_width(p);
    assert_eq!(short, min, "a short label never wastes the row: {short}");
    let medium = card(&["App", "Requested by"]).fact_label_width(p);
    assert!(medium > min && medium < max, "the widest label sets the column: {medium}");
    let measured = rune::text::measure("Requested by", &[], p.description(), None).0.ceil();
    assert_eq!(medium, measured, "measured in the labels' own type");
    let long = card(&["App", "Certificate fingerprint of the signing team"]).fact_label_width(p);
    assert_eq!(long, max, "a very long label is held at the widest column and truncates: {long}");
    assert!(short < medium && medium < long);
}

#[test]
fn the_fact_label_column_is_laid_out_at_the_measured_width() {
    let rt = runtime(true);
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let want = DecisionCard::new("c", "t").fact("App", "x").fact_mono("Process", "y").fact_label_width(p);
    let label = rt.elements().into_iter().find(|e| e.path.ends_with("fact-0/label"));
    let Some(label) = label else { panic!("no fact label") };
    assert!((label.rect[2] - want).abs() < 0.01, "{} vs {want}", label.rect[2]);
}

#[derive(Default)]
struct Footer {
    approved: u32,
    denied: u32,
    timed: u32,
    armed: u32,
    unfocused: bool,
    guard: SettleGuard,
}

fn footer_view(s: &Footer, cx: &mut Cx<Footer>) -> El {
    let p = Paint::new(true, DensityProfile::Utility, cx.env().scale);
    let timed = crate::button::Button::new("Allow 15 min").key("allow-15").on_press(|s: &mut Footer| s.timed += 1).build(p);
    let card = DecisionCard::new("grant", "Allow?")
        .fact("App", "Terminal")
        .extra_action(timed)
        .settle_ready(s.guard.is_ready())
        .unfocused(s.unfocused)
        .on_focus_arm(|s: &mut Footer, tx| {
            s.armed += 1;
            s.unfocused = false;
            s.guard.arm_tx(tx);
        })
        .on_deny(|s: &mut Footer, _| s.denied += 1)
        .on_approve(|s: &mut Footer, _| s.approved += 1)
        .build(p);
    col().key("root").padding(20.0).child(card)
}

fn footer_poll(s: &mut Footer, now: f64, _: &mut Tx) -> bool {
    s.guard.tick(now)
}

fn footer_runtime(unfocused: bool) -> Runtime<Footer> {
    let spec = AppSpec { poll: Some(footer_poll), ..AppSpec::new("footer", (520.0, 480.0), Footer::default, footer_view) };
    let mut rt = App::new(spec).headless_runtime((520.0, 480.0), Env::new(true, 2.0));
    rt.update(move |s, tx| {
        s.unfocused = unfocused;
        if !unfocused {
            s.guard.arm_tx(tx);
        }
    });
    rt.frame(0.0);
    rt
}

fn footer_info(rt: &Runtime<Footer>, key: &str) -> rune::ElementInfo {
    match rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)) {
        Some(found) => found,
        None => panic!("no element keyed {key}"),
    }
}

#[test]
fn a_third_footer_action_sits_between_deny_and_approve() {
    let mut rt = footer_runtime(false);
    let (deny, extra, approve) = (footer_info(&rt, "deny"), footer_info(&rt, "allow-15"), footer_info(&rt, "approve"));
    assert!(deny.rect[0] < extra.rect[0] && extra.rect[0] < approve.rect[0], "Deny · Allow 15 min · Approve");
    assert!((deny.rect[1] - extra.rect[1]).abs() < 0.01 && (extra.rect[1] - approve.rect[1]).abs() < 0.01, "one row");
    rt.click("allow-15");
    rt.frame(0.1);
    assert_eq!((rt.state.timed, rt.state.approved, rt.state.denied), (1, 0, 0), "it answers itself, never approve");
    rt.frame(SECS + 0.05);
    rt.frame(SECS + 0.1);
    rt.click("approve");
    rt.frame(SECS + 0.2);
    assert_eq!((rt.state.timed, rt.state.approved), (1, 1), "approve still works beside it");

    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let only = DecisionCard::new("x", "Allow?").extra_actions([rune::text("a"), rune::text("b")]);
    let _ = only.build(p);
}

#[test]
fn an_unfocused_press_on_approve_focuses_and_arms_instead_of_answering() {
    let mut rt = footer_runtime(true);
    assert_eq!(rt.state.guard.phase(), SettlePhase::Idle, "an unfocused prompt hasn't armed");
    let approve = footer_info(&rt, "approve");
    assert!(approve.focusable && (approve.layer_opacity - 1.0).abs() < 1e-6, "pressable, never dimmed while unfocused");
    assert_eq!(approve.description.as_deref(), Some("Activates the prompt first."));
    rt.click("approve");
    rt.frame(0.1);
    assert_eq!((rt.state.armed, rt.state.approved), (1, 0), "the first press arms, it never approves");
    assert!(matches!(rt.state.guard.phase(), SettlePhase::Armed { .. }));
    let settling = footer_info(&rt, "approve");
    assert!(!settling.focusable, "focused now, the settle guard holds approve off");
    rt.click("approve");
    rt.frame(0.15);
    assert_eq!((rt.state.armed, rt.state.approved), (1, 0), "nor a second press inside the settle");
    rt.frame(0.1 + SECS + 0.05);
    rt.frame(0.1 + SECS + 0.1);
    rt.click("approve");
    rt.frame(0.1 + SECS + 0.2);
    assert_eq!((rt.state.armed, rt.state.approved), (1, 1), "after the settle, approve answers");
}

#[test]
fn unfocused_without_an_arm_handler_changes_nothing() {
    let card = || DecisionCard::new("c", "Allow?").settle_ready(false).on_approve(|_: &mut Footer, _| {});
    assert!(!card().unfocused(true).arms_on_approve());
    assert!(!card().on_focus_arm(|_: &mut Footer, _| {}).arms_on_approve(), "focused, the handler sleeps");
    assert!(card().unfocused(true).on_focus_arm(|_: &mut Footer, _| {}).arms_on_approve());
    assert!(card().arm_on_unfocused_approve(|_: &mut Footer, _| {}).arms_on_approve());
    assert!(!card().unfocused(true).can_approve(), "can_approve still follows the settle");
}
