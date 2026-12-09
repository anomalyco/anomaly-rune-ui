//! One module per pane. Each renders its page of sections; menus mount on `layer`.

mod about;
mod appearance;
pub mod general;
pub mod modals;
mod permissions;
mod shortcuts;

use anomaly_rune_ui::Paint;
use rune::El;

use crate::state::{Pane, Studio};

pub fn body(s: &Studio, p: Paint, layer: &mut Vec<El>) -> El {
    match s.pane {
        Pane::General => general::render(s, p, layer),
        Pane::Shortcuts => shortcuts::render(s, p),
        Pane::Appearance => appearance::render(s, p),
        Pane::Permissions => permissions::render(s, p),
        Pane::Modals => modals::render(s, p),
        Pane::About => about::render(s, p),
    }
    .key(format!("pane-{}", s.pane.key()))
}
