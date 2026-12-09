use super::*;
use crate::theme::DensityProfile;

#[test]
fn disabled_switch_row_sets_disabled_flag_without_panicking() {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let row = SettingsRow::new("labels", "Action labels")
        .description("Show the agent badge beside each cursor.")
        .switch(true, |_: &mut (), _| {})
        .disabled(true);
    assert!(row.disabled);
    let _el = row.build(p);
}

#[test]
fn disabled_press_row_builds_cleanly() {
    let p = Paint::new(false, DensityProfile::Utility, 2.0);
    let row = SettingsRow::new("open", "Open item").on_press(|_: &mut ()| {}).disabled(true);
    assert!(row.disabled);
    let _el = row.build(p);
}
use rune::{App, AppSpec, Cx, El, Env, Runtime, col};

#[derive(Default)]
struct Host {
    dark: bool,
    on: bool,
    flips: u32,
    opened: u32,
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let p = Paint::new(s.dark, DensityProfile::Utility, cx.env().scale);
    let sync = SettingsRow::new("sync", "Sync settings")
        .description("Keep preferences in step across devices")
        .switch(s.on, |h: &mut Host, on| {
            h.on = on;
            h.flips += 1;
        })
        .build(p);
    let more = SettingsRow::new("more", "Frequency and conflicts").link(|h: &mut Host, _| h.opened += 1).build(p);
    col().key("root").padding(20.0).child(SettingsCard::new("card").row(sync).row(more).build(p))
}

fn runtime(dark: bool) -> Runtime<Host> {
    let spec = AppSpec::new("settings", (420.0, 240.0), Host::default, view);
    let mut rt = App::new(spec).headless_runtime((420.0, 240.0), Env::new(dark, 2.0));
    rt.update(|s, _| s.dark = dark);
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
fn only_the_switch_flips_a_switch_row_never_its_words() {
    let mut rt = runtime(true);
    rt.click("sync-title");
    rt.frame(0.1);
    rt.click("line");
    rt.frame(0.2);
    assert_eq!((rt.state.on, rt.state.flips), (false, 0), "clicking the row's copy changes nothing");

    rt.click("switch");
    rt.frame(0.3);
    assert_eq!((rt.state.on, rt.state.flips), (true, 1), "clicking the switch flips it");
    rt.click("switch");
    rt.frame(0.4);
    assert_eq!((rt.state.on, rt.state.flips), (false, 2), "and flips it back");
}

#[test]
fn the_switch_carries_the_rows_name_and_the_row_stays_inert() {
    let rt = runtime(true);
    let row = info(&rt, "sync");
    assert!(!row.focusable, "the row itself takes no focus");
    assert_ne!(row.role, "switch", "the row is not the switch");
    let switch = info(&rt, "switch");
    assert_eq!(switch.role, "switch");
    assert_eq!(switch.label.as_deref(), Some("Sync settings"));
    assert!(switch.focusable, "the switch takes focus");
}

#[test]
fn a_link_row_still_presses_as_a_whole() {
    let mut rt = runtime(false);
    rt.click("more-title");
    rt.frame(0.1);
    assert_eq!(rt.state.opened, 1, "a disclosure-style row answers anywhere along it");
    let row = info(&rt, "more");
    assert_eq!(row.role, "link");
    assert!(row.focusable);
}

#[test]
fn card_dividers_run_edge_to_edge_inside_the_rim() {
    for dark in [true, false] {
        let rt = runtime(dark);
        let card = info(&rt, "card").rect;
        let sep = info(&rt, "sep1").rect;
        assert!((sep[0] - card[0]).abs() < 0.01, "dark {dark}: the divider starts at the card's edge");
        assert!((sep[2] - card[2]).abs() < 0.01, "dark {dark}: the divider spans the card");
        assert!(sep[3] <= 0.5 + 1e-3, "dark {dark}: a half-point hairline, {}", sep[3]);
        let ink = if dark { rune::Color::WHITE } else { rune::Color::BLACK }.alpha(DIVIDER_ALPHA);
        assert_eq!(info(&rt, "sep1").fill, ink, "dark {dark}: one quiet ink for every divider");
    }
}

