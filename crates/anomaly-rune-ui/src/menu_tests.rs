use rune::{Align, Key, Side};

use super::*;
use crate::theme::{DensityProfile, Paint};

/// Rename, Duplicate | Archive (disabled), Pin (checked) | Delete (danger).
fn actions() -> Vec<MenuEntry> {
    vec![
        MenuItem::new("rename", "Rename").icon(&rune_kit::glyphs::INFO).shortcut(&["↵"]).into(),
        MenuItem::new("duplicate", "Duplicate").shortcut(&["⌘", "D"]).into(),
        MenuEntry::Separator,
        MenuItem::new("archive", "Archive").disabled(true).into(),
        MenuItem::new("pin", "Pin to sidebar").checked(true).into(),
        MenuEntry::Separator,
        MenuItem::new("delete", "Delete").icon(&rune_kit::glyphs::CIRCLE_X).danger(true).shortcut(&["⌘", "⌫"]).into(),
    ]
}

fn id(state: &MenuState, entries: &[MenuEntry]) -> Option<String> {
    state.highlighted_item(entries).map(|item| item.id.clone())
}

#[test]
fn opens_on_the_first_enabled_item_and_paints_no_stale_highlight() {
    let entries = actions();
    let mut state = MenuState::new();
    assert!(!state.is_open());
    state.open(&entries);
    assert!(state.is_open());
    assert_eq!(state.highlighted(), 0);
    assert!(!state.shows_highlight(), "a pointer-opened menu shows only the pointer's hover");

    let leading = vec![MenuEntry::Separator, MenuItem::new("a", "A").disabled(true).into(), MenuItem::new("b", "B").into()];
    state.open_from_keyboard(&leading);
    assert_eq!(state.highlighted(), 2, "separators and disabled items are passed over");
    assert!(state.shows_highlight());
}

#[test]
fn open_close_and_toggle_round_trip() {
    let entries = actions();
    let mut state = MenuState::new();
    state.toggle(&entries);
    assert!(state.is_open());
    state.toggle(&entries);
    assert!(!state.is_open() && !state.shows_highlight());
    state.open_from_keyboard(&entries);
    state.close();
    assert!(!state.is_open() && !state.shows_highlight(), "closing forgets the keyboard");
}

#[test]
fn navigation_skips_separators_and_disabled_items_and_stops_at_the_ends() {
    let entries = actions();
    let mut state = MenuState::new();
    state.open_from_keyboard(&entries);
    assert!(state.select_next(&entries));
    assert_eq!(id(&state, &entries).as_deref(), Some("duplicate"));
    assert!(state.select_next(&entries));
    assert_eq!(id(&state, &entries).as_deref(), Some("pin"), "past the separator and Archive");
    assert!(state.select_next(&entries));
    assert_eq!(id(&state, &entries).as_deref(), Some("delete"));
    assert!(!state.select_next(&entries), "stays on the last item");
    assert!(state.select_prev(&entries));
    assert_eq!(id(&state, &entries).as_deref(), Some("pin"));
    assert!(state.select_prev(&entries));
    assert_eq!(id(&state, &entries).as_deref(), Some("duplicate"), "back over Archive and the separator");
    assert!(state.select_first(&entries));
    assert_eq!(state.highlighted(), 0);
    assert!(!state.select_prev(&entries), "stays on the first");
    assert!(state.select_last(&entries));
    assert_eq!(state.highlighted(), 6);
}

#[test]
fn navigation_survives_an_empty_or_all_disabled_menu() {
    let none: Vec<MenuEntry> = Vec::new();
    let mut state = MenuState::new();
    state.open_from_keyboard(&none);
    assert!(!state.select_next(&none) && !state.select_prev(&none));
    assert!(!state.select_first(&none) && !state.select_last(&none));
    assert!(state.highlighted_item(&none).is_none());
    assert_eq!(state.key(&Key::Enter, &none), MenuKey::Stay);

    let dead = vec![MenuEntry::Separator, MenuItem::new("a", "A").disabled(true).into()];
    state.open_from_keyboard(&dead);
    assert!(state.highlighted_item(&dead).is_none());
    assert_eq!(state.key(&Key::Down, &dead), MenuKey::Stay);
    assert_eq!(state.key(&Key::Enter, &dead), MenuKey::Stay, "nothing to choose");
    assert!(state.is_open());
}

#[test]
fn the_pointer_moves_the_highlight_quietly_and_never_onto_a_separator() {
    let entries = actions();
    let mut state = MenuState::new();
    state.open_from_keyboard(&entries);
    assert!(state.hover(&entries, 4));
    assert_eq!(state.highlighted(), 4);
    assert!(!state.shows_highlight(), "the pointer's own hover paints, not the keyboard's");
    assert!(!state.hover(&entries, 4), "resting on the same row changes nothing");
    assert!(!state.hover(&entries, 2), "a separator");
    assert!(!state.hover(&entries, 3), "a disabled item");
    assert!(!state.hover(&entries, 99));
    assert_eq!(state.highlighted(), 4);
    assert_eq!(state.key(&Key::Down, &entries), MenuKey::Moved(0), "the first arrow lights the first item");
}

#[test]
fn keys_move_choose_and_close() {
    let entries = actions();
    let mut state = MenuState::new();
    state.open(&entries);
    assert_eq!(state.key(&Key::Enter, &entries), MenuKey::Stay, "nothing lit, nothing runs");
    assert_eq!(state.key(&Key::Up, &entries), MenuKey::Moved(6), "↑ from the pointer lights the last");
    assert_eq!(state.key(&Key::Home, &entries), MenuKey::Moved(0));
    assert_eq!(state.key(&Key::Up, &entries), MenuKey::Stay);
    assert_eq!(state.key(&Key::End, &entries), MenuKey::Moved(6));
    assert_eq!(state.key(&Key::PageUp, &entries), MenuKey::Moved(0));
    assert_eq!(state.key(&Key::Down, &entries), MenuKey::Moved(1));
    assert_eq!(state.key(&Key::Text("x".into()), &entries), MenuKey::Pass);
    assert_eq!(state.key(&Key::Text(" ".into()), &entries), MenuKey::Choose("duplicate".into()));
    assert!(!state.is_open(), "choosing closes first");

    state.open_from_keyboard(&entries);
    state.select_last(&entries);
    assert_eq!(state.key(&Key::Enter, &entries), MenuKey::Choose("delete".into()));
    for close in [Key::Escape, Key::Tab] {
        state.open(&entries);
        assert_eq!(state.key(&close, &entries), MenuKey::Close);
        assert!(!state.is_open());
    }
}

#[test]
fn rows_run_concentric_with_the_menu_in_every_density() {
    for profile in DensityProfile::ALL {
        let p = Paint::new(true, profile, 2.0);
        assert_eq!(row_radius(p) + PAD, p.m.radii.lg);
    }
    assert_eq!(PAD, 4.0);
    assert_eq!(item_key("row", 3), "row-item-3");
}

struct App {
    menu: MenuState,
    chosen: Option<String>,
}

fn mount(p: Paint, s: &App, entries: &[MenuEntry], layer: &mut Vec<rune::El>) -> rune::El {
    let menu = ActionMenu::new("row", entries, &s.menu, |s: &mut App| &mut s.menu)
        .label("Row actions")
        .placement(Side::Bottom, Align::End)
        .min_width(-1.0)
        .on_choose(|s: &mut App, id, _| s.chosen = Some(id.to_owned()));
    assert_eq!(menu.menu_key(), "row-menu");
    let button = menu.trigger(rune::row().key("more"));
    menu.mount(p, "more", layer);
    button
}

#[test]
fn builds_in_dark_light_and_reduced_motion_and_mounts_only_while_open() {
    let entries = actions();
    for dark in [true, false] {
        for reduced in [false, true] {
            for profile in DensityProfile::ALL {
                let p = Paint::new(dark, profile, 2.0).with_reduced_motion(reduced);
                let mut s = App { menu: MenuState::new(), chosen: None };
                let mut layer = Vec::new();
                let _ = mount(p, &s, &entries, &mut layer);
                assert!(layer.is_empty(), "a closed menu mounts nothing");

                s.menu.open_from_keyboard(&entries);
                s.menu.select_last(&entries);
                let _ = mount(p, &s, &entries, &mut layer);
                assert_eq!(layer.len(), 1, "one anchored, modal menu");
                assert!(s.chosen.is_none());
            }
        }
    }
}

#[test]
fn a_plain_menu_without_glyphs_or_checks_builds() {
    let entries: Vec<MenuEntry> = vec![MenuItem::new("a", "Alpha").into(), MenuItem::new("b", "Beta").into()];
    let mut s = App { menu: MenuState::new(), chosen: None };
    s.menu.open(&entries);
    let mut layer = Vec::new();
    let _ = mount(Paint::new(false, DensityProfile::Vault, 1.0), &s, &entries, &mut layer);
    assert_eq!(layer.len(), 1);
}

#[test]
fn the_menu_opens_at_once_and_leaves_into_its_trigger() {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let t = motion::menu(p, Side::Bottom, Align::End);
    assert!(t.insertion.shows_nothing(), "whole in the frame it opens");
    assert_eq!(t.springs.exit, motion::MENU.exit);
    assert_eq!(t.removal.anchor, motion::anchor_for(Side::Bottom, Align::End));
    let reduced = motion::menu(p.with_reduced_motion(true), Side::Bottom, Align::End);
    assert!(reduced.removal.is_opacity_only());
}

#[test]
fn a_resting_pointer_never_takes_the_keyboards_place() {
    let entries = actions();
    let mut state = MenuState::new();
    state.open(&entries);
    assert!(state.pointer_over(&entries, 1, [40.0, 30.0]), "the pointer steers a pointer-opened menu");
    assert_eq!(state.key(&Key::Down, &entries), MenuKey::Moved(0), "the first arrow lights the first item");
    assert!(!state.pointer_over(&entries, 4, [40.0, 30.0]), "a resting pointer");
    assert!(!state.pointer_over(&entries, 4, [41.0, 30.5]), "a tremor under the slop");
    assert_eq!(state.highlighted(), 0);
    assert!(state.shows_highlight(), "the keyboard keeps its place");

    assert!(state.pointer_over(&entries, 4, [40.0, 34.0]), "a real move takes over");
    assert_eq!(state.highlighted(), 4);
    assert!(!state.shows_highlight());
    state.close();
    assert!(!state.pointer_over(&entries, 1, [0.0, 0.0]), "a closed menu ignores the pointer");
}
