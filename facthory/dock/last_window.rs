//! What happens when the last window closes: part of the Facthory patch set (`facthory/dock/`),
//! not of upstream.
//!
//! On macOS upstream keeps the app running without a window, its root hidden, but nothing brings
//! a window back when the Dock icon is clicked. [`DocWindows::show_a_window`] does, with what the
//! app starts with: a blank workbook. So does a question or an error that no window is there to
//! show, such as the password of a workbook opened from the Finder. Windows and Linux quit with
//! the last window.

use egui::{Context, ViewportCommand, ViewportId};
use serde_json::json;

use super::DocWindows;
use crate::SheetApp;

/// How long a hidden window waits for the end of full screen, in seconds: longer than macOS takes.
const LEAVES_FULL_SCREEN: f64 = 3.0;

/// The root window in full screen.
#[derive(Default)]
pub(super) struct FullScreen {
    /// A window is in full screen, or on its way out of it.
    on: bool,
    /// The root left full screen to be hidden, then.
    leaving_since: Option<f64>,
}

impl DocWindows {
    /// Whether the app runs with no window open, and so with no workbook; not while a workbook
    /// is still being printed, which its quit waits for, nor while a question or an error waits
    /// for a window.
    pub fn without_window(&self, app: &SheetApp) -> bool {
        self.root_hidden && nothing_open(app) && !app.printing.busy() && !asks(app)
    }

    /// Opens a window on a blank workbook when none is open. Does nothing while one is.
    pub fn show_a_window(&mut self, app: &mut SheetApp) {
        if self.root_hidden && nothing_open(app) {
            // The new window has a state of its own: what waited for a window moves into it.
            let (dialog, message) = (app.dialog.take(), app.message.take());
            app.run_or_alert("file.new", json!({}));
            app.follow_active_window();
            if dialog.is_some() {
                app.dialog = dialog;
            }
            if message.is_some() {
                app.message = message;
            }
        }
    }

    /// Each frame: a question or an error that came up while no window is open gets one.
    pub(super) fn show_what_waits(&mut self, app: &mut SheetApp) {
        if asks(app) {
            self.show_a_window(app);
        }
    }

    /// Tells whether a window of the app is in full screen or still leaving it, each frame.
    pub fn fills_screen(&mut self, on: bool) {
        self.full_screen.on = on;
    }

    /// The last window closed: whether the root can be hidden now. One in full screen leaves it
    /// first, or its black space stays behind on macOS.
    pub(super) fn may_hide(&mut self, ctx: &Context) -> bool {
        if !self.full_screen.on {
            self.full_screen.leaving_since = None;
            return true;
        }
        let now = ctx.input(|i| i.time);
        let since = *self.full_screen.leaving_since.get_or_insert_with(|| {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Fullscreen(false));
            now
        });
        let left = since + LEAVES_FULL_SCREEN - now;
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        left <= 0.0
    }
}

fn nothing_open(app: &SheetApp) -> bool {
    app.session.documents().is_empty()
}

fn asks(app: &SheetApp) -> bool {
    app.dialog.is_some() || app.message.is_some()
}
