use rune::{Align, Side};

use super::*;
use crate::theme::{DensityProfile, Paint};

fn languages() -> Vec<PickerOption> {
    vec![
        PickerOption::new("system", "System").detail("Default"),
        PickerOption::new("en", "English"),
        PickerOption::new("de", "Deutsch").disabled(true),
        PickerOption::new("es", "Español"),
        PickerOption::new("et", "Eesti"),
        PickerOption::new("fr", "Français"),
        PickerOption::new("ja", "日本語").disabled(true),
    ]
}

struct App {
    language: String,
    picker: PickerState,
}

fn app() -> App {
    App { language: "en".to_owned(), picker: PickerState::new() }
}

#[test]
fn opens_on_the_current_option_else_the_first_enabled() {
    let options = languages();
    let mut state = PickerState::new();
    state.open(&options, Some("es"));
    assert!(state.is_open());
    assert_eq!(state.highlighted(), 3);
    assert!(!state.shows_highlight(), "a pointer-opened list paints no stale highlight");

    state.open(&options, Some("de"));
    assert_eq!(state.highlighted(), 0, "a disabled current option is skipped");
    state.open(&options, Some("missing"));
    assert_eq!(state.highlighted(), 0);
    state.open_from_keyboard(&options, None);
    assert!(state.shows_highlight());
}

#[test]
fn close_and_toggle_round_trip() {
    let options = languages();
    let mut state = PickerState::new();
    state.toggle(&options, Some("fr"));
    assert!(state.is_open());
    assert_eq!(state.highlighted(), 5);
    state.toggle(&options, Some("fr"));
    assert!(!state.is_open());
    assert!(!state.shows_highlight());
    state.open(&options, None);
    state.close();
    assert!(!state.is_open());
}

#[test]
fn navigation_skips_disabled_options_and_stops_at_the_ends() {
    let options = languages();
    let mut state = PickerState::new();
    state.open(&options, Some("en"));
    assert!(state.select_next(&options));
    assert_eq!(state.highlighted(), 3, "Deutsch is disabled");
    assert!(state.shows_highlight(), "the keyboard's highlight paints");
    assert!(state.select_prev(&options));
    assert_eq!(state.highlighted(), 1);
    assert!(state.select_last(&options));
    assert_eq!(state.highlighted(), 5, "the disabled last option is skipped");
    assert!(!state.select_next(&options), "stays on the last enabled option");
    assert!(state.select_first(&options));
    assert_eq!(state.highlighted(), 0);
    assert!(!state.select_prev(&options), "stays on the first");
}

#[test]
fn navigation_survives_an_empty_or_all_disabled_list() {
    let none: Vec<PickerOption> = Vec::new();
    let mut state = PickerState::new();
    state.open(&none, None);
    assert!(!state.select_next(&none) && !state.select_prev(&none));
    assert!(!state.select_first(&none) && !state.select_last(&none));
    assert!(!state.type_char('a', 0.0, &none));
    assert!(state.highlighted_option(&none).is_none());

    let disabled = vec![PickerOption::new("a", "A").disabled(true)];
    state.open(&disabled, Some("a"));
    assert!(state.highlighted_option(&disabled).is_none());
    assert!(!state.select_next(&disabled));
}

#[test]
fn type_ahead_jumps_to_a_label_and_refines_with_more_letters() {
    let options = languages();
    let mut state = PickerState::new();
    state.open(&options, Some("system"));
    assert!(state.type_char('e', 1.0, &options));
    assert_eq!(state.highlighted(), 1, "English");
    assert!(state.type_char('s', 1.2, &options));
    assert_eq!(state.highlighted(), 3, "Español");
    assert!(state.typing(1.5));
    assert!(!state.typing(3.0));
}

#[test]
fn repeating_a_letter_cycles_and_skips_disabled_options() {
    let options = languages();
    let mut state = PickerState::new();
    state.open(&options, Some("system"));
    state.type_char('e', 1.0, &options);
    assert_eq!(state.highlighted(), 1);
    state.type_char('e', 1.1, &options);
    assert_eq!(state.highlighted(), 3);
    state.type_char('e', 1.2, &options);
    assert_eq!(state.highlighted(), 4);
    state.type_char('e', 1.3, &options);
    assert_eq!(state.highlighted(), 1, "wraps to the first match");
    state.type_char('d', 1.4, &options);
    assert_eq!(state.highlighted(), 1, "no enabled match leaves the highlight where it is");
}

#[test]
fn type_ahead_resets_after_a_pause() {
    let options = languages();
    let mut state = PickerState::new();
    state.open(&options, Some("system"));
    state.type_char('f', 1.0, &options);
    assert_eq!(state.highlighted(), 5);
    state.type_char('e', 1.0 + TYPEAHEAD_RESET + 0.1, &options);
    assert_eq!(state.highlighted(), 1, "a fresh query, not \"fe\"");
    assert!(state.type_char('S', 3.0, &options), "case-insensitive");
    assert_eq!(state.highlighted(), 0);
    assert!(!state.type_char('\n', 3.1, &options), "control characters are ignored");
}

fn build(p: Paint, s: &App, style: PickerStyle, layer: &mut Vec<rune::El>) -> rune::El {
    let options = languages();
    Picker::new("lang", &options, Some(&s.language), &s.picker, |s: &mut App| &mut s.picker)
        .style(style)
        .label("Language")
        .on_choose(|s: &mut App, id, _| s.language = id.to_owned())
        .build(p, layer)
}

#[test]
fn builds_both_styles_in_both_appearances_and_mounts_only_while_open() {
    let options = languages();
    for dark in [true, false] {
        for reduced in [false, true] {
            let p = Paint::new(dark, DensityProfile::Utility, 2.0).with_reduced_motion(reduced);
            for style in [PickerStyle::Inline, PickerStyle::Field] {
                let mut s = app();
                let mut layer = Vec::new();
                let _closed = build(p, &s, style, &mut layer);
                assert!(layer.is_empty(), "a closed picker mounts nothing");

                s.picker.open_from_keyboard(&options, Some(&s.language));
                let _open = build(p, &s, style, &mut layer);
                assert_eq!(layer.len(), 1, "one anchored, modal listbox");
            }
        }
    }
}

#[test]
fn fixed_width_and_placement_build() {
    let options = languages();
    let mut s = app();
    s.picker.open(&options, Some("en"));
    let p = Paint::new(true, DensityProfile::Workspace, 1.0);
    let mut layer = Vec::new();
    let _ = Picker::new("lang", &options, None, &s.picker, |s: &mut App| &mut s.picker)
        .style(PickerStyle::Field)
        .placeholder("Pick one")
        .width(240.0)
        .min_width(-4.0)
        .placement(Side::Top, Align::Center)
        .build(p, &mut layer);
    assert_eq!(layer.len(), 1);
    assert_eq!(option_key("lang", 3), "lang-option-3");
}

#[test]
fn a_resting_pointer_never_takes_the_keyboards_highlight() {
    let options = languages();
    let mut state = PickerState::new();
    state.open(&options, Some("en"));
    assert!(!state.pointer_over(&options, 3, [100.0, 50.0]), "the pointer's own hover paints");
    assert_eq!(state.highlighted(), 3, "while the pointer steers, the highlight follows it quietly");
    assert!(!state.shows_highlight());

    assert!(state.select_next(&options));
    assert_eq!(state.highlighted(), 4);
    state.park_pointer();
    assert!(!state.pointer_over(&options, 5, [100.0, 50.0]), "rows scrolled under a still pointer");
    assert!(!state.pointer_over(&options, 5, [100.5, 50.8]), "a tremor under the slop");
    assert_eq!(state.highlighted(), 4);
    assert!(state.shows_highlight(), "the keyboard keeps its place");

    assert!(state.pointer_over(&options, 2, [100.0, 52.0]), "a real move takes over, even onto a disabled row");
    assert_eq!(state.highlighted(), 4, "a disabled row is never highlighted");
    assert!(!state.shows_highlight());
    assert!(!state.pointer_over(&options, 5, [100.0, 60.0]));
    assert_eq!(state.highlighted(), 5);

    state.close();
    assert!(!state.pointer_over(&options, 1, [0.0, 0.0]), "a closed list ignores the pointer");
    state.open_from_keyboard(&options, Some("en"));
    assert!(!state.pointer_over(&options, 3, [100.0, 60.0]), "the first sighting after opening only parks it");
    assert!(state.shows_highlight());
}
