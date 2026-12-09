use rune::{Key, KeyEvent, Mods};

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
