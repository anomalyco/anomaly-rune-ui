//! About: the app's mark, version and channel, the update check and its links.

use anomaly_rune_ui::{AboutLink, AboutPane, Paint};
use rune::{El, Tx};
use rune_theme_opencode::icons;

use crate::state::Studio;

pub fn render(s: &Studio, p: Paint) -> El {
    AboutPane::new("Anomaly Studio", s.about.version.clone())
        .tagline("A fake Anomaly utility, built from the shared UI kit.")
        .build_id("2026.12.08")
        .channel(s.general.channel)
        .update(s.about.update.clone())
        .link(AboutLink::new("changelog", &icons::OUTLINE_LIST_CHANGELOG, "What's new", "Every change since the last release."))
        .link(AboutLink::new("docs", &icons::FILE_DOCUMENT, "Documentation", "How the shared components fit together."))
        .link(AboutLink::new("source", &icons::GITHUB, "Source", "anomalyco/anomaly-rune-ui on GitHub."))
        .copyright("© 2026 Anomaly. Alpha: this kit breaks freely.")
        .build(p, |s: &mut Studio, tx: &mut Tx| s.update_action(tx), |s: &mut Studio, id: &str, tx: &mut Tx| {
            s.notify(format!("Would open {id}"), tx);
        })
}
