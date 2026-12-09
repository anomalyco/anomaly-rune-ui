//! Modals: the three widths over either scrim. The content-inset scrim scopes the modal to the
//! panel, so the sidebar beside it stays live.

use anomaly_rune_ui::{
    Button, ButtonTone, KeySize, ModalPanel, ModalSheet, ModalWidth, Paint, Picker, PickerOption, PickerStyle,
    ScrimBounds, Segmented, SettingsRow, SettingsSection, Toast, Tone, field_error, keycaps, page, surface,
};
use rune::{Color, El, Shadow, TextEdit, TextStyle, Tx, col, el, row, text};
use rune_kit::TextInput;
use rune_theme_opencode::icons;

use crate::state::{ModalKind, PRIMARY, Studio};

pub fn render(s: &Studio, p: Paint) -> El {
    let open = |kind: ModalKind| {
        Button::new("Open")
            .key(kind.trigger_key())
            .on_press(move |s: &mut Studio| s.open_modal(kind))
            .build(p)
    };
    let presentations = SettingsSection::new("presentations", "Presentations")
        .row(
            SettingsRow::new("confirm", "Confirmation")
                .icon(&icons::CIRCLE_EXCLAMATION)
                .description("Narrow. Asks before signing out; a press outside won't close it.")
                .control(open(ModalKind::Confirm))
                .build(p),
        )
        .row(
            SettingsRow::new("form", "Form")
                .icon(&icons::EDIT)
                .description("Medium. Renames a workspace.")
                .control(open(ModalKind::Form))
                .build(p),
        )
        .row(
            SettingsRow::new("reference", "Reference")
                .icon(&rune_kit::glyphs::KEYBOARD)
                .description("Wide. Two columns of shortcuts.")
                .control(open(ModalKind::Reference))
                .build(p),
        );
    let covers = Some(usize::from(s.scrim == ScrimBounds::Window));
    let scrim = Segmented::new("scrim-control", &["Content inset", "Full window"], covers)
        .label("Covers")
        .on_pick(|s: &mut Studio, index, _: &mut Tx| {
            s.scrim = if index == 1 { ScrimBounds::Window } else { ScrimBounds::ContentInset };
        })
        .build(p);
    let scrims = SettingsSection::new("scrim", "Scrim").row(
        SettingsRow::new("scrim-row", "Covers")
            .icon(&icons::LAYOUT_LEFT_PARTIAL)
            .description(match s.scrim {
                ScrimBounds::ContentInset => "The pane only. The sidebar stays usable.",
                ScrimBounds::Window => "The whole window, sidebar included.",
            })
            .control(scrim)
            .build(p),
    );
    page(p, "modals", [presentations.build(p), scrims.build(p)])
}

/// What the form modal says when Save finds no name.
pub const NAME_REQUIRED: &str = "Workspace name can't be empty.";

impl Studio {
    /// The form modal's Save: a workspace needs a name, so an empty one stays open and says so
    /// under the field; otherwise it closes and confirms the rename.
    pub fn save_form(&mut self, tx: &mut Tx) {
        let name = self.form.name.text.trim().to_owned();
        if name.is_empty() {
            self.form.name_error = Some(NAME_REQUIRED);
            return;
        }
        close(self);
        self.toast(Toast::success(format!("Renamed to “{name}”")), tx);
    }

    /// The name field changed: its error goes as soon as it has a name again.
    pub fn form_name_edited(&mut self) {
        if !self.form.name.text.trim().is_empty() {
            self.form.name_error = None;
        }
    }
}

fn close(s: &mut Studio) {
    s.modal = None;
    s.form.visibility_picker.close();
    s.form.name_error = None;
}

/// Who sees a renamed workspace: the form modal's field picker.
pub fn visibility_options() -> Vec<PickerOption> {
    vec![
        PickerOption::new("private", "Private").detail("Only you"),
        PickerOption::new("team", "Team").detail("Everyone at Anomaly"),
        PickerOption::new("link", "Anyone with the link"),
        PickerOption::new("public", "Public").detail("Coming soon").disabled(true),
    ]
}

/// Mounts the open modal, if any.
pub fn mount(s: &Studio, p: Paint, layer: &mut Vec<El>) {
    let Some(kind) = s.modal else { return };
    // A picker's listbox opens over the modal that holds it, so it mounts after it.
    let mut popups = Vec::new();
    let panel = match kind {
        ModalKind::Confirm => confirm(p),
        ModalKind::Form => form(s, p, &mut popups),
        ModalKind::Reference => reference(p),
    };
    ModalSheet::new("modal", panel)
        .bounds(s.scrim)
        .sidebar(&s.sidebar)
        .click_outside(kind != ModalKind::Confirm)
        .focus_return(kind.trigger_key())
        .on_close(close)
        .mount(p, layer);
    layer.extend(popups);
}

/// A translucent neutral: white at `dark` in dark mode, black at `light` in light mode.
fn tint(p: Paint, dark: f32, light: f32) -> Color {
    if p.dark() { p.k.light(dark) } else { p.k.dark_a(light) }
}

/// A recessed well for content inside a modal: a step into the panel rather than a card raised
/// off it, under the same overhead light as every surface: its top lip falls into shadow and
/// its bottom lip catches the light, as a keycap tray's do.
fn well(p: Paint, key: &str, radius: f32) -> El {
    let (lip_top, lip_bottom) =
        if p.dark() { (Color::BLACK.alpha(0.32), p.k.light(0.07)) } else { (p.k.dark_a(0.09), p.k.dark_a(0.04)) };
    col()
        .key(key.to_owned())
        .w_full()
        .radius(radius)
        .continuous_corners()
        .fill(tint(p, 0.035, 0.025))
        .border_gradient(surface::RIM, lip_top, lip_bottom)
        .box_shadow(Shadow {
            y: 0.5,
            blur: 1.5,
            color: Color::BLACK.alpha(if p.dark() { 0.22 } else { 0.04 }),
            inset: true,
            ..Shadow::default()
        })
}

/// A text field's inner padding: a row inside the form's well starts its words where the
/// fields above start theirs.
const FIELD_INSET: f32 = 8.0;

fn separator(p: Paint, key: String) -> El {
    el().key(key).h(p.hair.max(0.5)).mx(p.m.row_px).fill(tint(p, 0.06, 0.06)).a11y_hidden()
}

/// An initials avatar: a quiet translucent disc with a half-point inner rim, the initials
/// centred on its line box.
fn avatar(p: Paint, initials: &str) -> El {
    const SIZE: f32 = 32.0;
    let font = TextStyle { line_height: SIZE, ..p.tag() };
    row()
        .key("avatar")
        .size(SIZE, SIZE)
        .radius(SIZE / 2.0)
        .center()
        .fill(tint(p, 0.08, 0.05))
        .box_shadow(Shadow { spread: 0.5, color: tint(p, 0.08, 0.07), inset: true, ..Shadow::default() })
        .child(text(initials.to_owned()).key("initials").font(p.tabular(font)).color(p.muted()))
        .a11y_hidden()
}

fn confirm(p: Paint) -> El {
    let account = row()
        .key("account")
        .w_full()
        .px(p.m.row_px)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .child(avatar(p, "ML"))
        .child(
            col()
                .key("who")
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(2.0)
                .child(text("Morgan Lee").font(p.strong()).color(p.text()).truncate())
                .child(text("morgan@example.com").font(p.description()).color(p.muted()).truncate()),
        )
        .child(text("3 drafts kept").key("drafts").font(p.tabular(p.description())).color(p.faint()));
    ModalPanel::alert("confirm-modal", "Sign out of Anomaly?", ModalWidth::Narrow)
        .icon(&icons::CIRCLE_EXCLAMATION, Tone::Danger)
        .description("Your other devices stay signed in.")
        .body(well(p, "account-well", p.m.radii.lg).child(account))
        .button(Button::new("Cancel").key("cancel").on_press(close).build(p))
        .button(
            Button::new("Sign Out")
                .tone(ButtonTone::Danger)
                .key("sign-out")
                .on_press_tx(|s: &mut Studio, tx: &mut Tx| {
                    s.modal = None;
                    s.toast(Toast::warning("Signed out").description("Drafts on this Mac are kept."), tx);
                })
                .build(p),
        )
        .build(p)
}

fn form(s: &Studio, p: Paint, popups: &mut Vec<El>) -> El {
    let f = &s.form;
    let visibility = visibility_options();
    let picker = Picker::new(
        "visibility",
        &visibility,
        Some(&f.visibility),
        &f.visibility_picker,
        |s: &mut Studio| &mut s.form.visibility_picker,
    )
    .style(PickerStyle::Field)
    .label("Visibility")
    .on_choose(|s: &mut Studio, id, _| s.form.visibility = id.to_owned())
    .build(p, popups);
    let input = |label: &str, edit: &TextEdit, placeholder: &str, access: fn(&mut Studio) -> &mut TextEdit| {
        TextInput::new(edit).large().placeholder(placeholder.to_owned()).label(label.to_owned()).width(None).on_edit(access)
    };
    let field = |key: &str, label: &str, input: El| {
        col()
            .key(key.to_owned())
            .w_full()
            .gap(6.0)
            .child(text(label.to_owned()).key("label").font(p.label()).color(p.muted()).a11y_hidden())
            .child(input)
    };
    let name = input("Name", &f.name, "Workspace name", |s| &mut s.form.name)
        .on_change(|s: &mut Studio, _: &mut Tx| s.form_name_edited())
        .on_submit(|s: &mut Studio, tx: &mut Tx| s.save_form(tx))
        .build(p.k)
        .key("name-field");
    // No gap: the error carries its own room above it, so a valid field takes none.
    let name = col().key("name-input").w_full().child(name).child(field_error(p, "name-error", f.name_error));
    let note = input("Description", &f.note, "Optional", |s| &mut s.form.note).build(p.k).key("note-field");
    let fields = col()
        .key("form-fields")
        .w_full()
        .px(p.m.row_px)
        .gap(14.0)
        .child(field("name", "Name", name))
        .child(field("note", "Description", note))
        .child(
            col()
                .key("visibility-group")
                .w_full()
                .gap(6.0)
                .child(text("Visibility").key("label").font(p.label()).color(p.muted()).a11y_hidden())
                .child(picker),
        );
    // On the fields' spine, as round as they are, its words where theirs start.
    let radius = p.m.radii.md;
    let notify = col().key("notify").w_full().px(p.m.row_px).child(
        well(p, "notify-well", radius).child(
            SettingsRow::new("notify-row", "Tell collaborators")
                .description("They see the new name the next time they open it.")
                .switch(f.notify, |s: &mut Studio, on| s.form.notify = on)
                .build(p)
                .px(FIELD_INSET)
                .radius(radius)
                .continuous_corners(),
        ),
    );
    ModalPanel::new("form-modal", "Rename workspace", ModalWidth::Medium)
        .body(fields)
        .body(notify)
        .button(Button::new("Cancel").key("cancel").on_press(close).build(p))
        .button(
            Button::new("Save")
                .tone(ButtonTone::Primary)
                .key("save")
                .on_press_tx(|s: &mut Studio, tx: &mut Tx| s.save_form(tx))
                .build(p),
        )
        .build(p)
}

fn reference(p: Paint) -> El {
    let column = |key: &str, title: &str, entries: &[(&str, &[&str])]| {
        let mut list = well(p, "list", p.m.radii.lg);
        for (index, (label, keys)) in entries.iter().enumerate() {
            if index > 0 {
                list = list.child(separator(p, format!("sep{index}")));
            }
            let legends: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
            list = list.child(
                row()
                    .key(format!("{key}-{index}"))
                    .role("group")
                    .label(format!("{label}: {}", keys.join(" ")))
                    .h(KeySize::Small.tray_h() + 12.0)
                    // Keys end on the control rail, where the footer's Done ends.
                    .px(p.m.row_px)
                    .gap(16.0)
                    .center_y()
                    .justify_between()
                    .child(
                        text((*label).to_owned())
                            .font(p.row_title())
                            .color(p.text())
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .truncate()
                            .a11y_hidden(),
                    )
                    .child(keycaps(p, "keys", KeySize::Small, &legends).a11y_hidden()),
            );
        }
        col()
            .key(key.to_owned())
            .grow(1.0)
            .w(0.0)
            .gap(p.m.label_gap)
            .child(p.section_label(title).mx(p.m.row_px))
            .child(list)
    };
    let body = row()
        .key("reference-columns")
        .gap(12.0)
        .items_start()
        .child(column(
            "reference-app",
            "App",
            &[
                ("Quick Jump", &[PRIMARY, "K"]),
                ("Settings", &[PRIMARY, ","]),
                ("Close window", &[PRIMARY, "W"]),
                ("Quit", &[PRIMARY, "Q"]),
            ],
        ))
        .child(column(
            "reference-panes",
            "Panes",
            &[
                ("General", &[PRIMARY, "1"]),
                ("Shortcuts", &[PRIMARY, "2"]),
                ("Appearance", &[PRIMARY, "3"]),
                ("Permissions", &[PRIMARY, "4"]),
            ],
        ));
    let hint = row()
        .key("reference-hint")
        .gap(6.0)
        .center_y()
        .child(surface::mini_caps(p, "hint-keys", &[PRIMARY, "K"], 18.0))
        .child(text("for all commands").font(p.meta()).color(p.faint()));
    ModalPanel::new("reference-modal", "Keyboard shortcuts", ModalWidth::Wide)
        .close_button(close)
        .body(body)
        .footer_lead(hint)
        .button(Button::new("Done").tone(ButtonTone::Primary).key("done").on_press(close).build(p))
        .build(p)
}

