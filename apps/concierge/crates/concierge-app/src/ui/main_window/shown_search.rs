//! The sidebar's search as the snapshots show it, which have no daemon to
//! search.

use concierge_client::SearchHit;
use gpui::{Context, Window};

use super::{MainWindow, Search};

impl MainWindow {
    /// Shows `query` in the search box with `hits` under it. `window` sets the
    /// box's text and `cx` redraws.
    pub(crate) fn show_search(
        &mut self,
        query: &str,
        hits: Vec<SearchHit>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let query = query.to_owned();
        self.search
            .update(cx, |search, cx| search.set_value(query, window, cx));
        self.results = Search::Found(hits);
        self.searching = None;
        cx.notify();
    }
}
