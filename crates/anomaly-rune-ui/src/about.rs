//! An app's About pane: its mark, name, version and channel, the update status with its one
//! action, and a card of links.

use rune::{El, Icon, Tx, col, el, icon, row, text};
use rune_kit::{Badge, BadgeVariant, Button, ButtonVariant, ControlSize};

use crate::settings::{SettingsRow, SettingsSection};
use crate::theme::{Paint, Tone};

/// Which builds an app takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Channel {
    #[default]
    Stable,
    Beta,
    Nightly,
}

impl Channel {
    pub const ALL: [Channel; 3] = [Self::Stable, Self::Beta, Self::Nightly];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stable => "Stable",
            Self::Beta => "Beta",
            Self::Nightly => "Nightly",
        }
    }

    const fn badge(self) -> BadgeVariant {
        match self {
            Self::Stable => BadgeVariant::Neutral,
            Self::Beta => BadgeVariant::Accent,
            Self::Nightly => BadgeVariant::Warning,
        }
    }
}

/// Where the update check stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum UpdateStatus {
    #[default]
    UpToDate,
    Checking,
    Available { version: String },
    Failed { reason: String },
}

impl UpdateStatus {
    fn line(&self, version: &str) -> (String, Tone) {
        match self {
            Self::UpToDate => (format!("You're on the latest version, {version}."), Tone::Success),
            Self::Checking => ("Checking for updates…".to_owned(), Tone::Accent),
            Self::Available { version } => (format!("Version {version} is ready to install."), Tone::Accent),
            Self::Failed { reason } => (reason.clone(), Tone::Danger),
        }
    }

    fn action(&self) -> Option<&'static str> {
        match self {
            Self::UpToDate | Self::Failed { .. } => Some("Check for Updates"),
            Self::Checking => None,
            Self::Available { .. } => Some("Install and Relaunch"),
        }
    }
}

/// One link in the links card.
#[derive(Clone, Debug)]
pub struct AboutLink {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub icon: &'static Icon,
}

impl AboutLink {
    pub fn new(id: impl Into<String>, icon: &'static Icon, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { id: id.into(), title: title.into(), detail: detail.into(), icon }
    }
}

/// Anomaly's mark: a triangle with a point off its centre.
pub static ANOMALY_MARK: Icon = Icon {
    name: "anomaly-mark",
    view: 24.0,
    body: r#"<path d="M12 3.5 21 19.5H3Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><circle cx="14.2" cy="14.6" r="2.1" fill="currentColor"/>"#,
};

/// The app's emblem at `size`: the mark in white on a rounded square of the brand's ember.
pub fn app_mark(p: Paint, size: f32) -> El {
    let dark = p.dark();
    let top = rune_theme_opencode::ember(dark, 8);
    let bottom = rune_theme_opencode::ember(dark, 10);
    el().key("app-mark")
        .size(size, size)
        .radius(size * 0.225)
        .continuous_corners()
        .fill(bottom)
        .gradient(top, bottom)
        .shadow(1.0, 3.0, p.k.dark_a(0.18))
        .center()
        .child(icon(&ANOMALY_MARK, size * 0.56).key("glyph").color(rune::Color::WHITE))
        .a11y_hidden()
}

/// The About pane.
pub struct AboutPane {
    name: String,
    tagline: String,
    version: String,
    build: String,
    channel: Channel,
    update: UpdateStatus,
    links: Vec<AboutLink>,
    copyright: Option<String>,
}

impl AboutPane {
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            tagline: String::new(),
            version: version.into(),
            build: String::new(),
            channel: Channel::Stable,
            update: UpdateStatus::UpToDate,
            links: Vec::new(),
            copyright: None,
        }
    }

    pub fn tagline(mut self, tagline: impl Into<String>) -> Self {
        self.tagline = tagline.into();
        self
    }

    pub fn build_id(mut self, build: impl Into<String>) -> Self {
        self.build = build.into();
        self
    }

    pub fn channel(mut self, channel: Channel) -> Self {
        self.channel = channel;
        self
    }

    pub fn update(mut self, update: UpdateStatus) -> Self {
        self.update = update;
        self
    }

    pub fn link(mut self, link: AboutLink) -> Self {
        self.links.push(link);
        self
    }

    pub fn copyright(mut self, copyright: impl Into<String>) -> Self {
        self.copyright = Some(copyright.into());
        self
    }

    /// The pane: `check` runs the update row's action, `open` a link by its id.
    pub fn build<S: 'static>(
        self,
        p: Paint,
        check: impl Fn(&mut S, &mut Tx) + 'static,
        open: impl Fn(&mut S, &str, &mut Tx) + Clone + 'static,
    ) -> El {
        let version_line = if self.build.is_empty() {
            format!("Version {}", self.version)
        } else {
            format!("Version {} ({})", self.version, self.build)
        };
        let identity = row()
            .key("identity")
            .mx(p.m.row_px)
            .gap(16.0)
            .center_y()
            .child(app_mark(p, 64.0))
            .child(
                col()
                    .key("names")
                    .gap(4.0)
                    .grow(1.0)
                    .shrink()
                    .child(
                        row()
                            .key("name-line")
                            .gap(8.0)
                            .center_y()
                            .child(text(self.name.clone()).key("name").role("heading").level(2).font(p.display()).color(p.text()))
                            .child(Badge::new(self.channel.label()).variant(self.channel.badge()).build(p.k).key("channel")),
                    )
                    .children((!self.tagline.is_empty()).then(|| {
                        text(self.tagline.clone()).key("tagline").font(p.description()).color(p.muted())
                    }))
                    .child(text(version_line).key("version").font(p.tabular(p.meta())).color(p.faint())),
            );

        let (line, tone) = self.update.line(&self.version);
        let control = match self.update.action() {
            Some(label) => {
                let variant = if matches!(self.update, UpdateStatus::Available { .. }) {
                    ButtonVariant::Contrast
                } else {
                    ButtonVariant::Neutral
                };
                Button::new(label)
                    .variant(variant)
                    .control_size(ControlSize::Large)
                    .on_press_tx(check)
                    .build(p.k)
                    .px(12.0)
                    .radius(p.m.radii.md)
                    .key("update-action")
            }
            None => row()
                .key("checking")
                .gap(8.0)
                .pr(4.0)
                .center_y()
                .child(p.pulsing_dot(Tone::Accent))
                .child(text("Checking").font(p.strong()).color(p.accent())),
        };
        let updates = SettingsSection::new("updates", "Updates")
            .row(SettingsRow::new("update-status", "Software update").icon(&ANOMALY_MARK).status(line, tone).control(control).build(p));

        let mut links = SettingsSection::new("links", "Links");
        for link in self.links {
            let open = open.clone();
            let id = link.id.clone();
            let chevron = icon(p.k.glyph.caret_right, 16.0).key("chevron").color(p.k.c.icon_faint).a11y_hidden();
            links = links.row(
                p.k.interactive(
                    SettingsRow::new(format!("link-{}", link.id), link.title).icon(link.icon).description(link.detail).control(chevron).build(p),
                )
                .role("link")
                .focusable(true)
                .on_press_tx(move |s: &mut S, tx: &mut Tx| open(s, &id, tx)),
            );
        }

        col()
            .key("about")
            .gap(p.m.section_gap)
            .child(identity)
            .child(updates.build(p))
            .child(links.build(p))
            .children(self.copyright.map(|c| text(c).key("copyright").mx(p.m.row_px).font(p.meta()).color(p.faint())))
    }
}
