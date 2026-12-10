use rune::{Key, KeyEvent, Mods};
use rune_kit::TextInput;

use super::rank::{ALIAS, ALIAS_EXACT};
use super::*;

fn titles<'a>(items: &'a [PaletteItem], hits: &[Hit]) -> Vec<&'a str> {
    hits.iter().map(|h| items[h.item].title.as_str()).collect()
}

fn items() -> Vec<PaletteItem> {
    vec![
        PaletteItem::new("general", "General", "Go to").aliases(&["prefs", "preferences"]),
        PaletteItem::new("shortcuts", "Shortcuts", "Go to").aliases(&["keys", "hotkeys"]),
        PaletteItem::new("permissions", "Permissions", "Go to"),
        PaletteItem::new("dark", "Dark appearance", "Appearance"),
        PaletteItem::new("light", "Light appearance", "Appearance"),
        PaletteItem::new("form", "Open form modal", "Modals").subtitle("Medium · 560"),
        PaletteItem::new("confirm", "Open confirmation modal", "Modals").subtitle("Narrow · 460"),
        PaletteItem::new("updates", "Check for updates", "About"),
    ]
}

fn key(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

fn ctrl(ch: &str) -> KeyEvent {
    KeyEvent { key: Key::Text(ch.into()), mods: Mods { ctrl: true, ..Mods::default() } }
}

#[test]
fn prefix_beats_word_beats_substring_beats_letters() {
    let none: [String; 0] = [];
    let prefix = rank("che", "Check for updates", &none).unwrap();
    let word = rank("for", "Check for updates", &none).unwrap();
    let inside = rank("eck", "Check for updates", &none).unwrap();
    let letters = rank("cfu", "Check for updates", &none).unwrap();
    assert!(prefix.score > word.score && word.score > inside.score && inside.score > letters.score);
    assert_eq!(prefix.indices, [0, 1, 2]);
    assert_eq!(word.indices, [6, 7, 8]);
    assert_eq!(inside.indices, [2, 3, 4]);
    assert_eq!(letters.indices, [0, 6, 10]);
}

#[test]
fn subsequence_prefers_word_boundaries_over_greedy_mid_word_letters() {
    let none: [String; 0] = [];
    let m = rank("md", "Open form modal", &none).unwrap();
    // Picks 'm' (10) and 'd' (12) inside "modal", not 'm' (8) at the end of "form".
    assert_eq!(m.indices, [10, 12]);
}

#[test]
fn subtitle_matches_at_fallback_tier() {
    let all = items();
    let hits = search(&all, "460", &[]);
    assert_eq!(titles(&all, &hits), ["Open confirmation modal"]);
}

#[test]
fn case_space_and_word_order_do_not_matter_but_every_word_must_match() {
    let none: [String; 0] = [];
    assert!(rank("  OPEN   form ", "Open form modal", &none).is_some());
    let apart = rank("modal form", "Open form modal", &none).unwrap();
    assert_eq!(apart.indices, [5, 6, 7, 8, 10, 11, 12, 13, 14]);
    assert!(
        rank("form open", "Open form modal", &none).unwrap().score
            < rank("open form", "Open form modal", &none).unwrap().score
    );
    assert_eq!(rank("form lock", "Open form modal", &none), None);
    assert_eq!(rank("", "Anything", &none).map(|m| m.score), Some(0));
}

#[test]
fn a_lone_letter_never_matches_scattered_and_aliases_match_unseen() {
    let none: [String; 0] = [];
    assert_eq!(rank("z", "General", &none), None);
    let all = items();
    let prefs = rank("prefs", &all[0].title, &all[0].aliases).unwrap();
    assert!(prefs.score >= ALIAS_EXACT && prefs.indices.is_empty());
    assert!(rank("pref", &all[0].title, &all[0].aliases).unwrap().score >= ALIAS);
}

#[test]
fn an_empty_search_lists_recents_then_groups_in_order() {
    let all = items();
    let mut state = PaletteState::default();
    state.record("updates");
    state.record("dark");
    let hits = state.hits(&all);
    assert_eq!(hits.len(), all.len(), "each command once");
    assert_eq!(titles(&all, &hits[..2]), ["Dark appearance", "Check for updates"]);
    assert!(hits[..2].iter().all(|h| h.section == RECENT));
    let sections: Vec<&str> = hits.iter().map(|h| h.section.as_str()).collect();
    assert_eq!(sections[2..], ["Go to", "Go to", "Go to", "Appearance", "Modals", "Modals"]);
}

#[test]
fn typing_ranks_best_first_without_sections() {
    let all = items();
    let hits = search(&all, "modal", &[]);
    assert_eq!(titles(&all, &hits), ["Open form modal", "Open confirmation modal"]);
    assert!(hits.iter().all(|h| h.section.is_empty()));
    let hits = search(&all, "app", &[]);
    assert_eq!(titles(&all, &hits), ["Dark appearance", "Light appearance"]);
}

#[test]
fn recents_are_newest_first_unique_and_bounded() {
    let mut state = PaletteState::default();
    for id in ["a", "b", "c", "a", "d", "e"] {
        state.record(id);
    }
    assert_eq!(state.recents(), ["e", "d", "a", "c"]);
    assert_eq!(state.recents().len(), RECENT_LIMIT);
}

#[test]
fn keys_move_wrap_ctrl_nav_run_and_close() {
    let all = items();
    let mut state = PaletteState::default();
    state.open();
    assert!(state.is_open() && state.query().focused);
    assert_eq!(state.key(&key(Key::Down), &all), PaletteKey::Moved { index: 1, id: "shortcuts".into() });
    assert_eq!(state.key(&ctrl("p"), &all), PaletteKey::Moved { index: 0, id: "general".into() });
    assert_eq!(
        state.key(&key(Key::Up), &all),
        PaletteKey::Moved { index: all.len() - 1, id: "updates".into() },
        "Up from the top wraps"
    );
    assert_eq!(state.key(&ctrl("n"), &all), PaletteKey::Moved { index: 0, id: "general".into() });
    assert_eq!(state.key(&key(Key::End), &all), PaletteKey::Moved { index: all.len() - 1, id: "updates".into() });
    assert_eq!(state.key(&key(Key::Home), &all), PaletteKey::Moved { index: 0, id: "general".into() });
    assert_eq!(state.key(&key(Key::Text("x".into())), &all), PaletteKey::Pass);

    state.set_query("updates");
    assert_eq!(state.key(&key(Key::Enter), &all), PaletteKey::Run("updates".into()));
    assert!(!state.is_open());
    assert_eq!(state.recents(), ["updates"]);

    state.open();
    assert_eq!(state.query().text, "", "reopening starts a fresh search");
    assert_eq!(state.key(&key(Key::Escape), &all), PaletteKey::Close);
    assert!(!state.is_open());
}

#[test]
fn drill_down_submenu_stays_open_and_pops_on_backspace_or_escape() {
    let root = vec![
        PaletteItem::new("menu-density", "Density…", "Appearance").submenu(),
        PaletteItem::new("general", "General", "Go to"),
    ];
    let step = PaletteStep::new(
        "density",
        "Density",
        vec![
            PaletteItem::new("density-utility", "Utility", "Profile"),
            PaletteItem::new("density-vault", "Vault", "Profile"),
        ],
    );
    let mut state = PaletteState::default();
    state.open();
    assert_eq!(state.key(&key(Key::Enter), &root), PaletteKey::Run("menu-density".into()));
    assert!(state.is_open(), "submenu activation keeps palette open");

    state.push_step(step);
    assert_eq!(state.breadcrumbs().len(), 1);
    assert_eq!(state.active_items(&root).len(), 2);

    // Backspace on empty query pops back to root.
    assert_eq!(state.key(&key(Key::Backspace), &root), PaletteKey::PopStep);
    assert!(state.breadcrumbs().is_empty() && state.is_open());

    // Escape in a step pops the step; Escape at root closes.
    state.push_step(PaletteStep::new("density", "Density", vec![]));
    assert_eq!(state.key(&key(Key::Escape), &root), PaletteKey::PopStep);
    assert!(state.is_open());
    assert_eq!(state.key(&key(Key::Escape), &root), PaletteKey::Close);
    assert!(!state.is_open());
}

#[test]
fn enter_with_nothing_matching_does_nothing() {
    let all = items();
    let mut state = PaletteState::default();
    state.open();
    state.set_query("zzzz");
    assert_eq!(state.key(&key(Key::Enter), &all), PaletteKey::Pass);
    assert!(state.is_open());
    assert_eq!(state.step(1, 0), None);
}

#[test]
fn highlight_merges_adjacent_characters_into_byte_spans() {
    let spans = highlight("Café menu", &[0, 1, 2, 3, 5], rune::Color::WHITE);
    let ranges: Vec<(u32, u32)> = spans.iter().map(|s| (s.start, s.end)).collect();
    // "é" is two bytes: the first span covers "Café" (5 bytes), the second "m".
    assert_eq!(ranges, [(0, 5), (6, 7)]);
    assert!(spans.iter().all(|s| s.weight.is_some() && s.color.is_some()));
}

#[test]
fn rows_are_concentric_with_the_frame() {
    let (radius, pad) = (FRAME_RADIUS, PAD);
    assert_eq!(ROW_RADIUS, radius - pad);
}

#[test]
fn the_query_and_row_titles_share_one_rail() {
    // Frame inset, the row's own inset, the icon column and its gap.
    assert_eq!(TITLE_RAIL, PAD + 10.0 + 16.0 + 10.0);
}

#[test]
fn matched_letters_are_heavier_than_the_title() {
    let spans = highlight("General", &[0, 1], rune::Color::WHITE);
    let title_weight = crate::theme::Paint::new(true, crate::DensityProfile::Utility, 2.0).row_title().weight;
    assert!(spans.iter().all(|s| s.weight.is_some_and(|w| w > title_weight)));
}

#[test]
fn every_palette_part_mounts_without_animation() {
    let all = items();
    let mut state = PaletteState::default();
    state.open();
    let p = crate::theme::Paint::new(false, crate::DensityProfile::Utility, 2.0);
    let mut layer = Vec::new();
    CommandPalette::new(&state, all, |s: &mut PaletteState| s, |_: &mut PaletteState, _: &str, _: &mut rune::Tx| {})
        .mount(p, &mut layer);
    assert_eq!(layer.len(), 2, "a scrim and the frame's layer");
}

#[test]
fn only_a_list_taller_than_the_frame_fades_at_its_foot() {
    // A drill-down step of three rows fits; the root list of sixteen with four groups does not.
    assert!(list_height(3, 0) < ROWS_MAX_H);
    assert!(list_height(16, 4) > ROWS_MAX_H);
    assert_eq!(list_height(1, 0), 2.0 * PAD + ROW_H);
}

#[test]
fn the_frame_builds_lit_in_both_appearances_and_under_reduce_motion() {
    for (dark, reduced) in [(false, false), (true, false), (true, true)] {
        let mut state = PaletteState::default();
        state.open();
        let p = crate::theme::Paint::new(dark, crate::DensityProfile::Utility, 2.0).with_reduced_motion(reduced);
        let mut layer = Vec::new();
        CommandPalette::new(&state, items(), |s: &mut PaletteState| s, |_: &mut PaletteState, _: &str, _: &mut rune::Tx| {})
            .mount(p, &mut layer);
        assert_eq!(layer.len(), 2, "dark: {dark}, reduced: {reduced}");
    }
}

#[test]
fn the_palette_has_no_motion_either_way() {
    let t = crate::motion::shortcut_overlay();
    assert_eq!(t.springs, rune::SpringPair::NONE);
    assert_eq!(t.insertion, t.removal);
}

#[test]
fn a_resting_pointer_never_steals_the_highlight_from_the_keyboard() {
    let all = items();
    let mut state = PaletteState::default();
    state.open();
    // Wherever the pointer first turns up, it rests: a row appearing under it doesn't take over.
    assert!(!state.pointer_over(3, [100.0, 200.0]));
    assert_eq!(state.selected(all.len()), Some(0));
    // A hand resting on the mouse drifts less than the slop.
    assert!(!state.pointer_over(3, [101.0, 200.5]));
    assert_eq!(state.selected(all.len()), Some(0));
    // A real move takes the row under it.
    assert!(state.pointer_over(3, [100.0, 200.0 + POINTER_SLOP]));
    assert!(state.pointer_steers());
    assert_eq!(state.selected(all.len()), Some(3));

    // The keyboard moves on; rows slide under the still pointer, which reports the same point
    // over another row: the highlight stays where the keyboard put it.
    assert_eq!(state.key(&key(Key::Down), &all), PaletteKey::Moved { index: 4, id: "light".into() });
    assert!(!state.pointer_steers());
    assert!(!state.pointer_over(2, [100.0, 200.0 + POINTER_SLOP]));
    assert!(!state.pointer_over(5, [100.5, 200.0 + POINTER_SLOP]));
    assert_eq!(state.selected(all.len()), Some(4));

    // Moving it for real hands the highlight back to the pointer.
    assert!(state.pointer_over(5, [100.0, 210.0]));
    assert_eq!(state.selected(all.len()), Some(5));
    // Tracking, a scroll that slides rows under it reports the same point: nothing changes.
    assert!(!state.pointer_over(6, [100.0, 210.0]));
    assert_eq!(state.selected(all.len()), Some(5));
    // A wheel scroll parks it too.
    state.park_pointer();
    assert!(!state.pointer_over(6, [100.5, 210.5]));
    assert_eq!(state.selected(all.len()), Some(5));
}

#[test]
fn typing_a_step_and_reopening_all_hand_the_highlight_back_to_the_keyboard() {
    let mut state = PaletteState::default();
    state.open();
    let _ = state.pointer_over(0, [10.0, 10.0]);
    assert!(state.pointer_over(2, [10.0, 40.0]) && state.pointer_steers());
    state.query_changed();
    assert!(!state.pointer_steers() && state.selected(8) == Some(0));
    assert!(!state.pointer_over(1, [10.0, 40.0]), "the list changed under a still pointer");

    assert!(state.pointer_over(2, [10.0, 80.0]));
    state.push_step(PaletteStep::new("density", "Density", vec![]));
    assert!(!state.pointer_steers());
    assert!(state.pointer_over(1, [10.0, 120.0]));
    assert!(state.pop_step() && !state.pointer_steers());

    state.close();
    state.open();
    assert!(!state.pointer_over(4, [500.0, 500.0]), "after reopening, the first sighting rests");
}

// ---------------------------------------------------------------------------------------------
// In a window: a long list under a real pointer, the keyboard and the wheel.

struct Host {
    palette: PaletteState,
    width: Option<f32>,
    sticky: bool,
}

fn long_items() -> Vec<PaletteItem> {
    (0..24).map(|i| PaletteItem::new(format!("item-{i}"), format!("Command {i}"), format!("Group {}", i / 6))).collect()
}

fn host_view(s: &Host, _: &mut rune::Cx<Host>) -> rune::El {
    let p = crate::theme::Paint::new(true, crate::DensityProfile::Utility, 2.0);
    let mut palette = CommandPalette::new(&s.palette, long_items(), |s: &mut Host| &mut s.palette, |_: &mut Host, _: &str, _: &mut rune::Tx| {})
        .sticky_headings(s.sticky);
    if let Some(width) = s.width {
        palette = palette.width(width);
    }
    rune::col().key("root").w_full().h_full().items_center().pt(40.0).child(palette.build(p))
}

fn host() -> rune::Runtime<Host> {
    host_with(None, false)
}

fn host_with(width: Option<f32>, sticky: bool) -> rune::Runtime<Host> {
    let size = (800.0, 700.0);
    let init = || {
        let mut palette = PaletteState::default();
        palette.open();
        Host { palette, width: None, sticky: false }
    };
    let mut rt = rune::App::new(rune::AppSpec::new("Palette", size, init, host_view))
        .headless_runtime(size, rune::Env::new(true, 2.0));
    rt.update(move |s, _| {
        s.width = width;
        s.sticky = sticky;
    });
    rt.frame(0.0);
    rt
}

fn centre(rt: &rune::Runtime<Host>, at: usize) -> [f32; 2] {
    let key = row_key(&format!("item-{at}"));
    let r = rt.presented(&key).map(|(r, _)| r).unwrap_or_else(|| panic!("{key} is drawn"));
    [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]
}

fn under(rt: &rune::Runtime<Host>, point: [f32; 2]) -> Option<usize> {
    (0..24).find(|&at| {
        rt.presented(&row_key(&format!("item-{at}")))
            .is_some_and(|(r, _)| point[0] >= r[0] && point[0] < r[0] + r[2] && point[1] >= r[1] && point[1] < r[1] + r[3])
    })
}

#[test]
fn in_a_window_only_a_moving_pointer_takes_the_highlight() {
    let mut rt = host();
    let mut t = 0.0;
    let mut frame = |rt: &mut rune::Runtime<Host>| {
        t += 1.0 / 60.0;
        rt.frame(t);
    };
    let selected = |rt: &rune::Runtime<Host>| rt.state.palette.selected(24);
    let [x, y] = centre(&rt, 3);
    rt.pointer_move(x, y);
    frame(&mut rt);
    assert_eq!(selected(&rt), Some(0), "the palette opened under a resting pointer");
    rt.pointer_move(x + 4.0, y);
    frame(&mut rt);
    assert_eq!(selected(&rt), Some(3), "a real move takes the row under it");

    rt.key(key(Key::Down));
    frame(&mut rt);
    assert_eq!(selected(&rt), Some(4), "the keyboard moves on");
    rt.pointer_move(x + 4.0, y);
    frame(&mut rt);
    assert_eq!(selected(&rt), Some(4), "a pointer reported where it rests leaves the keyboard's pick");

    // Scroll the rows under the still pointer.
    rt.wheel(x + 4.0, y, -240.0);
    for _ in 0..40 {
        frame(&mut rt);
    }
    let point = [x + 4.0, y];
    let now_under = under(&rt, point);
    assert!(now_under.is_some_and(|at| at != 3), "the rows scrolled under the pointer: {now_under:?}");
    rt.pointer_move(point[0], point[1]);
    frame(&mut rt);
    assert_eq!(selected(&rt), Some(4), "rows scrolling under a resting pointer never take the highlight");

    rt.pointer_move(point[0] + 6.0, point[1]);
    frame(&mut rt);
    assert_eq!(selected(&rt), under(&rt, [point[0] + 6.0, point[1]]), "moving it again hands it to the pointer");
}

// ---------------------------------------------------------------------------------------------
// Where focus lands as the palette closes: back on the trigger after a dismissal, wherever the
// command put it after a run.

#[derive(Default)]
struct FocusHost {
    palette: PaletteState,
    target: rune::TextEdit,
    pane: bool,
    pane_field: rune::TextEdit,
    restore_on_run: bool,
    clear_on_escape: bool,
    ran: Vec<String>,
}

fn focus_items() -> Vec<PaletteItem> {
    vec![
        PaletteItem::new("focus-target", "Focus the target", "Go to"),
        PaletteItem::new("nothing", "Do nothing", "Go to"),
        PaletteItem::new("open-pane", "Open the pane", "Go to"),
    ]
}

fn run_command(s: &mut FocusHost, id: &str, tx: &mut rune::Tx) {
    s.ran.push(id.to_owned());
    match id {
        "focus-target" => tx.focus("target-input", true),
        // The pane's field isn't drawn until this change lands.
        "open-pane" => {
            s.pane = true;
            tx.focus_when_shown("pane-field", true);
        }
        _ => {}
    }
}

fn focus_view(s: &FocusHost, _: &mut rune::Cx<FocusHost>) -> rune::El {
    let p = crate::theme::Paint::new(true, crate::DensityProfile::Utility, 2.0);
    let k = p.k;
    let trigger = palette_trigger(p, "trigger", "Search", &["⌘", "K"]).on_press(|s: &mut FocusHost| s.palette.open());
    let target = TextInput::new(&s.target).label("Target").on_edit(|s: &mut FocusHost| &mut s.target).build(k);
    let mut root = rune::col()
        .key("root")
        .w_full()
        .h_full()
        .gap(8.0)
        .padding(20.0)
        .child(trigger)
        .child(target.key("target-input"));
    if s.pane {
        let field = TextInput::new(&s.pane_field).label("Pane").on_edit(|s: &mut FocusHost| &mut s.pane_field).build(k);
        root = root.child(field.key("pane-field"));
    }
    if s.palette.is_open() {
        let mut layer = Vec::new();
        CommandPalette::new(&s.palette, focus_items(), |s: &mut FocusHost| &mut s.palette, run_command)
            .focus_return("trigger")
            .restore_focus_on_run(s.restore_on_run)
            .clear_query_on_escape(s.clear_on_escape)
            .mount(p, &mut layer);
        root = root.children(layer);
    }
    root
}

struct FocusRig {
    rt: rune::Runtime<FocusHost>,
    t: f64,
}

impl FocusRig {
    fn new(restore_on_run: bool) -> Self {
        Self::with(restore_on_run, false)
    }

    fn with(restore_on_run: bool, clear_on_escape: bool) -> Self {
        let size = (800.0, 700.0);
        let spec = rune::AppSpec::new("Palette focus", size, FocusHost::default, focus_view);
        let mut rt = rune::App::new(spec).headless_runtime(size, rune::Env::new(true, 2.0));
        rt.update(move |s, _| {
            s.restore_on_run = restore_on_run;
            s.clear_on_escape = clear_on_escape;
        });
        rt.frame(0.0);
        Self { rt, t: 0.0 }
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.t += 0.1;
            self.rt.frame(self.t);
        }
    }

    fn press(&mut self, k: Key) {
        self.rt.key(key(k));
        self.settle();
    }

    /// The trigger takes keyboard focus, then ⌘K (the app's shortcut) opens the palette.
    fn open_from_trigger(&mut self) {
        self.press(Key::Tab);
        assert_eq!(self.focused().as_deref(), Some("root/trigger"), "Tab reaches the trigger");
        self.open();
    }

    fn open(&mut self) {
        self.rt.update(|s, _| s.palette.open());
        self.settle();
        assert!(self.rt.state.palette.is_open());
        let search = self.focused();
        assert!(search.as_deref().is_some_and(|p| p.contains("palette-search")), "the search takes focus: {search:?}");
    }

    /// Highlights `id` from the top of the list and presses ↵.
    fn run(&mut self, id: &str) {
        let items = focus_items();
        let hits = self.rt.state.palette.hits(&items);
        let at = hits.iter().position(|h| items[h.item].id == id).unwrap_or_else(|| panic!("{id} is listed"));
        for _ in 0..at {
            self.press(Key::Down);
        }
        self.press(Key::Enter);
        assert!(!self.rt.state.palette.is_open(), "running {id} closes the palette");
        assert_eq!(self.rt.state.ran.last().map(String::as_str), Some(id));
    }

    fn focused(&self) -> Option<String> {
        self.rt.elements().into_iter().find(|e| e.focused).map(|e| e.path)
    }

    fn focused_within(&self, key: &str) -> bool {
        self.focused().is_some_and(|p| p == format!("root/{key}") || p.starts_with(&format!("root/{key}/")))
    }
}

#[test]
fn escape_hands_focus_back_to_the_trigger() {
    let mut rig = FocusRig::new(false);
    rig.open_from_trigger();
    rig.press(Key::Escape);
    assert!(!rig.rt.state.palette.is_open());
    assert_eq!(rig.focused().as_deref(), Some("root/trigger"));
}

#[test]
fn escape_hands_focus_back_to_the_trigger_even_when_nothing_had_it_before() {
    // A click on the pill (which takes no focus from the pointer) or a global ⌘K: the dismissal
    // still lands on the trigger rather than nowhere.
    let mut rig = FocusRig::new(false);
    rig.open();
    rig.press(Key::Escape);
    assert_eq!(rig.focused().as_deref(), Some("root/trigger"));
}

#[test]
fn a_press_outside_hands_focus_back_to_the_trigger() {
    let mut rig = FocusRig::new(false);
    rig.open_from_trigger();
    rig.rt.pointer_down(780.0, 690.0);
    rig.rt.pointer_up(780.0, 690.0);
    rig.settle();
    assert!(!rig.rt.state.palette.is_open(), "a press outside closes it");
    assert_eq!(rig.focused().as_deref(), Some("root/trigger"));
}

#[test]
fn a_command_that_focuses_a_field_keeps_it() {
    let mut rig = FocusRig::new(false);
    rig.open_from_trigger();
    rig.run("focus-target");
    assert!(rig.focused_within("target-input"), "focus stays on the command's field: {:?}", rig.focused());
}

#[test]
fn a_command_that_opens_a_pane_keeps_focus_in_it() {
    let mut rig = FocusRig::new(false);
    rig.open_from_trigger();
    rig.run("open-pane");
    assert!(rig.rt.state.pane);
    assert!(rig.focused_within("pane-field"), "focus lands in the new pane: {:?}", rig.focused());
}

#[test]
fn a_command_asking_no_focus_is_never_pulled_back_to_the_trigger() {
    // Nothing had focus before the palette opened, so nothing has it after.
    let mut rig = FocusRig::new(false);
    rig.open();
    rig.run("nothing");
    assert_eq!(rig.focused(), None);
}

#[test]
fn restore_focus_on_run_opts_back_into_the_trigger() {
    let mut rig = FocusRig::new(true);
    rig.open();
    rig.run("nothing");
    assert_eq!(rig.focused().as_deref(), Some("root/trigger"));

    // The command's own focus still wins.
    rig.open();
    rig.run("focus-target");
    assert!(rig.focused_within("target-input"), "{:?}", rig.focused());
}

#[test]
fn a_clicked_row_keeps_the_commands_focus_too() {
    let mut rig = FocusRig::new(false);
    rig.open_from_trigger();
    rig.rt.click(&row_key("focus-target"));
    rig.settle();
    assert!(!rig.rt.state.palette.is_open());
    assert!(rig.focused_within("target-input"), "{:?}", rig.focused());
}
// ---------------------------------------------------------------------------------------------
// Options: a compact width, a two-step Esc and sticky group headings.

fn frame_width(rt: &rune::Runtime<Host>) -> f32 {
    match rt.elements().into_iter().find(|e| e.key.as_deref() == Some("palette")) {
        Some(frame) => frame.rect[2],
        None => panic!("the frame is drawn"),
    }
}

#[test]
fn width_sets_the_frames_widest_and_clamps_nonsense() {
    assert_eq!(frame_width(&host()), WIDTH);
    assert_eq!(frame_width(&host_with(Some(312.0), false)), 312.0);
    assert_eq!(frame_width(&host_with(Some(440.0), false)), 440.0);
    let state = PaletteState::default();
    let palette = || CommandPalette::new(&state, items(), |s: &mut PaletteState| s, |_: &mut PaletteState, _: &str, _: &mut rune::Tx| {});
    assert_eq!(palette().width(10.0).width, MIN_WIDTH);
    assert_eq!(palette().width(5000.0).width, MAX_WIDTH);
    assert_eq!(palette().width(f32::NAN).width, WIDTH);
}

#[test]
fn escape_clears_a_typed_query_first_only_when_asked() {
    let all = items();
    let mut state = PaletteState::default();
    state.open();
    state.set_query("upd");
    assert_eq!(state.key_clearing(&key(Key::Escape), &all, true), PaletteKey::Cleared);
    assert!(state.is_open() && state.query().text.is_empty() && state.query().focused);
    assert_eq!(state.selected(all.len()), Some(0));
    assert_eq!(state.key_clearing(&key(Key::Escape), &all, true), PaletteKey::Close);
    assert!(!state.is_open());

    // Off (the default), Esc closes with the query still typed.
    state.open();
    state.set_query("upd");
    assert_eq!(state.key_clearing(&key(Key::Escape), &all, false), PaletteKey::Close);

    // In a step: clear, then pop, then close.
    state.open();
    state.push_step(PaletteStep::new("density", "Density", vec![]));
    state.set_query("ut");
    assert_eq!(state.key_clearing(&key(Key::Escape), &all, true), PaletteKey::Cleared);
    assert_eq!(state.key_clearing(&key(Key::Escape), &all, true), PaletteKey::PopStep);
    assert_eq!(state.key_clearing(&key(Key::Escape), &all, true), PaletteKey::Close);
    assert!(!state.clear_query(), "nothing to clear");
}

#[test]
fn a_two_step_escape_clears_then_closes_and_hands_focus_back() {
    let mut rig = FocusRig::with(false, true);
    rig.open_from_trigger();
    rig.rt.update(|s, _| s.palette.set_query("do"));
    rig.settle();
    rig.press(Key::Escape);
    assert!(rig.rt.state.palette.is_open(), "the first Esc only clears");
    assert_eq!(rig.rt.state.palette.query().text, "");
    let search = rig.focused();
    assert!(search.as_deref().is_some_and(|p| p.contains("palette-search")), "the search keeps focus: {search:?}");
    rig.press(Key::Escape);
    assert!(!rig.rt.state.palette.is_open(), "Esc on an empty search closes");
    assert_eq!(rig.focused().as_deref(), Some("root/trigger"));
}

#[test]
fn sticky_headings_pin_on_an_opaque_fill_as_rows_scroll() {
    let mut rt = host_with(None, true);
    let heading = |rt: &rune::Runtime<Host>, label: &str| {
        let key = format!("palette-heading-{label}");
        match rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key.as_str())) {
            Some(found) => found,
            None => panic!("{key} is drawn"),
        }
    };
    let first = heading(&rt, "Group 0");
    assert_eq!(first.fill.a, 1.0, "an opaque fill, so rows never show through");
    assert_eq!(first.stuck, 0.0, "nothing is stuck at rest");

    let [x, y] = centre(&rt, 2);
    rt.wheel(x, y, -120.0);
    for i in 1..=40 {
        rt.frame(f64::from(i) / 60.0);
    }
    let stuck: Vec<_> = (0..4).map(|g| heading(&rt, &format!("Group {g}"))).filter(|h| h.stuck > 0.0).collect();
    assert_eq!(stuck.len(), 1, "one heading pins under the search line");
    let scroll = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("palette-scroll"));
    let top = scroll.map(|s| s.rect[1]).unwrap_or_default();
    assert!((stuck[0].rect[1] - top).abs() < 1.0, "it sits at the list's top: {} vs {top}", stuck[0].rect[1]);

    // Off, headings scroll away with their rows.
    let mut plain = host_with(None, false);
    assert_eq!(heading(&plain, "Group 0").fill.a, 0.0);
    plain.wheel(x, y, -120.0);
    for i in 1..=40 {
        plain.frame(f64::from(i) / 60.0);
    }
    assert!((0..4).all(|g| heading(&plain, &format!("Group {g}")).stuck == 0.0));
}
