use rune::{App, AppSpec, Cx, El, Env, Runtime, col};

use super::*;
use crate::color::lightness;
use crate::theme::DensityProfile;

fn paints() -> [Paint; 2] {
    [Paint::new(true, DensityProfile::Utility, 2.0), Paint::new(false, DensityProfile::Utility, 2.0)]
}

#[test]
fn the_step_is_held_inside_the_flow() {
    let steps = StepIndicator::new("s", 1, 4);
    assert_eq!((steps.current(), steps.total()), (1, 4));
    let past = StepIndicator::new("s", 9, 4);
    assert_eq!(past.current(), 3, "a step past the end shows the last");
    let empty = StepIndicator::new("s", 3, 0);
    assert_eq!((empty.current(), empty.total()), (0, 1), "a flow always has a step");
    assert_eq!(empty.caption(), "Step 1 of 1");
}

#[test]
fn the_caption_counts_from_one_and_names_the_step() {
    assert_eq!(StepIndicator::new("s", 1, 4).caption(), "Step 2 of 4");
    assert_eq!(StepIndicator::new("s", 1, 4).label("Connect device").caption(), "Step 2 of 4 · Connect device");
    assert_eq!(StepIndicator::new("s", 0, 3).label("   ").caption(), "Step 1 of 3", "a blank label adds nothing");
}

#[test]
fn segments_run_done_current_upcoming() {
    let steps = StepIndicator::new("s", 2, 5);
    let states: Vec<StepState> = (0..5).map(|i| steps.state(i)).collect();
    use StepState::*;
    assert_eq!(states, [Done, Done, Current, Upcoming, Upcoming]);
    for p in paints() {
        let (done, current, upcoming) = (
            StepIndicator::segment_fill(p, Done),
            StepIndicator::segment_fill(p, Current),
            StepIndicator::segment_fill(p, Upcoming),
        );
        assert_eq!(current, p.k.c.bg_accent, "the current step is the crisp accent");
        assert!(done.a < current.a, "dark {}: done steps step back from the current one", p.dark());
        assert_eq!((done.r, done.g, done.b), (current.r, current.g, current.b), "in the same hue");
        assert!(upcoming.a <= 0.12, "dark {}: steps to come are a quiet wash", p.dark());
        assert_eq!(upcoming, surface::tint(p, UPCOMING.0, UPCOMING.1));
    }
}

#[test]
fn every_indicator_and_zone_builds_in_both_appearances() {
    for p in paints() {
        for (current, total) in [(0, 1), (0, 4), (3, 4), (7, 2)] {
            let _ = StepIndicator::new("steps", current, total).build(p);
            let _ = StepIndicator::new("steps", current, total).label("Import").build(p);
        }
        for (hovering, disabled) in [(false, false), (true, false), (false, true), (true, true)] {
            let _ = DropZone::new("drop", "Drop an export here")
                .subtitle("1PUX or CSV")
                .icon(&rune_kit::glyphs::FOLDER_OPEN)
                .hovering(hovering)
                .disabled(disabled)
                .tip("1Password 8", "File › Export › 1PUX")
                .action("Choose File…", |_: &mut Host| {})
                .build(p);
        }
        let _ = DropZone::new("bare", "Drop a file").build(p);
    }
}

#[test]
fn a_file_over_the_zone_lights_its_rim_and_washes_it_in_the_accent() {
    for p in paints() {
        let rest = DropZoneColors::of(p, false);
        let lit = DropZoneColors::of(p, true);
        assert_eq!(rest.fill, SurfaceLevel::Card.fill(p), "at rest it is the card's lifted capsule");
        assert_eq!(rest.rim, SurfaceLevel::Card.rim_over(p, rest.fill));
        assert_ne!(lit.fill, rest.fill, "dark {}", p.dark());
        assert_eq!(lit.glyph, p.k.c.icon_accent);
        let (top, bottom) = lit.rim;
        assert!(top.a > rest.rim.0.a && bottom.a > rest.rim.1.a, "dark {}: the rim lights", p.dark());
        let seen = |c: Color| lightness(rune_kit::over(c, lit.fill));
        assert!(seen(top) > seen(bottom), "dark {}: lit from above", p.dark());
        assert!((lightness(lit.fill) - lightness(rest.fill)).abs() < 0.08, "a soft wash, never a glare");
    }
    let zone = DropZone::new("d", "Drop").hovering(true);
    assert!(zone.lit());
    assert!(!DropZone::new("d", "Drop").hovering(true).disabled(true).lit(), "a disabled zone ignores a drag");
}

#[derive(Default)]
struct Host {
    picks: u32,
    hovering: bool,
    disabled: bool,
    dark: bool,
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let p = Paint::new(s.dark, DensityProfile::Utility, cx.env().scale);
    let steps = StepIndicator::new("steps", 1, 4).label("Choose a file").build(p);
    let zone = DropZone::new("import", "Drop an export here")
        .subtitle("1PUX, CSV or Bitwarden JSON")
        .hovering(s.hovering)
        .disabled(s.disabled)
        .tip("1Password 8", "File › Export › 1PUX")
        .tip("Bitwarden", "Tools › Export vault")
        .action_tx("Choose File…", |s: &mut Host, _| s.picks += 1)
        .build(p);
    col().key("root").padding(20.0).gap(16.0).child(steps).child(zone)
}

fn runtime(dark: bool) -> Runtime<Host> {
    let spec = AppSpec::new("wizard", (520.0, 520.0), Host::default, view);
    let mut rt = App::new(spec).headless_runtime((520.0, 520.0), Env::new(dark, 2.0));
    rt.update(move |s, _| s.dark = dark);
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
fn the_indicator_reads_as_a_progress_bar_with_equal_segments() {
    for dark in [true, false] {
        let rt = runtime(dark);
        let steps = info(&rt, "steps");
        assert_eq!((steps.role, steps.label.as_deref()), ("progressbar", Some("Choose a file")));
        assert_eq!(info(&rt, "caption").text.as_deref(), Some("Step 2 of 4 · Choose a file"));
        let widths: Vec<f32> = (0..4).map(|i| info(&rt, &format!("segment-{i}")).rect[2]).collect();
        assert!(widths.iter().all(|w| (w - widths[0]).abs() < 0.01 && *w > 0.0), "dark {dark}: {widths:?}");
        assert_eq!(info(&rt, "segment-0").rect[3], SEGMENT_H);
    }
}

#[test]
fn the_zone_takes_a_press_lights_on_a_drag_and_stops_when_disabled() {
    for dark in [true, false] {
        let mut rt = runtime(dark);
        let zone = info(&rt, "import");
        assert_eq!((zone.role, zone.label.as_deref()), ("group", Some("Drop an export here")));
        assert_eq!(zone.description.as_deref(), Some("1PUX, CSV or Bitwarden JSON"));
        rt.click("action");
        rt.frame(0.1);
        assert_eq!(rt.state.picks, 1, "dark {dark}: the action opens a picker");

        let rest = info(&rt, "import").fill;
        rt.update(|s, _| s.hovering = true);
        rt.frame(0.2);
        assert_ne!(info(&rt, "import").fill, rest, "dark {dark}: a file over it washes it");

        rt.update(|s, _| s.disabled = true);
        rt.frame(0.3);
        let off = info(&rt, "import");
        assert!((off.layer_opacity - DISABLED_ALPHA).abs() < 1e-6, "dark {dark}");
        assert_eq!(off.fill, rest, "dark {dark}: a disabled zone ignores the drag");
        assert!(!info(&rt, "action").focusable);
        rt.click("action");
        rt.frame(0.4);
        assert_eq!(rt.state.picks, 1, "dark {dark}: a disabled action does nothing");
    }
}

#[test]
fn every_tip_gets_a_line() {
    let rt = runtime(true);
    let tips = info(&rt, "tips");
    assert_eq!(tips.role, "list");
    assert!(info(&rt, "tip-0").rect[1] < info(&rt, "tip-1").rect[1], "one line per source, in order");
}