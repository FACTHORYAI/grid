//! What happens when the last window closes: part of the Facthory patch set (`facthory/dock/`),
//! not of upstream.
//!
//! On macOS upstream keeps the app running without a window, its root hidden, but nothing brings
//! a window back when the Dock icon is clicked. [`DocWindows::show_a_window`] does, with what the
//! app starts with: a blank workbook. Windows and Linux quit with the last window.

use serde_json::json;

use super::DocWindows;
use crate::SheetApp;

impl DocWindows {
    /// Whether the app runs with no window open, and so with no workbook; not while a workbook
    /// is still being printed, which its quit waits for.
    pub fn without_window(&self, app: &SheetApp) -> bool {
        self.root_hidden && app.session.documents().is_empty() && !app.printing.busy()
    }

    /// Opens a window on a blank workbook when none is open. Does nothing while one is.
    pub fn show_a_window(&mut self, app: &mut SheetApp) {
        if self.root_hidden && app.session.documents().is_empty() {
            app.run_or_alert("file.new", json!({}));
        }
    }
}
