//! Permissions: what Anomaly Studio needs from macOS, each with its state and the one thing to
//! do about it, backed by Undo-capable Sonner toasts.

use anomaly_rune_ui::motion::tactile_press;
use anomaly_rune_ui::{Callout, Paint, PermissionChecklist, PermissionRow, PermissionStatus, Toast, page};
use rune::{El, Tx};
use rune_kit::{Button, ButtonMetrics, ButtonVariant, ControlSize};

use crate::state::{Studio, permissions};

pub fn render(s: &Studio, p: Paint) -> El {
    let all = s.permissions.iter().all(|status| status.is_granted());
    let button = if all {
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
    // A ghost button's label sits its padding in from its edge: bleed it out so the label ends
    // on the rail the row buttons end on, and only the hover fill reaches past it.
    let accessory = tactile_press(button, p).mr(-ghost_padding(p));

    let mut checklist = PermissionChecklist::new("system", "System access").accessory(accessory);
    let mut pending = Vec::new();
    for (index, (permission, status)) in permissions().into_iter().zip(s.permissions).enumerate() {
        if status == PermissionStatus::NeedsRestart {
            pending.push(permission.title);
        }
        checklist = checklist.row(
            PermissionRow::new(permission.key, permission.icon, permission.title, permission.purpose, status)
                .highlighted(s.search.is_highlighted(permission.key))
                .on_action(move |s: &mut Studio, _: &mut Tx| s.advance_permission(index)),
        );
    }

    // Only the relaunch earns a note: one relaunch applies every pending permission, which no
    // single row can say. Missing and granted permissions already speak for themselves above.
    let note = relaunch_note(&pending).map(|copy| {
        Callout::info("permissions-note", "Relaunch to finish")
            .description(copy)
            .role("status")
            .build(p)
    });
    page(p, "permissions", std::iter::once(checklist.build(p)).chain(note))
}

/// A small button's padding beside its label.
fn ghost_padding(p: Paint) -> f32 {
    p.k.metrics.button.unwrap_or_else(|| ButtonMetrics::kit(p.k)).get(ControlSize::Small).padding_x
}

/// "Accessibility and Screen Recording take effect after Anomaly Studio relaunches."
fn relaunch_note(pending: &[&str]) -> Option<String> {
    let names = match pending {
        [] => return None,
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    let verb = if pending.len() == 1 { "takes" } else { "take" };
    Some(format!("{names} {verb} effect after Anomaly Studio relaunches."))
}