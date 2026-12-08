//! General: startup, sync, updates and privacy, as a real utility's settings would read.

use anomaly_rune_ui::{Channel, Paint, SettingsRow, SettingsSection, Tone, page, select};
use rune::{El, Tx};
use rune_kit::{Badge, BadgeVariant, Button, ButtonVariant, ControlSize, SegmentedControl};
use rune_theme_opencode::icons;

use crate::state::{LANGUAGES, Studio};

pub fn render(s: &Studio, p: Paint, layer: &mut Vec<El>) -> El {
    let g = &s.general;
    let open_at = SegmentedControl::new(&["Last pane", "General", "Quick Jump"], Some(g.open_at))
        .fit()
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.general.open_at = index)
        .build(p.k)
        .key("open-at-control");
    let startup = SettingsSection::new("startup", "Startup")
        .row(
            SettingsRow::new("login", "Launch at login")
                .icon(&icons::OUTLINE_ROTATE_CLOCKWISE)
                .description("Start Anomaly Studio when you log in.")
                .switch(p, g.launch_at_login)
                .build(p)
                .on_press(|s: &mut Studio| s.general.launch_at_login = !s.general.launch_at_login),
        )
        .row(
            SettingsRow::new("menu-bar", "Show in menu bar")
                .icon(&icons::MONITOR)
                .switch(p, g.menu_bar)
                .build(p)
                .on_press(|s: &mut Studio| s.general.menu_bar = !s.general.menu_bar),
        )
        .row(SettingsRow::new("open-at", "Open at launch").icon(&icons::WINDOW_CURSOR).control(open_at).build(p));

    let sync_row = SettingsRow::new("sync", "Workspace sync").icon(&icons::CLOUD_UPLOAD);
    let sync_row = if g.sync {
        sync_row.status("Synced 2 minutes ago", Tone::Success)
    } else {
        sync_row.description("Off. Changes stay on this Mac.")
    };
    let reveal = Button::new("Reveal")
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .on_press_tx(|s: &mut Studio, tx: &mut Tx| s.notify("Would reveal ~/Anomaly/Studio", tx))
        .build(p.k)
        .px(8.0)
        .key("reveal");
    let change = Button::new("Change…")
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Large)
        .on_press_tx(|s: &mut Studio, tx: &mut Tx| s.notify("Would choose a folder", tx))
        .build(p.k)
        .px(12.0)
        .radius(p.m.radii.md)
        .key("change");
    let sync = SettingsSection::new("sync", "Sync")
        .caption(p, if g.sync { "On" } else { "Off" })
        .row(sync_row.switch(p, g.sync).build(p).on_press(|s: &mut Studio| s.general.sync = !s.general.sync))
        .row(
            SettingsRow::new("folder", "Sync folder")
                .icon(&icons::FOLDER)
                .description("~/Anomaly/Studio")
                .control(reveal)
                .control(change)
                .build(p),
        )
        .row(SettingsRow::new("storage", "Storage").icon(&icons::ARCHIVE).status("1.2 GB of 5 GB used", Tone::Muted).build(p));

    let channels: Vec<&str> = Channel::ALL.iter().map(|c| c.label()).collect();
    let current = Channel::ALL.iter().position(|c| *c == g.channel);
    let channel = SegmentedControl::new(&channels, current)
        .fit()
        .on_pick(|s: &mut Studio, index, _: &mut Tx| {
            if let Some(channel) = Channel::ALL.get(index) {
                s.general.channel = *channel;
            }
        })
        .build(p.k)
        .key("channel-control");
    let language = select(
        p,
        "language",
        "Language",
        &LANGUAGES,
        g.language,
        g.language_open,
        |s: &mut Studio, open| s.general.language_open = open,
        |s: &mut Studio, index| s.general.language = index,
        layer,
    );
    let updates = SettingsSection::new("updates", "Updates")
        .row(
            SettingsRow::new("channel", "Update channel")
                .icon(&icons::REFRESH)
                .description(match g.channel {
                    Channel::Stable => "Tested releases, about once a month.",
                    Channel::Beta => "New features a week or two early.",
                    Channel::Nightly => "Every merge. Expect rough edges.",
                })
                .control(channel)
                .build(p),
        )
        .row(SettingsRow::new("language", "Language").icon(&icons::GLOBE).control(language).build(p));

    let crash = SettingsRow::new("crash-reports", "Share crash reports").icon(&icons::SHIELD);
    let crash = if g.crash_reports {
        crash.problem("The last report couldn't upload: you're offline.")
    } else {
        crash.description("Reports never include your files or dictation.")
    };
    let off = Badge::new("Off").variant(BadgeVariant::Subtle).build(p.k).key("analytics-tag");
    let privacy = SettingsSection::new("privacy", "Privacy")
        .row(crash.switch(p, g.crash_reports).build(p).on_press(|s: &mut Studio| s.general.crash_reports = !s.general.crash_reports))
        .row(
            SettingsRow::new("analytics", "Usage analytics")
                .icon(&icons::WINDOW_ANALYTICS)
                .tag(off)
                .description("Anomaly Studio never collects usage analytics.")
                .build(p),
        );

    page(p, "general", [startup.build(p), sync.build(p), updates.build(p), privacy.build(p)])
}
