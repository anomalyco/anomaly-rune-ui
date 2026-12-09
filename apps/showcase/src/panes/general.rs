//! General: startup, sync (with feathered advanced disclosure and copy-path tick button),
//! updates (with SettingsSelect), and privacy, demonstrating zero-boilerplate call sites.

use anomaly_rune_ui::{
    Channel, CopyButton, Paint, SettingsDisclosure, SettingsRow, SettingsSection, SettingsSelect,
    Toast, Tone, page,
};
use rune::{El, Tx};
use rune_kit::{Badge, BadgeVariant, Button, ButtonVariant, ControlSize, SegmentedControl};
use rune_theme_opencode::icons;

use crate::state::{CONFLICT_POLICIES, LANGUAGES, SYNC_INTERVALS, Studio};

pub fn render(s: &Studio, p: Paint, layer: &mut Vec<El>) -> El {
    let g = &s.general;
    let hi = |key: &str| s.search.is_highlighted(key);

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
        );

    let sync_row = SettingsRow::new("sync", "Workspace sync")
        .icon(&icons::CLOUD_UPLOAD)
        .highlighted(hi("sync"));
    let sync_row = if g.sync {
        sync_row.status("Synced 2 minutes ago", Tone::Success)
    } else {
        sync_row.description("Off. Changes stay on this Mac.")
    };
    let copy_path = CopyButton::new(
        "copy-sync-path",
        "~/Anomaly/Studio",
        &s.copy_path,
        |s: &mut Studio| &mut s.copy_path,
    )
    .label("Copy sync folder path")
    .copied_label("Copied path")
    .on_copy(|s: &mut Studio, tx: &mut Tx| {
        s.toast(Toast::success("Copied sync path").key("copy-path").description("~/Anomaly/Studio"), tx);
    })
    .build(p);
    let change = Button::new("Change…")
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Large)
        .on_press_tx(|s: &mut Studio, tx: &mut Tx| s.toast(Toast::new("Would choose a folder"), tx))
        .build(p.k)
        .key("change");

    let interval = SegmentedControl::new(&SYNC_INTERVALS, Some(g.sync_interval))
        .fit()
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.general.sync_interval = index)
        .build(p.k)
        .key("sync-interval-control");
    let conflict = SegmentedControl::new(&CONFLICT_POLICIES, Some(g.conflict_policy))
        .fit()
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.general.conflict_policy = index)
        .build(p.k)
        .key("conflict-policy-control");
    let advanced = SettingsDisclosure::new("sync-advanced", "Advanced sync options", g.sync_advanced_open)
        .icon(&icons::SLIDERS)
        .summary("2 settings")
        .on_toggle(|s: &mut Studio| s.general.sync_advanced_open = !s.general.sync_advanced_open)
        .row(
            SettingsRow::new("sync-interval", "Sync cadence")
                .icon(&icons::REFRESH)
                .description("How often local edits push to the workspace.")
                .control(interval)
                .build(p),
        )
        .row(
            SettingsRow::new("conflict-policy", "Conflict resolution")
                .icon(&icons::SHIELD)
                .description("What happens when two Macs edit the same file offline.")
                .control(conflict)
                .build(p),
        )
        .build(p);

    let sync = SettingsSection::new("sync", "Sync")
        .caption(if g.sync { "On" } else { "Off" })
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
    let channel = SegmentedControl::new(&channels, current)
        .fit()
        .on_pick(|s: &mut Studio, index, _: &mut Tx| {
            if let Some(channel) = Channel::ALL.get(index) {
                s.general.channel = *channel;
            }
        })
        .build(p.k)
        .key("channel-control");
    let language = SettingsSelect::new("language", "Language", &LANGUAGES, g.language)
        .open(g.language_open, |s: &mut Studio, open| s.general.language_open = open)
        .on_select(|s: &mut Studio, index| s.general.language = index)
        .build(p, layer);
    let updates = SettingsSection::new("updates", "Updates")
        .row(
            SettingsRow::new("channel", "Update channel")
                .icon(&icons::REFRESH)
                .highlighted(hi("channel"))
                .description(match g.channel {
                    Channel::Stable => "Tested releases, about once a month.",
                    Channel::Beta => "New features a week or two early.",
                    Channel::Nightly => "Every merge. Expect rough edges.",
                })
                .control(channel)
                .build(p),
        )
        .row(
            SettingsRow::new("language", "Language")
                .icon(&icons::GLOBE)
                .highlighted(hi("language"))
                .control(language)
                .build(p),
        );

    let crash = SettingsRow::new("crash-reports", "Share crash reports")
        .icon(&icons::SHIELD)
        .highlighted(hi("crash-reports"));
    let crash = if g.crash_reports {
        crash.problem("The last report couldn't upload: you're offline.")
    } else {
        crash.description("Reports never include your files or dictation.")
    };
    let off = Badge::new("Off").variant(BadgeVariant::Subtle).build(p.k).key("analytics-tag");
    let privacy = SettingsSection::new("privacy", "Privacy")
        .row(crash.switch(g.crash_reports, |s: &mut Studio, on| s.general.crash_reports = on).build(p))
        .row(
            SettingsRow::new("analytics", "Usage analytics")
                .icon(&icons::WINDOW_ANALYTICS)
                .tag(off)
                .description("Anomaly Studio never collects usage analytics.")
                .build(p),
        );

    page(p, "general", [startup.build(p), sync.build(p), updates.build(p), privacy.build(p)])
}
