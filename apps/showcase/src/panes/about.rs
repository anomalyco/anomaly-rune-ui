//! About: the app's mark, an inline copy-version button with a checkmark morph, the update
//! check with this version's notes folded into the same card, and links.

use anomaly_rune_ui::{AboutLink, AboutPane, Paint, SettingsDisclosure, SettingsRow, Toast};
use rune::{El, Tx};
use rune_theme_opencode::icons;

use crate::state::Studio;

pub fn render(s: &Studio, p: Paint) -> El {
    let whats_new =
        SettingsDisclosure::new("whats-new", format!("What's new in {}", s.about.version), s.about.release_notes_open)
            .icon(&icons::OUTLINE_LIST_CHANGELOG)
            .summary("3 highlights")
            .on_toggle(|s: &mut Studio| s.about.release_notes_open = !s.about.release_notes_open)
            .row(
                SettingsRow::new("note-toasts", "Stacking toasts")
                    .icon(&icons::NOTIFICATIONS)
                    .description("Spread out on hover, wait while you read, and offer Undo.")
                    .build(p),
            )
            .row(
                SettingsRow::new("note-responsive", "Adaptive window")
                    .icon(&icons::LAYOUT_LEFT)
                    .description("Below 800 pt the sidebar becomes a top bar. Search jumps to any setting.")
                    .build(p),
            )
            .row(
                SettingsRow::new("note-palette", "Command palette steps")
                    .icon(&icons::MAGNIFYING_GLASS_MENU)
                    .description("Commands can open a second step. Matches highlight at word starts.")
                    .build(p),
            )
            .build(p);

    AboutPane::new("Anomaly Studio", s.about.version.clone())
        .tagline("The shared Anomaly UI kit, in a working app.")
        .build_id("2026.12.08")
        .channel(s.general.channel)
        .update(s.about.update.clone())
        .on_update(|s: &mut Studio, tx: &mut Tx| s.update_action(tx))
        .update_row(whats_new)
        // The checkmark is the confirmation: no toast on top of it.
        .copy_version(p, &s.copy_version, |s: &mut Studio| &mut s.copy_version, |_: &mut Studio, _: &mut Tx| {})
        .link(AboutLink::new(
            "changelog",
            &icons::OUTLINE_LIST_CHANGELOG,
            "Release history",
            "Every version, newest first.",
        ))
        .link(AboutLink::new("docs", &icons::FILE_DOCUMENT, "Documentation", "Components, theming and density."))
        .link(AboutLink::new("source", &icons::GITHUB, "Source", "github.com/anomalyco/anomaly-rune-ui"))
        .on_link(|s: &mut Studio, id: &str, tx: &mut Tx| {
            s.toast(Toast::new(format!("Would open {id}")), tx);
        })
        .copyright("© 2026 Anomaly")
        .build(p)
}
