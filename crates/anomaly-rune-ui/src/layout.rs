//! Responsive breakpoints the shell and rows read from Rune's layout tree.

/// Responsive breakpoints measured from Rune's layout tree without rebuilding on every resize
/// pixel: zero-capturing [`rune::Cx::layout_with`] closures only re-run the view on crossings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ShellLayout {
    /// Window width `< 800` pt: the sidebar collapses into a compact horizontal top bar.
    pub compact_nav: bool,
    /// Pane body width `< 520` pt: settings rows stack controls neatly beneath copy.
    pub stacked_rows: bool,
}

impl ShellLayout {
    pub const COMPACT_NAV_WIDTH: f32 = 800.0;
    pub const STACKED_ROW_WIDTH: f32 = 520.0;

    /// Measures breakpoints from `cx` using zero-capturing `layout_with` reads so normal resizing
    /// within a bucket causes zero view rebuilds.
    pub fn measure<S>(cx: &rune::Cx<S>) -> Self {
        let compact_nav = cx.layout_with("window", |r| r[2] < Self::COMPACT_NAV_WIDTH).unwrap_or(false);
        let stacked_rows = cx.layout_with("body", |r| r[2] < Self::STACKED_ROW_WIDTH).unwrap_or(false);
        Self { compact_nav, stacked_rows }
    }
}
