//! An app's About pane: custom or default Anomaly mark, name, channel pill, copyable version,
//! optional software update card (with rows such as a release-notes disclosure folded into the
//! same card), optional links card, and optional extra sections. The update status dissolves in
//! place as a check runs ("Up to date" → "Checking for updates…" → "Version 2.5 is ready to
//! install"), one whole sentence into the next inside a slot of fixed height, so the row never
//! jumps.

use std::rc::Rc;

use rune::{
    Anim, Color, El, Icon, LiveRegion, Shadow, Spring, SpringPair, StateAccess, TextStyle, Transition, Tx, TxHandler, Vec2,
    col, el, icon, row, text,
};
use crate::button::{Button, ButtonTone};
use crate::copy::{CopyButton, CopyButtonState};
use crate::settings::{SettingsRow, SettingsSection};
use crate::status_pill::StatusPill;
use crate::theme::{Paint, Tone};

/// Which builds an app takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Channel {
    #[default]
    Stable,
    Beta,
    Dev,
    Nightly,
}

impl Channel {
    pub const ALL: [Channel; 4] = [Self::Stable, Self::Beta, Self::Dev, Self::Nightly];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stable => "Stable",
            Self::Beta => "Beta",
            Self::Dev => "Dev",
            Self::Nightly => "Nightly",
        }
    }

    /// The ink the channel pill takes: quiet for Stable, a tint for the early channels.
    const fn tone(self) -> Tone {
        match self {
            Self::Stable => Tone::Muted,
            Self::Beta => Tone::Accent,
            Self::Dev | Self::Nightly => Tone::Warning,
        }
    }
}

/// Where the update check stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum UpdateStatus {
    #[default]
    UpToDate,
    Checking,
    Downloading,
    Available {
        version: String,
    },
    /// The updater is off in this build (a dev run, or updates not configured yet), with the
    /// words the app wants to say about it.
    Disabled {
        reason: String,
    },
    Failed {
        reason: String,
    },
}

impl UpdateStatus {
    /// The key of the status line's sentence: the same while the state holds, so only a new
    /// state dissolves into place.
    fn key(&self) -> &'static str {
        match self {
            Self::UpToDate => "status-up-to-date",
            Self::Checking => "status-checking",
            Self::Downloading => "status-downloading",
            Self::Available { .. } => "status-ready",
            Self::Disabled { .. } => "status-disabled",
            Self::Failed { .. } => "status-failed",
        }
    }

    /// The status line under "Software update": the state first, in its tone.
    fn line(&self) -> (String, Tone) {
        match self {
            Self::UpToDate => ("Up to date".to_owned(), Tone::Success),
            Self::Checking => ("Checking for updates…".to_owned(), Tone::Muted),
            Self::Downloading => ("Downloading update…".to_owned(), Tone::Muted),
            Self::Available { version } => (format!("Version {version} is ready to install"), Tone::Accent),
            // A disabled updater is quiet, never a failure: it says why in the app's own words.
            Self::Disabled { reason } => (reason.clone(), Tone::Muted),
            Self::Failed { reason } => (reason.clone(), Tone::Danger),
        }
    }

    /// The row's one button: its label, whether it leads, and whether it can be pressed now.
    /// The button stays mounted while checking so the right rail never shifts.
    fn action(&self) -> (&'static str, bool, bool) {
        match self {
            Self::UpToDate | Self::Failed { .. } => ("Check for Updates", false, true),
            Self::Checking => ("Check for Updates", false, false),
            Self::Downloading => ("Downloading…", false, false),
            Self::Available { .. } => ("Install and Relaunch", true, true),
            Self::Disabled { .. } => ("Disabled", false, false),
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
    pub fn new(
        id: impl Into<String>,
        icon: &'static Icon,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self { id: id.into(), title: title.into(), detail: detail.into(), icon }
    }
}

/// Anomaly's mark: a triangle with a point off its centre.
pub static ANOMALY_MARK: Icon = Icon {
    name: "anomaly-mark",
    view: 24.0,
    body: r#"<path d="M12 3.5 21 19.5H3Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/><circle cx="14.2" cy="14.6" r="2.1" fill="currentColor"/>"#,
};

/// The mark's glyph as a share of the emblem.
const MARK_GLYPH: f32 = 0.56;
/// A triangle's mass sits low in its box: lift the glyph by this share of the emblem so it
/// reads centred rather than measures centred.
const MARK_LIFT: f32 = 0.025;
/// The narrowest a row's copy gets before its control wraps under it, as on every settings row.
const COPY_MIN_WIDTH: f32 = 120.0;
/// One status sentence dissolving into the next: in over `0.26s`, out over `0.20s`, both
/// critically damped, so the outgoing line is gone just before the incoming one settles.
const STATUS_SWAP: SpringPair = SpringPair::new(Spring::new(0.26, 0.0), Spring::new(0.20, 0.0));

/// The default Anomaly emblem at `size`: the mark in white on a top-lit ember squircle with a
/// specular sheen, a lit inner rim and a two-layer drop shadow, like a macOS app icon. The
/// emblem is the same in both appearances, as an app icon is; only its shadow adapts.
///
/// The sheen is an inner glow cast down from the top edge, so it follows the squircle's
/// continuous corners exactly and never shows past them.
pub fn app_mark(p: Paint, size: f32) -> El {
    let top = rune_theme_opencode::ember(false, 9).mix(Color::WHITE, 0.16);
    let bottom = rune_theme_opencode::ember(false, 11);
    let (contact, ambient) = if p.dark() { (0.50, 0.42) } else { (0.16, 0.14) };
    el().key("app-mark")
        .size(size, size)
        .radius(size * 0.225)
        .continuous_corners()
        .fill(bottom)
        .gradient(top, bottom)
        // A soft specular sheen falling from the top edge, gone before the middle.
        .box_shadow(Shadow {
            y: size * 0.09,
            blur: size * 0.22,
            color: Color::WHITE.alpha(0.20),
            inset: true,
            ..Shadow::default()
        })
        // Lit along the top edge, shaded along the bottom: a crisp inner rim.
        .border_gradient(p.hair.max(0.5), Color::WHITE.alpha(0.42), Color::BLACK.alpha(0.16))
        .box_shadow(Shadow { y: size / 64.0, blur: size / 32.0, color: p.k.dark_a(contact), ..Shadow::default() })
        .box_shadow(Shadow { y: size / 16.0, blur: size / 5.0, color: p.k.dark_a(ambient), ..Shadow::default() })
        .center()
        .child(icon(&ANOMALY_MARK, size * MARK_GLYPH).key("glyph").color(Color::WHITE).mb(size * MARK_LIFT * 2.0))
        .a11y_hidden()
}

/// The Software update row, on the same rails as a [`SettingsRow`] with a status line. The line
/// sits in a slot one description line tall, and each state's sentence has its own key, so a
/// check in progress dissolves one whole sentence into the next in place (a soft blur-replace,
/// a plain fade under Reduce Motion) without moving the title, the row or anything below it.
/// The slot is a polite live region, so the outcome is heard too.
fn update_row(p: Paint, glyph: &'static Icon, update: &UpdateStatus, detail: Option<String>, control: El) -> El {
    let m = p.m;
    let (default_line, tone) = update.line();
    let line = detail.unwrap_or(default_line);
    let title_key = "update-status-title";
    let title = text("Software update").key(title_key).font(p.row_title()).color(p.text());
    let swap = if p.reduced_motion { Transition::opacity() } else { blur_replace_from_start() };
    let sentence = text(line.clone())
        .key(update.key())
        .font(p.description())
        .color(p.tone(tone))
        .frame_motion(Anim::INSTANT)
        .transition(swap.springs(STATUS_SWAP));
    let status = col()
        .key("about-update-status-slot")
        .w_full()
        .min_h(p.description().line_px())
        .frame_motion(Anim::INSTANT)
        .child(sentence)
        .live_region(LiveRegion::Polite);
    let copy = col().key("copy").gap(2.0).child(title).child(status);
    // Level with the title's words, never between title and status.
    let glyph = icon(glyph, m.icon).key("icon").color(p.k.c.icon_base).mt(2.0).a11y_hidden();
    let lead = row().key("lead").gap(m.icon_lead - m.icon).items_start().child(glyph);
    let built = if p.layout.stacked_rows {
        col()
            .key("update-status")
            .w_full()
            .min_h(m.row_h_described)
            .px(m.row_px)
            .py(m.row_py + 2.0)
            .gap(8.0)
            .child(lead.w_full().child(copy.w_full()))
            .child(row().key("stacked-controls").pl(m.icon_lead).w_full().child(control))
    } else {
        let lead_w = COPY_MIN_WIDTH + m.icon_lead;
        row()
            .key("update-status")
            .w_full()
            .min_h(m.row_h_described)
            .px(m.row_px)
            .py(m.row_py)
            .gaps(8.0, m.row_gap)
            .center_y()
            .justify_between()
            .flex_wrap()
            .child(lead.w(lead_w).min_w(lead_w).grow(1.0).child(copy.w(COPY_MIN_WIDTH).min_w(COPY_MIN_WIDTH).grow(1.0)))
            .child(control)
    };
    built.role("group").labelled_by(title_key).description(line)
}

/// A whole-sentence blur-replace that breathes about the line's leading edge rather than its
/// middle, so the words never drift sideways while they swap.
fn blur_replace_from_start() -> Transition {
    let mut swap = Transition::blur_replace();
    swap.insertion.anchor = Vec2::new(0.0, 0.5);
    swap.removal.anchor = Vec2::new(0.0, 0.5);
    swap
}

/// The channel as a [`StatusPill`]: quiet for Stable, a tint for the early channels.
fn channel_pill(p: Paint, channel: Channel) -> El {
    StatusPill::new(channel.label())
        .key("channel")
        .tone(channel.tone())
        .build(p)
        .role("status")
        .label(format!("{} channel", channel.label()))
}

type LinkHandler = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;

/// The About pane. Apps can supply their own [`Self::mark`], optional updater callback
/// ([`Self::on_update`]), optional copyable version control ([`Self::copy_version`]), rows under
/// the update status ([`Self::update_row`]), links ([`Self::on_link`]), and extra sections
/// ([`Self::extra`]).
pub struct AboutPane {
    name: String,
    tagline: String,
    version: String,
    build: String,
    channel: Channel,
    mark: Option<El>,
    update_icon: Option<&'static Icon>,
    update: Option<UpdateStatus>,
    update_detail: Option<String>,
    update_action_label: Option<String>,
    on_update: Option<TxHandler>,
    update_rows: Vec<El>,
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
            update_detail: None,
            update_action_label: None,
            on_update: None,
            update_rows: Vec::new(),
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

    /// Overrides the status line under "Software update" (e.g. "Up to date · Checked 3m ago"),
    /// for an app whose updater knows more than the status enum does.
    pub fn update_detail(mut self, detail: impl Into<String>) -> Self {
        self.update_detail = Some(detail.into());
        self
    }

    /// Overrides the update button's label (e.g. "Download", "Switch to dev", "Copy brew
    /// Command") for an updater whose one action isn't install-and-relaunch.
    pub fn update_action_label(mut self, label: impl Into<String>) -> Self {
        self.update_action_label = Some(label.into());
        self
    }

    pub fn on_update<S: 'static>(mut self, check: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_update = Some(TxHandler::new(check));
        self
    }

    /// Appends a row under the Software update row, in the same card (for example a
    /// "What's new" [`crate::SettingsDisclosure`]), so the notes sit with the version they
    /// describe.
    pub fn update_row(mut self, row: El) -> Self {
        self.update_rows.push(row);
        self
    }

    /// Attaches an icon-only copy button beside the version that copies the name, version and
    /// build, and turns into a checkmark for a moment.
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
                .compact()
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

    /// Appends an extra section between Updates and Links.
    pub fn extra(mut self, section: El) -> Self {
        self.extras.push(section);
        self
    }

    pub fn copyright(mut self, copyright: impl Into<String>) -> Self {
        self.copyright = Some(copyright.into());
        self
    }

    fn identity(&mut self, p: Paint) -> El {
        let version_line = if self.build.is_empty() {
            format!("Version {}", self.version)
        } else {
            format!("Version {} ({})", self.version, self.build)
        };
        // Light type on a dark ground reads heavier: drop the display weight a notch there.
        let name_font = if p.dark() { TextStyle { weight: 560.0, ..p.headline() } } else { p.headline() };
        let name_line = row()
            .key("name-line")
            .gap(8.0)
            .center_y()
            .child(text(self.name.clone()).key("name").role("heading").level(2).font(name_font).color(p.text()))
            .child(channel_pill(p, self.channel));
        let tagline = (!self.tagline.is_empty())
            .then(|| text(self.tagline.clone()).key("tagline").font(p.description()).color(p.muted()));
        let version_row = row()
            .key("version-line")
            .mt(6.0)
            .gap(2.0)
            .center_y()
            .child(text(version_line).key("version").font(p.tabular(p.meta())).color(p.muted()))
            .children(self.version_copy.take());
        let mark = self.mark.take().unwrap_or_else(|| app_mark(p, 64.0));
        row()
            .key("identity")
            .mx(p.m.row_px)
            .gap(16.0)
            .center_y()
            .child(mark)
            .child(col().key("names").gap(2.0).grow(1.0).shrink().child(name_line).children(tagline).child(version_row))
    }

    fn updates(&mut self, p: Paint) -> Option<El> {
        let update = self.update.take();
        if update.is_none() && self.update_rows.is_empty() {
            return None;
        }
        let mut section = SettingsSection::new("updates", "Updates");
        if let Some(update) = update {
            let (default_label, primary, enabled) = update.action();
            let label = self.update_action_label.take().unwrap_or_else(|| default_label.to_owned());
            let tone = if primary { ButtonTone::Primary } else { ButtonTone::Neutral };
            let mut button = Button::new(label).tone(tone).key("update-action").disabled(!enabled);
            if enabled && let Some(check) = self.on_update.take() {
                button = button.on_press_handler(check);
            }
            let button = button.build(p);
            let glyph = self.update_icon.unwrap_or(&ANOMALY_MARK);
            let detail = self.update_detail.take();
            section = section.row(update_row(p, glyph, &update, detail, button));
        }
        Some(section.rows(std::mem::take(&mut self.update_rows)).build(p))
    }

    fn links(&mut self, p: Paint) -> Option<El> {
        if self.links.is_empty() {
            return None;
        }
        let mut section = SettingsSection::new("links", "Links");
        let on_link = self.on_link.take();
        for link in std::mem::take(&mut self.links) {
            let id = link.id.clone();
            let mut row_builder =
                SettingsRow::new(format!("link-{}", link.id), link.title).icon(link.icon).description(link.detail);
            if let Some(ref open) = on_link {
                let open = Rc::clone(open);
                row_builder = row_builder.link_handler(TxHandler::from_erased(move |s, tx| open(s, &id, tx)));
            }
            // One row, built once for the frame, then focus-gated: a link's ring is for the
            // keyboard only.
            let built = row_builder.build(p);
            section = section.row(built.keyboard_focus_only());
        }
        Some(section.build(p))
    }

    pub fn build(mut self, p: Paint) -> El {
        let identity = self.identity(p);
        let updates = self.updates(p);
        let links = self.links(p);
        let copyright =
            self.copyright.take().map(|c| text(c).key("copyright").mx(p.m.row_px).font(p.meta()).color(p.faint()));
        col()
            .key("about")
            .gap(p.m.section_gap)
            .child(identity)
            .children(updates)
            .children(std::mem::take(&mut self.extras))
            .children(links)
            .children(copyright)
    }
}

#[cfg(test)]
#[path = "about_tests.rs"]
mod tests;
