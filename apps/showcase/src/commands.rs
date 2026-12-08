//! Everything ⌘K can do in Anomaly Studio, and running it.

use anomaly_rune_ui::{DensityProfile, PaletteItem, ScrimBounds};
use rune::Tx;
use rune_theme_opencode::icons;

use crate::state::{ModalKind, PRIMARY, Pane, Studio};

const GO: &str = "Go to";
const LOOK: &str = "Appearance";
const MODALS: &str = "Modals";
const ACTIONS: &str = "Actions";

pub fn items(s: &Studio, dark: bool) -> Vec<PaletteItem> {
    let mut items: Vec<PaletteItem> = Pane::ALL
        .into_iter()
        .map(|pane| {
            let digit = pane.digit().to_string();
            PaletteItem::new(format!("go-{}", pane.key()), pane.title(), GO)
                .icon(pane.icon())
                .subtitle("Pane")
                .keys(&[PRIMARY, &digit])
                .aliases(aliases(pane))
        })
        .collect();
    items.extend([
        PaletteItem::new("light", "Light appearance", LOOK)
            .icon(&icons::APPEARANCE)
            .subtitle(if dark { "Switch" } else { "Current" })
            .aliases(&["theme", "day"]),
        PaletteItem::new("dark", "Dark appearance", LOOK)
            .icon(&icons::APPEARANCE)
            .subtitle(if dark { "Current" } else { "Switch" })
            .aliases(&["theme", "night"]),
    ]);
    for profile in DensityProfile::ALL {
        let current = profile == s.profile;
        items.push(
            PaletteItem::new(format!("density-{}", profile.label().to_lowercase()), format!("{} density", profile.label()), LOOK)
                .icon(&icons::SLIDERS)
                .subtitle(if current { "Current" } else { "Profile" })
                .aliases(&["density", "spacing", "profile"]),
        );
    }
    items.extend([
        PaletteItem::new("modal-confirm", "Open confirmation modal", MODALS).icon(&icons::LAYOUT_RIGHT).subtitle("Narrow · 460"),
        PaletteItem::new("modal-form", "Open form modal", MODALS).icon(&icons::LAYOUT_RIGHT).subtitle("Medium · 560"),
        PaletteItem::new("modal-reference", "Open reference modal", MODALS)
            .icon(&icons::LAYOUT_RIGHT)
            .subtitle("Wide · 640")
            .aliases(&["keyboard", "cheatsheet"]),
        PaletteItem::new("scrim-inset", "Content-inset scrim", MODALS)
            .icon(&icons::LAYOUT_LEFT_PARTIAL)
            .subtitle(if s.scrim == ScrimBounds::ContentInset { "Current" } else { "Scrim" }),
        PaletteItem::new("scrim-window", "Full-window scrim", MODALS)
            .icon(&icons::LAYOUT_LEFT_FULL)
            .subtitle(if s.scrim == ScrimBounds::Window { "Current" } else { "Scrim" }),
        PaletteItem::new("check-updates", "Check for updates", ACTIONS).icon(&icons::REFRESH).aliases(&["upgrade", "version"]),
        PaletteItem::new("grant-all", "Grant all permissions", ACTIONS).icon(&icons::CIRCLE_CHECK).aliases(&["allow"]),
        PaletteItem::new("reset-permissions", "Reset permissions", ACTIONS).icon(&icons::OUTLINE_RESET),
        PaletteItem::new("reset-shortcuts", "Reset shortcuts", ACTIONS).icon(&icons::OUTLINE_RESET).aliases(&["hotkeys"]),
        PaletteItem::new("toggle-login", "Toggle launch at login", ACTIONS).icon(&icons::OUTLINE_ROTATE_CLOCKWISE).aliases(&["startup"]),
    ]);
    items
}

fn aliases(pane: Pane) -> &'static [&'static str] {
    match pane {
        Pane::General => &["prefs", "preferences", "settings"],
        Pane::Shortcuts => &["keys", "hotkeys", "keyboard"],
        Pane::Appearance => &["theme", "colors", "type"],
        Pane::Permissions => &["privacy", "access", "microphone"],
        Pane::Modals => &["dialogs", "sheets"],
        Pane::About => &["version", "updates"],
    }
}

/// Runs the command `id` (the palette has already closed).
pub fn run(s: &mut Studio, id: &str, tx: &mut Tx) {
    if let Some(pane) = id.strip_prefix("go-").and_then(|key| Pane::ALL.into_iter().find(|p| p.key() == key)) {
        s.go(pane);
        return;
    }
    if let Some(profile) =
        id.strip_prefix("density-").and_then(|name| DensityProfile::ALL.into_iter().find(|p| p.label().eq_ignore_ascii_case(name)))
    {
        s.profile = profile;
        s.notify(format!("{} density", profile.label()), tx);
        return;
    }
    match id {
        "light" => s.set_dark(false, tx),
        "dark" => s.set_dark(true, tx),
        "modal-confirm" => s.open_modal(ModalKind::Confirm),
        "modal-form" => s.open_modal(ModalKind::Form),
        "modal-reference" => s.open_modal(ModalKind::Reference),
        "scrim-inset" => s.scrim = ScrimBounds::ContentInset,
        "scrim-window" => s.scrim = ScrimBounds::Window,
        "check-updates" => {
            s.go(Pane::About);
            s.update_action(tx);
        }
        "grant-all" => {
            s.grant_all();
            s.notify("All permissions granted", tx);
        }
        "reset-permissions" => s.reset_permissions(),
        "reset-shortcuts" => {
            s.reset_shortcuts();
            s.notify("Shortcuts reset", tx);
        }
        "toggle-login" => s.general.launch_at_login = !s.general.launch_at_login,
        _ => {}
    }
}
