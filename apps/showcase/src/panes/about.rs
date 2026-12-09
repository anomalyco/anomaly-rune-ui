//! About: the app's mark, copyable version with 1.2s checkmark morph, update check, feathered
//! release notes disclosure, and links.

use anomaly_rune_ui::{
    AboutLink, AboutPane, Paint, SettingsDisclosure, SettingsRow, SettingsSection, Toast,
};
use rune::{El, Tx};
use rune_theme_opencode::icons;

use crate::state::Studio;

pub fn render(s: &Studio, p: Paint) -> El {
    let release_notes = SettingsSection::new("release-notes", "Release notes")
        .row(
            SettingsDisclosure::new(
                "whats-new",
                format!("What's new in {}", s.about.version),
                s.about.release_notes_open,
            )
            .icon(&icons::OUTLINE_LIST_CHANGELOG)
            .summary("3 highlights")
            .on_toggle(|s: &mut Studio| s.about.release_notes_open = !s.about.release_notes_open)
            .row(
                SettingsRow::new("note-toasts", "Sonner toast stack")
                    .description("Stacked notifications with hover-spread, timer pause, and Undo actions.")
                    .build(p),
            )
            .row(
                SettingsRow::new("note-responsive", "Responsive shell & inline search")
                    .description("Collapses cleanly below 800 pt and jumps directly to any setting row.")
                    .build(p),
            )
            .row(
                SettingsRow::new("note-palette", "Command palette drill-down")
                    .description("Word-boundary fuzzy highlights, nested steps, and full Combobox ARIA.")
                    .build(p),
            )
            .build(p),
        )
        .build(p);

    AboutPane::new("Anomaly Studio", s.about.version.clone())
        .tagline("A fake Anomaly utility, built from the shared UI kit.")
        .build_id("2026.12.08")
        .channel(s.general.channel)
        .update(s.about.update.clone())
        .on_update(|s: &mut Studio, tx: &mut Tx| s.update_action(tx))
        .copy_version(p, &s.copy_version, |s: &mut Studio| &mut s.copy_version, |s: &mut Studio, tx: &mut Tx| {
            s.toast(Toast::success("Copied version diagnostics").key("copy-version"), tx);
        })
        .extra(release_notes)
        .link(AboutLink::new(
            "changelog",
            &icons::OUTLINE_LIST_CHANGELOG,
            "What's new",
            "Every change since the last release.",
        ))
        .link(AboutLink::new(
            "docs",
            &icons::FILE_DOCUMENT,
            "Documentation",
            "How the shared components fit together.",
        ))
        .link(AboutLink::new("source", &icons::GITHUB, "Source", "anomalyco/anomaly-rune-ui on GitHub."))
        .on_link(|s: &mut Studio, id: &str, tx: &mut Tx| {
            s.toast(Toast::new(format!("Would open {id}")), tx);
        })
        .copyright("© 2026 Anomaly. Alpha: this kit breaks freely.")
        .build(p)
}
