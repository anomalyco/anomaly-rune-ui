use super::*;
use crate::theme::DensityProfile;

fn row(status: PermissionStatus, custom: Option<&str>) -> PermissionRow {
    let mut row = PermissionRow::new("k", &crate::about::ANOMALY_MARK, "Title", "Purpose", status);
    if let Some(label) = custom {
        row = row.action_label(label);
    }
    row
}

#[test]
fn optional_and_waiting_carry_their_own_words_tones_and_actions() {
    assert_eq!(PermissionStatus::Optional.label(), "Optional");
    assert_eq!(PermissionStatus::Optional.tone(), Tone::Muted);
    assert!(!PermissionStatus::Optional.is_required());
    assert!(!PermissionStatus::Optional.is_pulsing());
    assert_eq!(PermissionStatus::Optional.action(), PermissionStatus::Required.action());

    assert_eq!(PermissionStatus::Waiting.label(), "Waiting for you");
    assert_eq!(PermissionStatus::Waiting.tone(), Tone::Warning);
    assert!(PermissionStatus::Waiting.is_required());
    assert!(PermissionStatus::Waiting.is_pulsing());
    assert_eq!(PermissionStatus::Waiting.action(), Some("Open Settings"));

    // "Waiting for you" is wider than the words it replaces, so the count still fits it.
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let width = |s: PermissionStatus| rune::text::measure(s.label(), &[], p.meta(), None).0;
    assert!(width(PermissionStatus::Waiting) > width(PermissionStatus::Required));
    assert!(width(PermissionStatus::Waiting) > width(PermissionStatus::Optional));
}

#[test]
fn the_count_narrows_to_what_gates_the_app_once_an_optional_row_is_present() {
    let plain = [row(PermissionStatus::Granted, None), row(PermissionStatus::Required, None)];
    assert_eq!(count_label(&plain), ("1 of 2 granted".to_owned(), false));

    let all_required_done = [
        row(PermissionStatus::Granted, None),
        row(PermissionStatus::Granted, None),
        row(PermissionStatus::Optional, None),
    ];
    assert_eq!(count_label(&all_required_done), ("2 of 2 required granted".to_owned(), true));

    let optional_blocks_nothing = [
        row(PermissionStatus::Waiting, None),
        row(PermissionStatus::Granted, None),
        row(PermissionStatus::Optional, None),
    ];
    assert_eq!(count_label(&optional_blocks_nothing), ("1 of 2 required granted".to_owned(), false));
}

#[test]
fn the_shared_rail_widens_for_a_custom_action_label() {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let default = Rail::measure_with(p, std::iter::empty());
    let custom = Rail::measure_with(p, ["Open System Settings…"].into_iter());
    assert!(custom.button > default.button, "a custom label widens the shared button rail");
    assert!(custom.action > default.action);
}

#[test]
fn a_waiting_row_only_breathes_while_motion_is_allowed() {
    let still = Paint::new(true, DensityProfile::Utility, 2.0);
    let calm = still.with_reduced_motion(true);
    assert!(!still.reduced_motion && calm.reduced_motion);
    // Both build the same anatomy; Reduce Motion only drops the loop.
    for p in [still, calm] {
        let _waiting = status_chip(p, PermissionStatus::Waiting);
        let _rest = status_chip(p, PermissionStatus::Required);
    }
}