//! Anomaly Studio: a fake Anomaly desktop utility that puts every `anomaly-rune-ui` component
//! where a real app would. ⌘K (Ctrl+K off macOS) opens Quick Jump from anywhere; ⌘1–⌘6 switch
//! panes; the sidebar's foot switches appearance and density live.

#![forbid(unsafe_code)]

mod chrome;
mod commands;
mod panes;
mod state;

use anomaly_rune_ui::WINDOW;
use rune::{App, AppSpec, Chrome, Key, KeyEvent, Tx, WindowOptions};

use state::{ModalKind, Pane, Studio};

/// Keys nothing focused took: ⌘K toggles Quick Jump, ⌘1–⌘6 switch panes, Escape closes the
/// palette or a modal.
fn on_key(s: &mut Studio, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if ev.is_command('k') && !ev.mods.shift && !ev.mods.alt {
        if s.modal.is_none() {
            s.palette.toggle();
        }
        return true;
    }
    if ev.key == Key::Escape {
        if s.palette.is_open() {
            s.palette.close();
            return true;
        }
        if s.modal.take().is_some() {
            return true;
        }
    }
    if s.modal.is_none()
        && !s.palette.is_open()
        && !ev.mods.shift
        && !ev.mods.alt
        && let Key::Command(digit) = ev.key
        && let Some(pane) = Pane::from_digit(digit)
    {
        s.go(pane);
        return true;
    }
    false
}

fn poll(s: &mut Studio, now: f64, _tx: &mut Tx) -> bool {
    s.tick(now)
}

fn spec() -> AppSpec<Studio> {
    AppSpec {
        min_size: Some(WINDOW.min),
        scenes: &[
            ("general", |_| {}),
            ("dark", |s| s.dark = Some(true)),
            ("light", |s| s.dark = Some(false)),
            ("vault", |s| s.profile = anomaly_rune_ui::DensityProfile::Vault),
            ("workspace", |s| s.profile = anomaly_rune_ui::DensityProfile::Workspace),
            ("shortcuts", |s| s.go(Pane::Shortcuts)),
            ("appearance", |s| s.go(Pane::Appearance)),
            ("permissions", |s| s.go(Pane::Permissions)),
            ("modals", |s| s.go(Pane::Modals)),
            ("about", |s| s.go(Pane::About)),
            ("palette", |s| s.palette.open()),
            ("confirm", |s| s.open_modal(ModalKind::Confirm)),
            ("form", |s| s.open_modal(ModalKind::Form)),
            ("reference", |s| s.open_modal(ModalKind::Reference)),
        ],
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Anomaly Studio", WINDOW.size, Studio::default, chrome::view)
    }
}

fn app() -> App<Studio> {
    App::new(spec())
        .chrome(Chrome { full_size_content: true, traffic_lights: Some((18.0, 18.0)), drag_regions: true })
        .window_options(WindowOptions { min_size: Some(WINDOW.min), resizable: true, ..Default::default() })
}

fn main() {
    app().run();
}

#[cfg(test)]
mod tests;
