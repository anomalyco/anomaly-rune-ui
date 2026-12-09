//! Permissions: what Anomaly Studio needs from macOS, each with its state and the one thing to
//! do about it, backed by Undo-capable Sonner toasts.

use anomaly_rune_ui::{Callout, Paint, PermissionChecklist, PermissionRow, PermissionStatus, Toast, page};
use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, ControlSize};

use crate::state::{Studio, permissions};

pub fn render(s: &Studio, p: Paint) -> El {
    let all = s.permissions.iter().all(|status| status.is_granted());
    let accessory = if all {
        Button::new("Reset").on_press_tx(|s: &mut Studio, tx: &mut Tx| {
            s.reset_permissions();
            s.toast(Toast::warning("Permissions reset").action("undo-permissions", "Undo"), tx);
        })
    } else {
        Button::new("Grant all").on_press_tx(|s: &mut Studio, tx: &mut Tx| {
            s.grant_all();
            s.toast(Toast::success("All permissions granted").action("undo-permissions", "Undo"), tx);
        })
    }
    .variant(ButtonVariant::GhostMuted)
    .control_size(ControlSize::Small)
    .build(p.k)
    .key("permissions-accessory");

    let mut checklist = PermissionChecklist::new("system", "System access").accessory(accessory);
    for (index, (permission, status)) in permissions().into_iter().zip(s.permissions).enumerate() {
        checklist = checklist.row(
            PermissionRow::new(permission.key, permission.icon, permission.title, permission.purpose, status)
                .highlighted(s.search.is_highlighted(permission.key))
                .on_action(move |s: &mut Studio, _: &mut Tx| s.advance_permission(index)),
        );
    }

    let note = if s.permissions.contains(&PermissionStatus::NeedsRestart) {
        Callout::info("permissions-note", "A relaunch finishes the job")
            .description("macOS applies Accessibility and Screen Recording only after Anomaly Studio restarts.")
    } else if all {
        Callout::success("permissions-note", "All set").description("Dictation, capture and notifications all work.")
    } else {
        Callout::warning("permissions-note", "Some features are off")
            .description("Allow the permissions above to turn them on.")
    };
    page(p, "permissions", [checklist.build(p), note.role("status").build(p)])
}
