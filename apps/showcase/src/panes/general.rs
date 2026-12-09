//! General: the app's launch and language, sync (with its timing and conflict rules behind one
//! disclosure, and a copy-path button), the update channel, and privacy.

use anomaly_rune_ui::motion::tactile_press;
use anomaly_rune_ui::{
    Channel, CopyButton, Paint, Picker, PickerOption, Segmented, SettingsDisclosure, SettingsRow, SettingsSection,
    Toast, Tone, page,
};
use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, ControlSize};
use rune_theme_opencode::icons;

use crate::state::{CONFLICT_POLICIES, LANGUAGE_IDS, LANGUAGES, SYNC_INTERVALS, Studio};

/// The language picker's options: the system's language first, marked as such.
pub fn language_options() -> Vec<PickerOption> {
    LANGUAGE_IDS
        .iter()
        .zip(LANGUAGES)
        .enumerate()
        .map(|(index, (id, label))| {
            let option = PickerOption::new(*id, label);
            if index == 0 { option.detail("System") } else { option }
        })
        .collect()
}

pub fn render(s: &Studio, p: Paint, layer: &mut Vec<El>) -> El {
    let g = &s.general;
    let hi = |key: &str| s.search.is_highlighted(key);

    let open_at = Segmented::new("open-at-control", &["Last pane", "General", "Quick Jump"], Some(g.open_at))
        .label("Open at launch")
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.general.open_at = index)
        .build(p);
    let languages = language_options();
    let language = Picker::new(
        "language",
        &languages,
        LANGUAGE_IDS.get(g.language).copied(),
        &g.language_picker,
        |s: &mut Studio| &mut s.general.language_picker,
    )
    .label("Language")
    .on_choose(|s: &mut Studio, id, _| {
        s.general.language = LANGUAGE_IDS.iter().position(|l| *l == id).unwrap_or_default();
    })
    .build(p, layer);

    let app = SettingsSection::new("app", "App")
        .row(
            SettingsRow::new("login", "Launch at login")
                .icon(&icons::ENTER)
                .highlighted(hi("login"))
                .switch(g.launch_at_login, |s: &mut Studio, on| s.general.launch_at_login = on)
                .build(p),
        )
        .row(
            SettingsRow::new("menu-bar", "Show in menu bar")
                .icon(&icons::MONITOR)
                .highlighted(hi("menu-bar"))
                .switch(g.menu_bar, |s: &mut Studio, on| s.general.menu_bar = on)
                .build(p),
        )
        .row(
            SettingsRow::new("open-at", "Open at launch")
                .icon(&icons::WINDOW_CURSOR)
                .highlighted(hi("open-at"))
                .control(open_at)
                .build(p),
        )
        .row(
            SettingsRow::new("language", "Language")
                .icon(&icons::GLOBE)
                .highlighted(hi("language"))
                .control(language)
                .build(p),
        );

    let sync_row = SettingsRow::new("sync", "Workspace sync").icon(&icons::CLOUD_UPLOAD).highlighted(hi("sync"));
    let sync_row = if g.sync {
        sync_row.status("Synced 2 minutes ago", Tone::Success)
    } else {
        sync_row.description("Changes stay on this Mac.")
    };
    // The checkmark morph is the confirmation: no toast on top of it.
    let copy_path =
        CopyButton::new("copy-sync-path", "~/Anomaly/Studio", &s.copy_path, |s: &mut Studio| &mut s.copy_path)
            .label("Copy sync folder path")
            .copied_label("Copied path")
            .build(p);
    let change = Button::new("Change…")
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Large)
        .on_press_tx(|s: &mut Studio, tx: &mut Tx| s.toast(Toast::new("Would choose a folder"), tx))
        .build(p.k)
        .key("change");
    let change = tactile_press(change, p);

    let interval = Segmented::new("sync-interval-control", &SYNC_INTERVALS, Some(g.sync_interval))
        .label("Frequency")
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.general.sync_interval = index)
        .build(p);
    let conflict = Segmented::new("conflict-policy-control", &CONFLICT_POLICIES, Some(g.conflict_policy))
        .label("Conflicts")
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.general.conflict_policy = index)
        .build(p);
    // The summary says what's set now, so the fold rarely needs opening.
    let summary = [SYNC_INTERVALS.get(g.sync_interval), CONFLICT_POLICIES.get(g.conflict_policy)]
        .into_iter()
        .flatten()
        .copied()
        .collect::<Vec<_>>()
        .join(" · ");
    let advanced = SettingsDisclosure::new("sync-advanced", "Frequency and conflicts", g.sync_advanced_open)
        .icon(&icons::SLIDERS)
        .summary(summary)
        .on_toggle(|s: &mut Studio| s.general.sync_advanced_open = !s.general.sync_advanced_open)
        .row(SettingsRow::new("sync-interval", "Frequency").icon(&icons::REFRESH).control(interval).build(p))
        .row(
            SettingsRow::new("conflict-policy", "Conflicts")
                .icon(&icons::BRANCH)
                .description("When two Macs edit the same file offline.")
                .control(conflict)
                .build(p),
        )
        .build(p);

    let sync = SettingsSection::new("sync", "Sync")
        .row(sync_row.switch(g.sync, |s: &mut Studio, on| s.general.sync = on).build(p))
        .row(
            SettingsRow::new("folder", "Sync folder")
                .icon(&icons::FOLDER)
                .description("~/Anomaly/Studio")
                .highlighted(hi("folder"))
                .control(copy_path)
                .control(change)
                .build(p),
        )
        .row(
            SettingsRow::new("storage", "Storage")
                .icon(&icons::ARCHIVE)
                .status("1.2 GB of 5 GB used", Tone::Muted)
                .build(p),
        )
        .row(advanced);

    let channels: Vec<&str> = Channel::ALL.iter().map(|c| c.label()).collect();
    let current = Channel::ALL.iter().position(|c| *c == g.channel);
    let channel = Segmented::new("channel-control", &channels, current)
        .label("Update channel")
        .on_pick(|s: &mut Studio, index, _: &mut Tx| {
            if let Some(channel) = Channel::ALL.get(index) {
                s.general.channel = *channel;
            }
        })
        .build(p);
    let updates = SettingsSection::new("updates", "Updates").row(
        SettingsRow::new("channel", "Update channel")
            .icon(&icons::DOWNLOAD)
            .highlighted(hi("channel"))
            .description(match g.channel {
                Channel::Stable => "Tested releases, about once a month.",
                Channel::Beta => "New features a week or two early.",
                Channel::Nightly => "Every merge, rough edges included.",
            })
            .control(channel)
            .build(p),
    );

    let crash =
        SettingsRow::new("crash-reports", "Share crash reports").icon(&icons::SHIELD).highlighted(hi("crash-reports"));
    let crash = if g.crash_reports {
        crash.status("Offline. The last report sends when you reconnect.", Tone::Warning)
    } else {
        crash.description("Reports never include your files or dictation.")
    };
    let privacy = SettingsSection::new("privacy", "Privacy")
        .row(crash.switch(g.crash_reports, |s: &mut Studio, on| s.general.crash_reports = on).build(p))
        .row(
            SettingsRow::new("analytics", "Usage analytics")
                .icon(&icons::WINDOW_ANALYTICS)
                .description("Never collected.")
                .build(p),
        );

    page(p, "general", [app.build(p), sync.build(p), updates.build(p), privacy.build(p)])
}
