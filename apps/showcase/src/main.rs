//! Anomaly Studio: a fake Anomaly desktop utility that puts every `anomaly-rune-ui` component
//! where a real app would. ⌘K (Ctrl+K off macOS) opens Quick Jump from anywhere; ⌘1–⌘6 switch
//! panes; ⌘\ or ⌘B hides and shows the sidebar; the sidebar's head filters settings inline; the
//! foot switches appearance and density; the Appearance pane and ⌘K's "Switch shell…" pick the
//! window's shell (a floating panel, a flush hairline or a floating sidebar island).

#![forbid(unsafe_code)]

mod actions;
mod chrome;
mod commands;
mod panes;
mod state;

use anomaly_rune_ui::{ShellStyle, WINDOW};
use rune::{App, AppSpec, Chrome, Key, KeyEvent, Tx, WindowOptions};

use state::{ModalKind, Pane, Studio};

/// Keys nothing focused took: ⌘K toggles Quick Jump, ⌘\ and ⌘B the sidebar, ⇧⌘E exports
/// settings, and ⌘1–⌘6 switch panes. Escape dismissal for modals and the palette is handled
/// natively by Rune's `.modal(...)`.
fn on_key(s: &mut Studio, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let plain = !ev.mods.shift && !ev.mods.alt;
    if ev.is_command('e') && ev.mods.shift && !ev.mods.alt && s.modal.is_none() {
        actions::run(s, actions::EXPORT, tx);
        return true;
    }
    if ev.is_command('k') && plain {
        if s.modal.is_none() {
            s.palette.toggle();
            // A keyboard-summoned overlay appears and leaves in the frame it's asked for.
            tx.instant();
        }
        return true;
    }
    if (ev.is_command('\\') || ev.is_command('b')) && plain && s.modal.is_none() && !s.palette.is_open() {
        s.sidebar.toggle();
        return true;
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

/// The General pane with its header menu open from the keyboard, its first command lit.
fn open_general_menu(s: &mut Studio) {
    s.go(Pane::General);
    s.general_menu.open_from_keyboard(&actions::entries());
}

/// The General pane in `style`, dark or light.
fn set_shell(s: &mut Studio, style: ShellStyle, dark: bool) {
    s.go(Pane::General);
    s.shell = style;
    s.dark = Some(dark);
}

/// The General pane with its language picker open and the keyboard's highlight one row down.
fn open_language_picker(s: &mut Studio) {
    s.go(Pane::General);
    let options = panes::general::language_options();
    s.general.language_picker.open_from_keyboard(&options, Some("en"));
    s.general.language_picker.select_next(&options);
}

fn poll(s: &mut Studio, now: f64, tx: &mut Tx) -> bool {
    s.tick(now, tx)
}

fn spec() -> AppSpec<Studio> {
    AppSpec {
        min_size: Some(WINDOW.min),
        scenes: &[
            ("general", |_| {}),
            ("dark", |s| s.dark = Some(true)),
            ("light", |s| s.dark = Some(false)),
            ("vault", |s| s.set_profile(anomaly_rune_ui::DensityProfile::Vault)),
            ("workspace", |s| s.set_profile(anomaly_rune_ui::DensityProfile::Workspace)),
            ("shortcuts", |s| s.go(Pane::Shortcuts)),
            ("appearance", |s| s.go(Pane::Appearance)),
            ("appearance-light", |s| {
                s.go(Pane::Appearance);
                s.dark = Some(false);
            }),
            ("permissions", |s| s.go(Pane::Permissions)),
            ("permissions-light", |s| {
                s.go(Pane::Permissions);
                s.dark = Some(false);
            }),
            ("shortcuts-listening", |s| {
                s.go(Pane::Shortcuts);
                s.shortcuts.dictation.begin();
            }),
            ("shortcuts-light", |s| {
                s.go(Pane::Shortcuts);
                s.dark = Some(false);
            }),
            ("about-light", |s| {
                s.go(Pane::About);
                s.dark = Some(false);
            }),
            ("modals-light", |s| {
                s.go(Pane::Modals);
                s.dark = Some(false);
            }),
            ("palette-light", |s| {
                s.dark = Some(false);
                s.palette.open();
            }),
            ("confirm-light", |s| {
                s.dark = Some(false);
                s.open_modal(ModalKind::Confirm);
            }),
            ("form-light", |s| {
                s.dark = Some(false);
                s.open_modal(ModalKind::Form);
            }),
            ("reference-light", |s| {
                s.dark = Some(false);
                s.open_modal(ModalKind::Reference);
            }),
            ("toasts-light", |s| {
                s.dark = Some(false);
                s.seed_sample_toasts();
            }),
            ("modals", |s| s.go(Pane::Modals)),
            ("about", |s| s.go(Pane::About)),
            ("palette", |s| s.palette.open()),
            ("palette-drilldown", |s| {
                s.palette.open();
                s.palette.push_step(commands::density_step(s.profile));
            }),
            ("confirm", |s| s.open_modal(ModalKind::Confirm)),
            ("form", |s| s.open_modal(ModalKind::Form)),
            ("form-error", |s| {
                s.open_modal(ModalKind::Form);
                s.form.name = rune::TextEdit::new("");
                s.form.name_error = Some(panes::modals::NAME_REQUIRED);
            }),
            ("form-picker", |s| {
                s.open_modal(ModalKind::Form);
                s.form.visibility_picker.open_from_keyboard(&panes::modals::visibility_options(), Some("team"));
            }),
            ("menu", open_general_menu),
            ("menu-light", |s| {
                s.dark = Some(false);
                open_general_menu(s);
            }),
            ("picker", open_language_picker),
            ("picker-light", |s| {
                s.dark = Some(false);
                open_language_picker(s);
            }),
            ("reference", |s| s.open_modal(ModalKind::Reference)),
            ("toasts", |s| s.seed_sample_toasts()),
            ("disclosure-open", |s| {
                s.go(Pane::General);
                s.general.sync_advanced_open = true;
            }),
            ("sidebar-closed", |s| {
                s.go(Pane::General);
                s.sidebar.open = false;
            }),
            ("shell-panel", |s| set_shell(s, ShellStyle::FloatingPanel, true)),
            ("shell-panel-light", |s| set_shell(s, ShellStyle::FloatingPanel, false)),
            ("shell-hairline", |s| set_shell(s, ShellStyle::FlushHairline, true)),
            ("shell-hairline-light", |s| set_shell(s, ShellStyle::FlushHairline, false)),
            ("shell-hairline-closed", |s| {
                set_shell(s, ShellStyle::FlushHairline, true);
                s.sidebar.open = false;
            }),
            ("shell-island", |s| set_shell(s, ShellStyle::FloatingSidebar, true)),
            ("shell-island-light", |s| set_shell(s, ShellStyle::FloatingSidebar, false)),
            ("shell-island-closed", |s| {
                set_shell(s, ShellStyle::FloatingSidebar, true);
                s.sidebar.open = false;
            }),
            ("palette-shell", |s| {
                s.palette.open();
                s.palette.push_step(commands::shell_step(s.shell));
            }),
            ("narrow", |s| s.go(Pane::General)),
            ("compact", |s| s.go(Pane::General)),
        ],
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Anomaly Studio", WINDOW.size, Studio::default, chrome::view)
    }
}

/// The window: full-size content with the traffic lights on the pane header's centre line, and
/// Rune's native Metal backend on macOS.
fn app() -> App<Studio> {
    native_gpu(
        App::new(spec())
            .chrome(Chrome { full_size_content: true, traffic_lights: Some((25.0, 25.0)), drag_regions: true })
            .window_options(WindowOptions::default().min_size(WINDOW.min).resizable(true)),
    )
}

#[cfg(target_os = "macos")]
fn native_gpu(app: App<Studio>) -> App<Studio> {
    app.gpu_backend(rune::GpuBackend::Metal)
}

#[cfg(not(target_os = "macos"))]
fn native_gpu(app: App<Studio>) -> App<Studio> {
    app
}

fn main() {
    app().run();
}

#[cfg(test)]
mod shell_tests;
#[cfg(test)]
mod tests;
