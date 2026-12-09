use super::*;

#[test]
fn dev_sits_between_beta_and_nightly_and_wears_the_early_ink() {
    assert_eq!(Channel::ALL.map(Channel::label), ["Stable", "Beta", "Dev", "Nightly"]);
    assert_eq!(Channel::Dev.tone(), Channel::Nightly.tone());
    assert_ne!(Channel::Dev.tone(), Channel::Stable.tone());
}

#[test]
fn downloading_and_disabled_say_their_own_words_and_offer_their_own_buttons() {
    let downloading = UpdateStatus::Downloading;
    assert_eq!(downloading.line(), ("Downloading update…".to_owned(), Tone::Muted));
    assert_eq!(downloading.action(), ("Downloading…", false, false));

    // A disabled updater is quiet, not a failure, and its reason is the app's own sentence.
    let disabled = UpdateStatus::Disabled { reason: "Updates run from the dev build only.".to_owned() };
    assert_eq!(disabled.line(), ("Updates run from the dev build only.".to_owned(), Tone::Muted));
    assert_eq!(disabled.action(), ("Disabled", false, false));

    // Every state owns a distinct key, so a status swaps whole instead of dissolving.
    let keys = [
        UpdateStatus::UpToDate.key(),
        UpdateStatus::Checking.key(),
        UpdateStatus::Downloading.key(),
        UpdateStatus::Available { version: "2.5".to_owned() }.key(),
        UpdateStatus::Disabled { reason: "off".to_owned() }.key(),
        UpdateStatus::Failed { reason: "offline".to_owned() }.key(),
    ];
    let mut unique = keys.to_vec();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), keys.len());
}
/// A window showing the links card, and nothing else, for the tree tests below.
struct LinksHost;

fn links_view(_: &LinksHost, _: &mut rune::Cx<LinksHost>) -> El {
    let p = Paint::new(true, crate::theme::DensityProfile::Utility, 2.0);
    AboutPane::new("App", "1.0")
        .link(AboutLink::new("docs", &ANOMALY_MARK, "Documentation", "Components, theming and density."))
        .link(AboutLink::new("source", &ANOMALY_MARK, "Source", "Where the code lives."))
        .on_link(|_: &mut LinksHost, _, _| {})
        .build(p)
}

#[test]
fn each_link_is_one_row_in_the_card_and_reachable_from_the_keyboard() {
    let mut rt = rune::Runtime::new(LinksHost, links_view, (640.0, 480.0), rune::Env::new(true, 2.0));
    rt.frame(0.0);
    let rows: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.key.as_deref().is_some_and(|key| key == "link-docs" || key == "link-source"))
        .collect();
    assert_eq!(rows.len(), 2, "one row per link, built once and mounted once");
    for (row, id) in rows.iter().zip(["link-docs", "link-source"]) {
        assert_eq!(row.key.as_deref(), Some(id));
        assert_eq!(row.role, "link", "{id}");
        assert!(row.focusable, "{id} takes the keyboard");
    }
}