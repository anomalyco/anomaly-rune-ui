//! Permissions: what Anomaly Studio needs from macOS, each with its state and the one thing to
//! do about it.

use anomaly_rune_ui::{Paint, PermissionChecklist, PermissionRow, PermissionStatus, page};
use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Callout, ControlSize};

use crate::state::{Studio, permissions};

pub fn render(s: &Studio, p: Paint) -> El {
    let all = s.permissions.iter().all(|status| status.is_granted());
    let accessory = if all {
        Button::new("Reset").on_press(|s: &mut Studio| s.reset_permissions())
    } else {
        Button::new("Grant all").on_press_tx(|s: &mut Studio, tx: &mut Tx| {
            s.grant_all();
            s.notify("All permissions granted", tx);
        })
    }
    .variant(ButtonVariant::GhostMuted)
    .control_size(ControlSize::Small)
    .build(p.k)
    .key("permissions-accessory");
    let mut checklist = PermissionChecklist::new("system", "System access").accessory(accessory);
    for (index, (permission, status)) in permissions().into_iter().zip(s.permissions).enumerate() {
        let row = PermissionRow::new(permission.key, permission.icon, permission.title, permission.purpose, status)
            .build(p, move |s: &mut Studio, _: &mut Tx| s.advance_permission(index));
        checklist = checklist.row(status, row);
    }
    let note = if s.permissions.contains(&PermissionStatus::NeedsRestart) {
        Callout::info()
            .title("A relaunch finishes the job")
            .description("macOS applies Accessibility and Screen Recording only after Anomaly Studio restarts.")
    } else if all {
        Callout::success().title("All set").description("Dictation, capture and notifications all work.")
    } else {
        Callout::warning().title("Some features are off").description("Allow the permissions above to turn them on.")
    };
    page(p, "permissions", [checklist.build(p), note.build(p.k).key("permissions-note")])
}
