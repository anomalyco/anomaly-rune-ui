//! The General pane's header `⋯` menu: export, copy diagnostics and reset, each answered with a
//! toast. ⇧⌘E runs the export from anywhere, as the menu's keycaps promise.

use anomaly_rune_ui::{ActionMenu, MenuEntry, MenuItem, Paint, Toast};
use rune::{Align, El, Side, Tx};
use rune_kit::{ControlSize, IconButton, IconButtonVariant};
use rune_theme_opencode::icons;

use crate::state::{PRIMARY, Studio};

/// The header button's element key, which the open menu anchors to and returns focus to.
pub const MORE_KEY: &str = "general-more";

pub const EXPORT: &str = "export-settings";
pub const DIAGNOSTICS: &str = "copy-diagnostics";
pub const RESET: &str = "reset-workspace";

/// How far a Regular icon button's dots end inside its own edge: pulled in by the row inset
/// less this, they end on the rail every row's control ends on.
const DOTS_INSET: f32 = 7.0;
/// Wide enough that "Export settings" and its three caps never truncate.
const MENU_W: f32 = 248.0;

/// The menu's commands, in order: two everyday ones, then the destructive one on its own.
pub fn entries() -> Vec<MenuEntry> {
    vec![
        MenuItem::new(EXPORT, "Export settings").icon(&icons::OUTLINE_SHARE).shortcut(&["⇧", PRIMARY, "E"]).into(),
        MenuItem::new(DIAGNOSTICS, "Copy diagnostics").icon(&icons::COPY).into(),
        MenuEntry::Separator,
        MenuItem::new(RESET, "Reset workspace…").icon(&icons::RESET).danger(true).into(),
    ]
}

/// The quiet `⋯` button for the pane header; mounts the open menu on `layer`.
pub fn header_button(s: &Studio, p: Paint, layer: &mut Vec<El>) -> El {
    let entries = entries();
    let menu = ActionMenu::new("general-actions", &entries, &s.general_menu, |s: &mut Studio| &mut s.general_menu)
        .label("General actions")
        .placement(Side::Bottom, Align::End)
        .min_width(MENU_W)
        .on_choose(run);
    let button = IconButton::new(&icons::OUTLINE_DOTS)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .label("More actions")
        .build(p.k)
        .key(MORE_KEY)
        .mr(p.m.row_px - DOTS_INSET);
    let button = menu.trigger(button);
    menu.mount(p, MORE_KEY, layer);
    button
}

/// Runs a chosen command and says what happened.
pub fn run(s: &mut Studio, id: &str, tx: &mut Tx) {
    match id {
        EXPORT => s.toast(
            Toast::success("Settings exported").description("anomaly-studio-settings.json is in Downloads."),
            tx,
        ),
        DIAGNOSTICS => {
            let appearance = match s.dark {
                Some(true) => "Dark",
                Some(false) => "Light",
                None => "System",
            };
            let copy = format!("Version {} · {} · {}", s.about.version, s.profile.label(), appearance);
            s.toast(Toast::new("Diagnostics copied").description(copy), tx);
        }
        RESET => {
            s.prev_general = Some(std::mem::take(&mut s.general));
            s.toast(
                Toast::warning("Workspace reset")
                    .description("General settings are back to their defaults.")
                    .action("undo-general", "Undo"),
                tx,
            );
        }
        _ => {}
    }
}

/// Puts back the General settings a reset replaced.
pub fn undo_reset(s: &mut Studio, tx: &mut Tx) {
    if let Some(prev) = s.prev_general.take() {
        s.general = prev;
        s.toast(Toast::new("Restored previous settings"), tx);
    }
}