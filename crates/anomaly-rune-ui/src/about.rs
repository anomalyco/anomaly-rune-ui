//! An app's About pane: custom or default Anomaly mark, name, copyable version and channel,
//! optional software update card, optional links card, and optional extra sections (such as a
//! feathered release-notes disclosure).

use std::rc::Rc;

use rune::{El, Icon, StateAccess, Tx, TxHandler, col, el, icon, row, text};
use rune_kit::{Badge, BadgeVariant, Button, ButtonVariant, ControlSize};

use crate::copy::{CopyButton, CopyButtonState};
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

/// The default Anomaly emblem at `size`: the mark in white on a rounded square of the brand's ember.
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

type LinkHandler = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;

/// The About pane. Apps can supply their own [`Self::mark`], optional updater callback
/// ([`Self::on_update`]), optional copyable version control ([`Self::copy_version`]), links
/// ([`Self::on_link`]), and extra sections ([`Self::extra`]).
pub struct AboutPane {
    name: String,
    tagline: String,
    version: String,
    build: String,
    channel: Channel,
    mark: Option<El>,
    update_icon: Option<&'static Icon>,
    update: Option<UpdateStatus>,
    on_update: Option<TxHandler>,
    version_copy: Option<El>,
    links: Vec<AboutLink>,
    on_link: Option<LinkHandler>,
    extras: Vec<El>,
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
            mark: None,
            update_icon: None,
            update: None,
            on_update: None,
            version_copy: None,
            links: Vec::new(),
            on_link: None,
            extras: Vec::new(),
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

    /// Replaces the default [`app_mark`] emblem with an app-specific 64×64 mark.
    pub fn mark(mut self, mark: El) -> Self {
        self.mark = Some(mark);
        self
    }

    /// Overrides the leading icon on the Software update row.
    pub fn update_icon(mut self, glyph: &'static Icon) -> Self {
        self.update_icon = Some(glyph);
        self
    }

    pub fn update(mut self, update: UpdateStatus) -> Self {
        self.update = Some(update);
        self
    }

    pub fn on_update<S: 'static>(mut self, check: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_update = Some(TxHandler::new(check));
        self
    }

    /// Attaches a copy-version micro-interaction button beside the version stamp.
    pub fn copy_version<S: 'static>(
        mut self,
        p: Paint,
        state: &CopyButtonState,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut CopyButtonState + 'static,
        on_copy: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        let payload = if self.build.is_empty() {
            format!("{} {}", self.name, self.version)
        } else {
            format!("{} {} ({})", self.name, self.version, self.build)
        };
        self.version_copy = Some(
            CopyButton::new("copy-version", payload, state, access)
                .label("Copy version")
                .copied_label("Copied version")
                .on_copy(on_copy)
                .build(p),
        );
        self
    }

    pub fn link(mut self, link: AboutLink) -> Self {
        self.links.push(link);
        self
    }

    pub fn on_link<S: 'static>(mut self, open: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_link = Some(Rc::new(move |s: StateAccess<'_>, id: &str, tx: &mut Tx| {
            if let Some(state) = s.cast::<S>() {
                open(state, id, tx);
            }
        }));
        self
    }

    /// Appends an extra section between Updates/Links and copyright (for example release notes).
    pub fn extra(mut self, section: El) -> Self {
        self.extras.push(section);
        self
    }

    pub fn copyright(mut self, copyright: impl Into<String>) -> Self {
        self.copyright = Some(copyright.into());
        self
    }

    pub fn build(self, p: Paint) -> El {
        let version_line = if self.build.is_empty() {
            format!("Version {}", self.version)
        } else {
            format!("Version {} ({})", self.version, self.build)
        };
        let version_row = row()
            .key("version-line")
            .gap(4.0)
            .center_y()
            .child(text(version_line).key("version").font(p.tabular(p.meta())).color(p.faint()))
            .children(self.version_copy);
        let identity = row()
            .key("identity")
            .mx(p.m.row_px)
            .gap(16.0)
            .center_y()
            .child(self.mark.unwrap_or_else(|| app_mark(p, 64.0)))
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
                            .child(
                                text(self.name.clone())
                                    .key("name")
                                    .role("heading")
                                    .level(2)
                                    .font(p.display())
                                    .color(p.text()),
                            )
                            .child(
                                Badge::new(self.channel.label())
                                    .variant(self.channel.badge())
                                    .build(p.k)
                                    .key("channel"),
                            ),
                    )
                    .children((!self.tagline.is_empty()).then(|| {
                        text(self.tagline.clone()).key("tagline").font(p.description()).color(p.muted()).wrap()
                    }))
                    .child(version_row),
            );

        let updates = self.update.map(|update| {
            let (line, tone) = update.line(&self.version);
            let control = match update.action() {
                Some(label) => {
                    let variant = if matches!(update, UpdateStatus::Available { .. }) {
                        ButtonVariant::Contrast
                    } else {
                        ButtonVariant::Neutral
                    };
                    let mut built = Button::new(label)
                        .variant(variant)
                        .control_size(ControlSize::Large)
                        .build(p.k)
                        .key("update-action");
                    if let Some(check) = self.on_update {
                        built = built.on_press_handler(check);
                    }
                    built
                }
                None => row()
                    .key("checking")
                    .gap(8.0)
                    .pr(4.0)
                    .center_y()
                    .child(p.pulsing_dot(Tone::Accent))
                    .child(text("Checking").font(p.strong()).color(p.accent())),
            };
            let glyph = self.update_icon.unwrap_or(&ANOMALY_MARK);
            SettingsSection::new("updates", "Updates")
                .row(
                    SettingsRow::new("update-status", "Software update")
                        .icon(glyph)
                        .status(line, tone)
                        .control(control)
                        .build(p),
                )
                .build(p)
        });

        let links = (!self.links.is_empty()).then(|| {
            let mut section = SettingsSection::new("links", "Links");
            let on_link = self.on_link;
            for link in self.links {
                let id = link.id.clone();
                let mut row_builder = SettingsRow::new(format!("link-{}", link.id), link.title)
                    .icon(link.icon)
                    .description(link.detail);
                if let Some(ref open) = on_link {
                    let open = Rc::clone(open);
                    row_builder = row_builder.link_handler(TxHandler::from_erased(move |s, tx| open(s, &id, tx)));
                }
                section = section.row(row_builder.build(p));
            }
            section.build(p)
        });

        col()
            .key("about")
            .gap(p.m.section_gap)
            .child(identity)
            .children(updates)
            .children(self.extras)
            .children(links)
            .children(
                self.copyright
                    .map(|c| text(c).key("copyright").mx(p.m.row_px).font(p.meta()).color(p.faint())),
            )
    }
}
