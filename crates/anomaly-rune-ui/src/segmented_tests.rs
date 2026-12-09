use rune::{App, AppSpec, Cx, Direction, El, Env, Key, KeyEvent, Mods, Runtime, col};

use super::*;
use crate::theme::{DensityProfile, Paint};

const DENSITIES: [&str; 3] = ["Utility", "Vault", "Workspace"];

fn paint(dark: bool) -> Paint {
    Paint::new(dark, DensityProfile::Utility, 2.0)
}

fn plain(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

fn at(from: Option<usize>, key: Key) -> Option<usize> {
    step(from, 3, &plain(key), Direction::Ltr)
}

#[test]
fn arrows_walk_and_wrap_home_and_end_jump() {
    assert_eq!(at(Some(0), Key::Right), Some(1));
    assert_eq!(at(Some(2), Key::Right), Some(0), "wraps past the end");
    assert_eq!(at(Some(0), Key::Left), Some(2), "wraps past the start");
    assert_eq!(at(Some(1), Key::Down), Some(2));
    assert_eq!(at(Some(1), Key::Up), Some(0));
    assert_eq!(at(Some(1), Key::Home), Some(0));
    assert_eq!(at(Some(0), Key::End), Some(2));
    assert_eq!(at(None, Key::Right), Some(0), "nothing selected: the first");
    assert_eq!(at(None, Key::Left), Some(2), "nothing selected: the last");
}

#[test]
fn space_and_return_pick_the_focused_segment() {
    assert_eq!(at(Some(1), Key::Enter), Some(1));
    assert_eq!(at(Some(2), Key::Text(" ".into())), Some(2));
    assert_eq!(at(None, Key::Enter), Some(0));
}

#[test]
fn right_to_left_mirrors_the_horizontal_arrows_only() {
    let rtl = |key| step(Some(1), 3, &plain(key), Direction::Rtl);
    assert_eq!(rtl(Key::Right), Some(0));
    assert_eq!(rtl(Key::Left), Some(2));
    assert_eq!(rtl(Key::Down), Some(2));
    assert_eq!(rtl(Key::Home), Some(0));
}

#[test]
fn shortcuts_other_keys_and_empty_controls_pass_through() {
    let cmd = KeyEvent { key: Key::Right, mods: Mods { cmd: true, ..Mods::default() } };
    assert_eq!(step(Some(0), 3, &cmd, Direction::Ltr), None, "⌘→ belongs to the window");
    assert_eq!(at(Some(0), Key::Tab), None, "Tab leaves the group");
    assert_eq!(at(Some(0), Key::Text("a".into())), None);
    assert_eq!(step(None, 0, &plain(Key::Right), Direction::Ltr), None);
}

#[test]
fn out_of_range_selection_selects_nothing() {
    let s = Segmented::new("s", &DENSITIES, Some(7));
    assert_eq!(s.selected, None);
    let _ = s.build(paint(true));
}

#[test]
fn fit_sizes_each_segment_to_its_label() {
    let p = paint(true);
    let s = Segmented::new("s", &DENSITIES, Some(0)).fit();
    let needs = s.needs(p);
    let tracks = s.tracks(p);
    for (need, track) in needs.iter().zip(&tracks) {
        assert_eq!((track.min, track.share), (*need, 0.0));
    }
    assert!(needs[2] > needs[1], "Workspace is wider than Vault");
    assert!(needs.iter().all(|&n| n > 2.0 * p.m.segment_px), "every label has ink");
}

#[test]
fn a_fixed_width_shares_equally_and_never_cuts_a_label_it_can_hold() {
    let p = paint(false);
    let s = Segmented::new("s", &DENSITIES, Some(1)).width(Some(320.0));
    assert!(s.labels_fit(p));
    for (need, track) in s.needs(p).iter().zip(s.tracks(p)) {
        assert_eq!((track.min, track.share), (*need, 1.0));
    }
    let cramped = Segmented::new("s", &DENSITIES, Some(1)).width(Some(60.0));
    assert!(!cramped.labels_fit(p));
    assert!(cramped.tracks(p).iter().all(|t| t.min == 0.0 && t.share == 1.0), "cut evenly, never overflow");
    let fill = Segmented::new("s", &DENSITIES, Some(1)).width(None);
    assert!(fill.labels_fit(p) && fill.tracks(p).iter().all(|t| t.min == 0.0 && t.share == 1.0));
    let nonsense = Segmented::new("s", &DENSITIES, Some(1)).width(Some(f32::NAN));
    assert_eq!(nonsense.width, Width::Fit);
}

#[test]
fn compact_holds_every_density_name_in_the_narrowest_sidebar_in_every_profile() {
    for profile in DensityProfile::ALL {
        for dark in [false, true] {
            let p = Paint::new(dark, profile, 2.0);
            let room = crate::SidebarState::new(crate::SIDEBAR_MIN).room(p);
            let s = Segmented::new("density", &DENSITIES, Some(0)).width(Some(room)).compact(true);
            assert!(s.labels_fit(p), "{profile:?} dark {dark}: {:?}", s.needs(p));
            let loose = Segmented::new("density", &DENSITIES, Some(0)).width(Some(room));
            assert!(loose.needs(p).iter().sum::<f32>() > s.needs(p).iter().sum::<f32>());
        }
    }
}

#[test]
fn builds_every_shape_in_both_appearances_and_under_reduce_motion() {
    for dark in [false, true] {
        for reduced in [false, true] {
            let p = paint(dark).with_reduced_motion(reduced);
            for selected in [None, Some(0), Some(2)] {
                let _ = Segmented::new("a", &DENSITIES, selected).build(p);
                let _ = Segmented::new("b", &DENSITIES, selected).width(Some(240.0)).label("Density").build(p);
                let _ = Segmented::new("c", &DENSITIES, selected).width(None).compact(true).build(p);
                let _ = Segmented::new("d", &DENSITIES, selected)
                    .on_pick(|s: &mut Host, i, _| s.selected = i)
                    .build(p);
            }
            let _ = Segmented::new("e", &[] as &[&str], None).build(p);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// In a window: where the pill is drawn, how it travels, and what the keyboard does.

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Equal,
    Fit,
    Compact,
}

struct Host {
    selected: usize,
    shape: Shape,
    dark: bool,
    reduced: bool,
    off: Option<usize>,
    disabled: bool,
}

fn init() -> Host {
    Host { selected: 0, shape: Shape::Equal, dark: true, reduced: false, off: None, disabled: false }
}

fn view(s: &Host, _: &mut Cx<Host>) -> El {
    let p = Paint::new(s.dark, DensityProfile::Utility, 2.0).with_reduced_motion(s.reduced);
    let control = Segmented::new("seg", &DENSITIES, Some(s.selected)).label("Density");
    let control = match s.shape {
        Shape::Equal => control.width(Some(300.0)),
        Shape::Fit => control.fit(),
        Shape::Compact => control.width(Some(180.0)).compact(true),
    };
    let control = control.disabled(s.disabled).segment_help(1, "Kept for the fastest profile");
    let control = match s.off {
        Some(off) => control.segment_disabled(off, true),
        None => control,
    };
    let control = control.on_pick(|s: &mut Host, i, _| s.selected = i);
    col().key("root").padding(20.0).child(control.build(p))
}

fn window(set: impl FnOnce(&mut Host)) -> Runtime<Host> {
    let size = (420.0, 120.0);
    let mut rt = App::new(AppSpec::new("Segmented", size, init, view)).headless_runtime(size, Env::new(true, 2.0));
    rt.update(|s, _| set(s));
    rt.frame(0.0);
    rt
}

fn rect(rt: &Runtime<Host>, key: &str) -> [f32; 4] {
    rt.presented(key).map(|(r, _)| r).unwrap_or_else(|| panic!("{key} is drawn"))
}

fn close(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5)
}

#[test]
fn the_pill_sits_exactly_on_its_segment_from_the_first_frame() {
    for shape in [Shape::Equal, Shape::Fit, Shape::Compact] {
        for selected in 0..3 {
            let rt = window(|s| (s.shape, s.selected) = (shape, selected));
            let (pill, seg) = (rect(&rt, "seg-pill"), rect(&rt, &format!("seg-{selected}")));
            assert!(close(pill, seg), "shape {} #{selected}: pill {pill:?} segment {seg:?}", shape as u8);
        }
    }
}

#[test]
fn equal_segments_share_the_width_and_fit_segments_hug_their_labels() {
    let rt = window(|s| s.shape = Shape::Equal);
    let widths = (0..3).map(|i| rect(&rt, &format!("seg-{i}"))[2]).collect::<Vec<_>>();
    assert!(widths.iter().all(|w| (w - widths[0]).abs() < 0.5), "equal: {widths:?}");
    assert!((widths.iter().sum::<f32>() - (300.0 - 2.0 * INSET)).abs() < 0.5);

    let rt = window(|s| s.shape = Shape::Fit);
    let fit = (0..3).map(|i| rect(&rt, &format!("seg-{i}"))[2]).collect::<Vec<_>>();
    assert!(fit[2] > fit[1] && fit[0] > fit[1], "fit hugs Utility, Vault and Workspace: {fit:?}");

    let rt = window(|s| s.shape = Shape::Compact);
    assert!((rect(&rt, "seg")[2] - 180.0).abs() < 0.5, "compact keeps its 180 pt");
}

#[test]
fn a_click_glides_the_pill_stretching_ahead_then_settling_whole() {
    let mut rt = window(|s| s.shape = Shape::Equal);
    let start = rect(&rt, "seg-pill");
    rt.click("seg-2");
    assert_eq!(rt.state.selected, 2);
    rt.frame(0.06);
    let mid = rect(&rt, "seg-pill");
    let target = rect(&rt, "seg-2");
    assert!(mid[0] > start[0] && mid[0] < target[0], "under way: {mid:?}");
    assert!(mid[2] > start[2] + 2.0, "the leading edge runs ahead, so it stretches: {mid:?} from {start:?}");
    rt.frame(2.0);
    assert!(close(rect(&rt, "seg-pill"), target), "settles on the segment");
}

#[test]
fn the_stretch_is_unmistakable_mid_flight() {
    let mut rt = window(|s| s.shape = Shape::Equal);
    let start = rect(&rt, "seg-pill");
    rt.click("seg-2");
    let travel = rect(&rt, "seg-2")[0] - start[0];
    let mut widest = 0.0f32;
    for at in 1..=60 {
        rt.frame(at as f64 / 120.0);
        widest = widest.max(rect(&rt, "seg-pill")[2] - start[2]);
    }
    // Crossing two segments, the lead runs well ahead of the trail: a stretch the eye catches
    // at 120 Hz, a quarter of the way across at its widest.
    assert!(widest > 2.0 && widest > 0.25 * travel, "stretches by {widest:.1} pt over {travel:.1} pt of travel");
}

#[test]
fn the_dark_pill_reads_clearly_in_its_groove() {
    use crate::color::lightness;
    let p = paint(true);
    let card = p.k.c.bg_base;
    let groove = rune_kit::over(Color::BLACK.alpha(0.24), card);
    let pill = rune_kit::over(Color::WHITE.alpha(PILL_DARK), groove);
    let lift = lightness(pill) - lightness(groove);
    assert!(lift >= 0.13, "the pill stands {lift:.3} above its groove");
    // A crisp catch-light, never a stripe.
    const { assert!(PILL_GLINT_DARK > 0.06 && PILL_GLINT_DARK < PILL_DARK) };
}

#[test]
fn keys_land_the_pill_in_the_frame_they_are_pressed() {
    let mut rt = window(|s| s.shape = Shape::Fit);
    rt.key(plain(Key::Tab));
    rt.frame(0.1);
    let steps = [(Key::Right, 1), (Key::End, 2), (Key::Right, 0), (Key::Left, 2), (Key::Home, 0), (Key::Down, 1)];
    for (n, (key, expect)) in steps.into_iter().enumerate() {
        rt.key(plain(key.clone()));
        // The very next frame, a sixtieth of a second on: already there.
        rt.frame(0.2 + n as f64 * 0.5 + 1.0 / 60.0);
        assert_eq!(rt.state.selected, expect, "{key:?}");
        let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
        assert_eq!(focused, Some(format!("seg-{expect}")), "{key:?}: focus follows the pick");
        let (pill, seg) = (rect(&rt, "seg-pill"), rect(&rt, &format!("seg-{expect}")));
        assert!(close(pill, seg), "{key:?}: no glide for the keyboard, {pill:?} vs {seg:?}");
    }
}

#[test]
fn reduce_motion_lands_a_click_at_once() {
    let mut rt = window(|s| s.reduced = true);
    rt.click("seg-1");
    rt.frame(0.02);
    assert!(close(rect(&rt, "seg-pill"), rect(&rt, "seg-1")));
}

#[test]
fn it_reads_as_a_named_radio_group_in_light_and_dark() {
    for dark in [false, true] {
        let rt = window(|s| s.dark = dark);
        let elements = rt.elements();
        let group = elements.iter().find(|e| e.key.as_deref() == Some("seg")).expect("the group is in the tree");
        assert_eq!((group.role, group.label.as_deref()), ("radiogroup", Some("Density")));
        for (i, name) in DENSITIES.iter().enumerate() {
            let key = format!("seg-{i}");
            let seg = elements.iter().find(|e| e.key.as_deref() == Some(key.as_str())).expect("segment");
            assert_eq!(seg.role, "radio", "{key}");
            assert_eq!(seg.label.as_deref(), Some(*name));
        }
    }
}
#[test]
fn arrows_and_home_end_step_over_the_segments_that_are_off() {
    let on = [true, false, true];
    let at = |from, key| step_enabled(from, &on, &plain(key), Direction::Ltr);
    assert_eq!(at(Some(0), Key::Right), Some(2), "the off middle segment is stepped over");
    assert_eq!(at(Some(2), Key::Right), Some(0), "and still wraps past it");
    assert_eq!(at(Some(2), Key::Left), Some(0));
    assert_eq!(at(Some(1), Key::Right), Some(2), "from an off segment, the next that's on");
    assert_eq!(at(Some(1), Key::Enter), None, "Space or Return on an off segment picks nothing");
    assert_eq!(at(Some(0), Key::Enter), Some(0));

    // The ends are the first and last segments that are on.
    let tail = [true, true, false];
    assert_eq!(step_enabled(Some(0), &tail, &plain(Key::End), Direction::Ltr), Some(1));
    assert_eq!(step_enabled(Some(1), &tail, &plain(Key::Home), Direction::Ltr), Some(0));
    let head = [false, true, true];
    assert_eq!(step_enabled(Some(1), &head, &plain(Key::Home), Direction::Ltr), Some(1));
    assert_eq!(step_enabled(Some(1), &head, &plain(Key::Left), Direction::Ltr), Some(2));

    // Every segment off: nothing to land on, and the key passes on.
    let none = [false, false, false];
    for key in [Key::Right, Key::Left, Key::Home, Key::End, Key::Enter] {
        assert_eq!(step_enabled(Some(0), &none, &plain(key), Direction::Ltr), None);
    }
}

#[test]
fn out_of_range_segment_settings_change_nothing() {
    let s = Segmented::new("s", &DENSITIES, Some(0)).segment_disabled(9, true).segment_help(9, "nowhere");
    assert!(s.off.is_empty() && s.help.is_empty());
    assert!(s.on(0));
    let _ = s.build(paint(true));
}

#[test]
fn an_off_segment_ignores_the_pointer_and_the_keys() {
    let mut rt = window(|s| s.off = Some(1));
    let off = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("seg-1")).expect("the segment is drawn");
    assert!(!off.focusable, "an off segment leaves the Tab order");
    assert!(off.layer_opacity < 0.6, "it steps back from the light: {}", off.layer_opacity);

    rt.click("seg-1");
    rt.frame(0.1);
    assert_eq!(rt.state.selected, 0, "a click on an off segment picks nothing");

    rt.key(plain(Key::Tab));
    rt.frame(0.1);
    rt.key(plain(Key::Right));
    rt.frame(0.1);
    assert_eq!(rt.state.selected, 2, "the arrow steps over the off segment");
    let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
    assert_eq!(focused, Some("seg-2".to_owned()), "focus never sits on an off segment");
}

#[test]
fn a_disabled_control_keeps_its_value_but_answers_nothing() {
    let mut rt = window(|s| s.disabled = true);
    let group = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("seg")).expect("the group is drawn");
    assert_eq!(group.role, "radiogroup");
    for key in ["seg-0", "seg-1", "seg-2"] {
        let seg = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).expect("a segment is drawn");
        assert!(!seg.focusable, "{key} is not reachable");
    }
    assert!(rect(&rt, "seg-pill")[2] > 0.0, "the value stays visible");

    rt.click("seg-2");
    rt.frame(0.1);
    assert_eq!(rt.state.selected, 0, "a click picks nothing");
    rt.key(plain(Key::Tab));
    rt.frame(0.1);
    let focused = rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key);
    assert_ne!(focused, Some("seg-0".to_owned()), "Tab skips a disabled control");
    rt.key(plain(Key::Right));
    rt.frame(0.1);
    assert_eq!(rt.state.selected, 0, "the arrow keys do nothing");
}

#[test]
fn a_segments_help_is_read_as_its_description() {
    let rt = window(|_| {});
    let seg = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("seg-1")).expect("the segment is drawn");
    assert_eq!(seg.help.as_deref(), Some("Kept for the fastest profile"), "a tooltip for a narrow column");
    assert_eq!(seg.description.as_deref(), Some("Kept for the fastest profile"));
    let plain = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("seg-0")).expect("the segment is drawn");
    assert_eq!((plain.help.as_deref(), plain.description.as_deref()), (None, None));
}