//! Everything ⌘K can do in Anomaly Studio, including drill-down submenu steps for Appearance,
//! Density, Shell, and Modals, plus leaf actions that fire Sonner toasts.

use anomaly_rune_ui::{DensityProfile, PaletteItem, PaletteStep, ScrimBounds, ShellStyle, Toast};
use rune::Icon;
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
        PaletteItem::new("menu-appearance", "Switch appearance…", LOOK)
            .icon(&icons::APPEARANCE)
            .subtitle(if dark { "Dark" } else { "Light" })
            .aliases(&["theme", "dark", "light", "day", "night"])
            .submenu(),
        PaletteItem::new("menu-density", "Switch density…", LOOK)
            .icon(&icons::SLIDERS)
            .subtitle(s.profile.label())
            .aliases(&["density", "spacing", "profile", "utility", "vault", "workspace"])
            .submenu(),
        PaletteItem::new("menu-shell", "Switch shell…", LOOK)
            .icon(&icons::LAYOUT_LEFT_PARTIAL)
            .subtitle(s.shell.label())
            .aliases(&["shell", "frame", "layout", "panel", "hairline", "island", "floating"])
            .submenu(),
        PaletteItem::new("menu-modals", "Open modal…", MODALS)
            .icon(&icons::LAYOUT_RIGHT)
            .subtitle("Narrow, Medium, Wide")
            .aliases(&["dialog", "sheet", "confirm", "form", "reference"])
            .submenu(),
        PaletteItem::new("toggle-sidebar", if s.sidebar.open { "Hide sidebar" } else { "Show sidebar" }, LOOK)
            .icon(if s.sidebar.open { &icons::LAYOUT_LEFT_FULL } else { &icons::LAYOUT_LEFT })
            .keys(&[PRIMARY, "\\"])
            .aliases(&["sidebar", "collapse", "expand", "navigation"]),
        PaletteItem::new("scrim-toggle", "Toggle scrim bounds", MODALS)
            .icon(&icons::LAYOUT_LEFT_PARTIAL)
            .subtitle(match s.scrim {
                ScrimBounds::ContentInset => "Content inset",
                ScrimBounds::Window => "Full window",
            })
            .aliases(&["scrim", "inset", "window"]),
        PaletteItem::new("check-updates", "Check for updates", ACTIONS)
            .icon(&icons::REFRESH)
            .aliases(&["upgrade", "version"]),
        PaletteItem::new("grant-all", "Grant all permissions", ACTIONS)
            .icon(&icons::CIRCLE_CHECK)
            .aliases(&["allow"]),
        PaletteItem::new("reset-permissions", "Reset permissions", ACTIONS)
            .icon(&icons::OUTLINE_RESET),
        PaletteItem::new("reset-shortcuts", "Reset shortcuts", ACTIONS)
            .icon(&icons::OUTLINE_RESET)
            .aliases(&["hotkeys"]),
        PaletteItem::new("toggle-login", "Toggle launch at login", ACTIONS)
            .icon(&icons::OUTLINE_ROTATE_CLOCKWISE)
            .aliases(&["startup"]),
        PaletteItem::new("sample-toast", "Show sample toast", ACTIONS)
            .icon(&icons::NOTIFICATIONS)
            .subtitle("Repeat to pulse")
            .aliases(&["notify", "sonner", "pulse"]),
    ]);
    items
}

pub fn appearance_step(dark: bool) -> PaletteStep {
    PaletteStep::new(
        "appearance",
        "Appearance",
        vec![
            PaletteItem::new("light", "Light appearance", LOOK)
                .icon(&icons::APPEARANCE)
                .subtitle(if dark { "Switch" } else { "Current" })
                .aliases(&["day"]),
            PaletteItem::new("dark", "Dark appearance", LOOK)
                .icon(&icons::APPEARANCE)
                .subtitle(if dark { "Current" } else { "Switch" })
                .aliases(&["night"]),
        ],
    )
}

pub fn density_step(current: DensityProfile) -> PaletteStep {
    let items = DensityProfile::ALL
        .into_iter()
        .map(|profile| {
            let sub = if profile == current { "Current" } else { "Profile" };
            PaletteItem::new(
                format!("density-{}", profile.label().to_lowercase()),
                format!("{} density", profile.label()),
                LOOK,
            )
            .icon(&icons::SLIDERS)
            .subtitle(sub)
        })
        .collect();
    PaletteStep::new("density", "Density", items)
}

/// The three shells, the current one marked.
pub fn shell_step(current: ShellStyle) -> PaletteStep {
    let items = ShellStyle::ALL
        .into_iter()
        .map(|style| {
            let (icon, blurb): (&'static Icon, _) = match style {
                ShellStyle::FloatingPanel => (&icons::LAYOUT_LEFT_FULL, "Floating content panel"),
                ShellStyle::FlushHairline => (&icons::LAYOUT_LEFT, "Flush sidebar, one hairline"),
                ShellStyle::FloatingSidebar => (&icons::LAYOUT_LEFT_PARTIAL, "Floating sidebar island"),
            };
            PaletteItem::new(shell_id(style), format!("{} shell", style.label()), LOOK)
                .icon(icon)
                .subtitle(if style == current { "Current" } else { blurb })
        })
        .collect();
    PaletteStep::new("shell", "Shell", items)
}

/// The command id that picks `style`: `shell-panel`, `shell-hairline` or `shell-island`.
pub fn shell_id(style: ShellStyle) -> String {
    format!("shell-{}", style.label().to_lowercase())
}

pub fn modals_step() -> PaletteStep {
    PaletteStep::new(
        "modals",
        "Modals",
        vec![
            PaletteItem::new("modal-confirm", "Confirmation modal", MODALS)
                .icon(&icons::CIRCLE_EXCLAMATION)
                .subtitle("Narrow · 460"),
            PaletteItem::new("modal-form", "Form modal", MODALS)
                .icon(&icons::EDIT)
                .subtitle("Medium · 560"),
            PaletteItem::new("modal-reference", "Reference modal", MODALS)
                .icon(&rune_kit::glyphs::KEYBOARD)
                .subtitle("Wide · 640")
                .aliases(&["keyboard", "cheatsheet"]),
        ],
    )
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

/// Runs the command `id` (leaf commands have already closed the palette; submenu items keep it
/// open and push a drill-down step).
pub fn run(s: &mut Studio, id: &str, tx: &mut Tx) {
    if let Some(pane) = id.strip_prefix("go-").and_then(Pane::from_key) {
        s.go(pane);
        return;
    }
    if let Some(profile) = id
        .strip_prefix("density-")
        .and_then(|name| DensityProfile::ALL.into_iter().find(|p| p.label().eq_ignore_ascii_case(name)))
    {
        s.set_profile(profile);
        s.toast(Toast::success(format!("{} density", profile.label())), tx);
        return;
    }
    if let Some(style) = ShellStyle::ALL.into_iter().find(|style| shell_id(*style) == id) {
        // The frame swaps in one frame, as the Appearance pane's switch does.
        tx.instant();
        s.shell = style;
        s.toast(Toast::new(format!("{} shell", style.label())), tx);
        return;
    }
    match id {
        "menu-appearance" => {
            let dark = s.dark.unwrap_or(false);
            s.palette.push_step(appearance_step(dark));
        }
        "menu-density" => s.palette.push_step(density_step(s.profile)),
        "menu-shell" => s.palette.push_step(shell_step(s.shell)),
        "menu-modals" => s.palette.push_step(modals_step()),
        "light" => {
            s.set_dark(false, tx);
            s.toast(Toast::new("Light appearance"), tx);
        }
        "dark" => {
            s.set_dark(true, tx);
            s.toast(Toast::new("Dark appearance"), tx);
        }
        "toggle-sidebar" => s.sidebar.toggle(),
        "modal-confirm" => s.open_modal(ModalKind::Confirm),
        "modal-form" => s.open_modal(ModalKind::Form),
        "modal-reference" => s.open_modal(ModalKind::Reference),
        "scrim-toggle" => {
            s.scrim = match s.scrim {
                ScrimBounds::ContentInset => ScrimBounds::Window,
                ScrimBounds::Window => ScrimBounds::ContentInset,
            };
            let label = match s.scrim {
                ScrimBounds::ContentInset => "Content-inset scrim",
                ScrimBounds::Window => "Full-window scrim",
            };
            s.toast(Toast::new(label), tx);
        }
        "check-updates" => {
            s.go(Pane::About);
            s.update_action(tx);
        }
        "grant-all" => {
            s.grant_all();
            s.toast(Toast::success("All permissions granted").action("undo-permissions", "Undo"), tx);
        }
        "reset-permissions" => {
            s.reset_permissions();
            s.toast(Toast::warning("Permissions reset").action("undo-permissions", "Undo"), tx);
        }
        "reset-shortcuts" => {
            s.reset_shortcuts();
            s.toast(Toast::new("Shortcuts reset").action("undo-shortcuts", "Undo"), tx);
        }
        "toggle-login" => {
            s.general.launch_at_login = !s.general.launch_at_login;
            let state = if s.general.launch_at_login { "On" } else { "Off" };
            s.toast(Toast::new(format!("Launch at login: {state}")), tx);
        }
        "sample-toast" => {
            s.toast(
                Toast::success("Saved workspace")
                    .key("sample-save")
                    .description("Trigger again while in front to pulse."),
                tx,
            );
        }
        _ => {}
    }
}
