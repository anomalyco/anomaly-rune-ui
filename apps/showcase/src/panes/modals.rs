//! Modals: launch the three widths over either scrim, and the modals themselves.

use anomaly_rune_ui::{ModalPanel, ModalWidth, Paint, ScrimBounds, SettingsCard, SettingsRow, SettingsSection, modal_sheet, page};
use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Keybind, SegmentedControl, TextInput};
use rune_theme_opencode::icons;

use crate::state::{ModalKind, PRIMARY, Studio};

fn button(label: &str, variant: ButtonVariant) -> Button {
    Button::new(label).variant(variant).control_size(ControlSize::Large)
}

fn push(p: Paint, b: Button, key: &str) -> El {
    b.build(p.k).px(12.0).radius(p.m.radii.md).key(key.to_owned())
}

pub fn render(s: &Studio, p: Paint) -> El {
    let open = |kind: ModalKind, key: &str| {
        push(p, button("Open", ButtonVariant::Neutral).on_press(move |s: &mut Studio| s.open_modal(kind)), key)
    };
    let presentations = SettingsSection::new("presentations", "Presentations")
        .row(
            SettingsRow::new("confirm", "Confirmation")
                .icon(&icons::CIRCLE_EXCLAMATION)
                .description("Narrow · 460. A question with one way out.")
                .control(open(ModalKind::Confirm, "open-confirm"))
                .build(p),
        )
        .row(
            SettingsRow::new("form", "Form")
                .icon(&icons::EDIT)
                .description("Medium · 560. A card of fields on the page's rails.")
                .control(open(ModalKind::Form, "open-form"))
                .build(p),
        )
        .row(
            SettingsRow::new("reference", "Reference")
                .icon(&rune_kit::glyphs::KEYBOARD)
                .description("Wide · 640. Two columns of shortcuts.")
                .control(open(ModalKind::Reference, "open-reference"))
                .build(p),
        );
    let scrim = SegmentedControl::new(&["Content inset", "Full window"], Some(usize::from(s.scrim == ScrimBounds::Window)))
        .fit()
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.scrim = if index == 1 { ScrimBounds::Window } else { ScrimBounds::ContentInset })
        .build(p.k)
        .key("scrim-control");
    let scrims = SettingsSection::new("scrim", "Scrim").row(
        SettingsRow::new("scrim-row", "Covers")
            .icon(&icons::LAYOUT_LEFT_PARTIAL)
            .description(match s.scrim {
                ScrimBounds::ContentInset => "The pane only: the sidebar stays in view.",
                ScrimBounds::Window => "The whole window, sidebar included.",
            })
            .control(scrim)
            .build(p),
    );
    page(p, "modals", [presentations.build(p), scrims.build(p)])
}

fn close(s: &mut Studio) {
    s.modal = None;
}

/// Mounts the open modal, if any.
pub fn mount(s: &Studio, p: Paint, layer: &mut Vec<El>) {
    let Some(kind) = s.modal else { return };
    let panel = match kind {
        ModalKind::Confirm => confirm(p),
        ModalKind::Form => form(s, p),
        ModalKind::Reference => reference(p),
    };
    modal_sheet(p, "modal", panel, s.scrim, close, layer);
}

fn confirm(p: Paint) -> El {
    ModalPanel::new("confirm-modal", "Sign out of Anomaly?", ModalWidth::Narrow)
        .description("You'll stay signed in on your other devices. Drafts on this Mac are kept.")
        .button(push(p, button("Cancel", ButtonVariant::Neutral).on_press(close), "cancel"))
        .button(push(
            p,
            button("Sign Out", ButtonVariant::Danger).on_press_tx(|s: &mut Studio, tx: &mut Tx| {
                s.modal = None;
                s.notify("Signed out (not really)", tx);
            }),
            "sign-out",
        ))
        .build(p)
}

fn form(s: &Studio, p: Paint) -> El {
    let f = &s.form;
    let field = |key: &str, edit: &rune::TextEdit, placeholder: &str, access: fn(&mut Studio) -> &mut rune::TextEdit| {
        TextInput::new(edit).placeholder(placeholder.to_owned()).width(Some(260.0)).on_edit(access).build(p.k).key(key.to_owned())
    };
    let card = SettingsCard::new("form-card")
        .row(SettingsRow::new("name-row", "Name").control(field("name-field", &f.name, "Workspace name", |s| &mut s.form.name)).build(p))
        .row(SettingsRow::new("note-row", "Description").control(field("note-field", &f.note, "Optional", |s| &mut s.form.note)).build(p))
        .row(
            SettingsRow::new("notify-row", "Tell collaborators")
                .description("They'll see the new name next time they open it.")
                .switch(p, f.notify)
                .build(p)
                .on_press(|s: &mut Studio| s.form.notify = !s.form.notify),
        );
    let empty = f.name.text.trim().is_empty();
    ModalPanel::new("form-modal", "Rename workspace", ModalWidth::Medium)
        .body(card.build(p))
        .footer_lead(text("Names are visible to everyone in the workspace.").font(p.description()).color(p.faint()).wrap())
        .button(push(p, button("Cancel", ButtonVariant::Neutral).on_press(close), "cancel"))
        .button(push(
            p,
            button("Save", ButtonVariant::Contrast).disabled(empty).on_press_tx(|s: &mut Studio, tx: &mut Tx| {
                s.modal = None;
                let name = s.form.name.text.trim().to_owned();
                s.notify(format!("Renamed to “{name}”"), tx);
            }),
            "save",
        ))
        .build(p)
}

fn reference(p: Paint) -> El {
    let column = |key: &str, title: &str, entries: &[(&str, &[&str])]| {
        let rows = entries.iter().enumerate().map(|(index, (label, keys))| {
            row()
                .key(format!("{key}-{index}"))
                .h(p.m.row_h_compact + 8.0)
                .px(p.m.row_px)
                .gap(12.0)
                .center_y()
                .justify_between()
                .child(text((*label).to_owned()).font(p.row_title()).color(p.text()))
                .child(Keybind::new(keys).build(p.k))
        });
        col()
            .key(key.to_owned())
            .grow(1.0)
            .w(0.0)
            .gap(p.m.label_gap)
            .child(p.section_label(title).mx(p.m.row_px))
            .child(SettingsCard::new("card").rows(rows).build(p))
    };
    let body = row()
        .key("reference-columns")
        .gap(12.0)
        .items_start()
        .child(column("reference-app", "App", &[("Quick Jump", &[PRIMARY, "K"]), ("Settings", &[PRIMARY, ","]), ("Close window", &[PRIMARY, "W"]), ("Quit", &[PRIMARY, "Q"])]))
        .child(column(
            "reference-panes",
            "Panes",
            &[("General", &[PRIMARY, "1"]), ("Shortcuts", &[PRIMARY, "2"]), ("Appearance", &[PRIMARY, "3"]), ("Permissions", &[PRIMARY, "4"])],
        ));
    ModalPanel::new("reference-modal", "Keyboard shortcuts", ModalWidth::Wide)
        .body(body)
        .footer_lead(text("Press Esc to close.").font(p.description()).color(p.faint()))
        .button(push(p, button("Done", ButtonVariant::Contrast).on_press(close), "done"))
        .build(p)
}
