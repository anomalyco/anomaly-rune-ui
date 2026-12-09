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