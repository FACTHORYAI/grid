//! Updates in Facthory Grid: part of the Facthory patch set (`facthory/update/`), copied over
//! upstream's `updates_ui.rs` when the brand is applied. Upstream's update flow (craft-update)
//! checks and installs the upstream apps' releases, so it is not built in. The app updates itself
//! through `facthory_update` instead, which reads our releases' feed at start and once a day and
//! installs a new version as the app quits. It lives in the app (`main.rs`), which hands it over
//! as an [`Updater`]: Help ▸ Check for Updates… asks it, and the window in use shows its notice.

use crate::{SheetApp, i18n};

const RELEASES: &str = "https://github.com/FACTHORYAI/grid/releases/latest";

/// The app's updater, as the interface uses it.
#[derive(Clone, Copy)]
pub struct Updater {
    /// Checks for an update now, and shows how it goes.
    pub check: fn(),
    /// Draws the notice of an update in the window being drawn, in German or in English. The last
    /// argument says that the app is quitting or asks about unsaved workbooks. True when the app is
    /// to quit, to install the update and start again.
    pub notice: fn(&egui::Context, bool, bool) -> bool,
}

#[derive(Default)]
pub(crate) struct Runtime {
    /// None in a build without the updater: Check for Updates… opens the releases page.
    updater: Option<Updater>,
}

impl SheetApp {
    /// Hands over the app's updater.
    pub fn set_updater(&mut self, updater: Updater) {
        self.updates_rt.updater = Some(updater);
    }
}

/// Upstream's check at start (`manual` false) does nothing: `facthory_update` decides when to check.
pub(crate) fn start(app: &mut SheetApp, manual: bool) {
    if !manual {
        return;
    }
    if let Some(updater) = app.updates_rt.updater {
        (updater.check)();
    } else if let Some(open) = &app.services.open_url {
        // The native app opens pages through its services: its egui has no browser integration.
        open(RELEASES);
    }
}

pub(crate) fn tick(_app: &mut SheetApp, _ctx: &egui::Context) {}

/// Upstream starts the helper of a ready update here; `facthory_update::on_exit` installs ours.
pub(crate) fn start_pending_update(_app: &mut SheetApp) {}

/// Once per frame and window: the update's notice in the window in use. "Restart to update" quits
/// as Quit does, asking about each unsaved workbook.
pub(crate) fn show(app: &mut SheetApp, ctx: &egui::Context) {
    let Some(updater) = app.updates_rt.updater else { return };
    if app.native_windows && app.ui_window() != app.session.active_window() {
        return;
    }
    let german = i18n::current(ctx) == i18n::Language::De;
    let asking = app.dialog.as_ref().is_some_and(|d| matches!(d.name(), "saveChanges" | "macroEditor"));
    if (updater.notice)(ctx, german, app.allow_close || asking) {
        app.request_quit(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::Updater;
    use crate::{SheetApp, i18n};

    /// Check for Updates… asks the updater, and "Restart to update" in its notice quits the app.
    #[test]
    fn check_for_updates_asks_the_updater_and_its_notice_quits_the_app() {
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
        static CHECKS: AtomicUsize = AtomicUsize::new(0);

        let mut session = facthorygrid_engine::Session::new();
        session.new_workbook();
        let mut app = SheetApp::new(session, crate::Services::default());
        app.set_updater(Updater {
            check: || {
                CHECKS.fetch_add(1, SeqCst);
            },
            notice: |_, german, _| german,
        });
        app.check_for_updates();
        assert_eq!(CHECKS.load(SeqCst), 1);

        let ctx = egui::Context::default();
        for (language, quits) in [(i18n::Language::En, false), (i18n::Language::De, true)] {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                i18n::set_current(ui.ctx(), language);
                super::show(&mut app, ui.ctx());
            });
            out.textures_delta.clear(); // not painted
            assert_eq!(app.allow_close, quits, "the notice speaks the interface's language");
        }
    }
}
