//! A quit while a print job is still being sent: part of the Facthory patch set (`facthory/dock/`),
//! not of upstream, which holds the quit until the job ends, however long that takes. Here Quit says
//! so, and Quit again goes on without the job. Where the app quits with its last window, the empty
//! window that waits for the job says so, and closing it goes on without a job that takes too long.
//! The words are here, in English and German: the interface catalogs are upstream's.

use super::SheetApp;

/// How long the job runs, in seconds, before closing the empty window ends the app without it.
const TOO_LONG: f64 = 15.0;

/// What a quit knows of the running print job.
#[derive(Default)]
pub(crate) struct PrintHold {
    /// Quit was chosen while the job ran, and the person was told.
    told: bool,
    /// Since when the job has been running.
    since: Option<f64>,
}

impl SheetApp {
    /// Quit was chosen: whether the print job holds it. The second time it does not.
    pub(crate) fn print_holds_quit(&mut self, ctx: &egui::Context) -> bool {
        if !self.printing.busy() {
            return false;
        }
        if self.print_hold.told {
            self.leave_the_print_job();
            self.message = None;
            return false;
        }
        self.print_hold.told = true;
        let text = if german(ctx) {
            "Ein Druckauftrag wird noch gesendet. Warten Sie, bis er fertig ist, oder wählen Sie noch einmal „Beenden“, um ohne ihn zu beenden."
        } else {
            "A print job is still being sent. Wait for it to finish, or choose Quit again to quit without it."
        };
        self.message = Some(("Facthory Grid".into(), text.into()));
        true
    }

    /// Nothing more is heard of the job; what already reached the printer still prints.
    fn leave_the_print_job(&mut self) {
        let old = std::mem::take(&mut self.printing);
        self.printing.settings = old.settings;
        self.printing.printers = old.printers;
        self.print_hold = PrintHold::default();
    }

    /// The root was asked to close: whether the print job holds it. The close is off then, so that
    /// the next one, a window's own, does not end the app; where the app quits with its last
    /// window, it comes again once the job has ended. A press of the close button on the empty
    /// window that waits for the job ends the app without a job that takes too long.
    pub(crate) fn print_holds_close(&mut self, ctx: &egui::Context) -> bool {
        if !self.printing.busy() {
            return false;
        }
        if self.session.documents().is_empty() && self.the_print_job_takes_too_long(ctx) {
            self.leave_the_print_job();
            self.allow_close = true;
            return false;
        }
        self.allow_close = false;
        true
    }

    fn the_print_job_takes_too_long(&self, ctx: &egui::Context) -> bool {
        self.print_hold.since.is_some_and(|since| ctx.input(|i| i.time) - since >= TOO_LONG)
    }

    /// Each frame: when the job began, and forgets it once it has ended.
    pub(crate) fn watch_print_hold(&mut self, ctx: &egui::Context) {
        if !self.printing.busy() {
            self.print_hold = PrintHold::default();
        } else if self.print_hold.since.is_none() {
            self.print_hold.since = Some(ctx.input(|i| i.time));
        }
    }

    /// The empty window that waits for the print job, where the app quits with its last window.
    pub(crate) fn show_print_hold(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let late = self.the_print_job_takes_too_long(&ctx);
        if !late && let Some(since) = self.print_hold.since {
            let left = since + TOO_LONG - ctx.input(|i| i.time);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.max(0.0)));
        }
        let [title, waits, close] = if german(&ctx) {
            [
                "Ein Druckauftrag wird noch gesendet",
                "Facthory Grid wird beendet, sobald er fertig ist.",
                "Der Drucker antwortet nicht. Schließen Sie dieses Fenster noch einmal, um ohne den Druckauftrag zu beenden.",
            ]
        } else {
            [
                "A print job is still being sent",
                "Facthory Grid quits as soon as it has finished.",
                "The printer does not answer. Close this window again to quit without the print job.",
            ]
        };
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.4);
                ui.label(egui::RichText::new(title).strong().size(18.0));
                ui.add_space(8.0);
                ui.label(if late { close } else { waits });
            });
        });
    }
}

fn german(ctx: &egui::Context) -> bool {
    crate::i18n::current(ctx) == crate::i18n::Language::De
}

#[cfg(test)]
mod tests {
    use super::{PrintHold, SheetApp};
    use crate::i18n::{self, Language};

    fn words(shape: &egui::Shape, out: &mut String) {
        match shape {
            egui::Shape::Text(t) => out.push_str(t.galley.text()),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| words(s, out)),
            _ => {}
        }
    }

    #[test]
    fn the_empty_window_says_what_it_waits_for_in_english_and_german() {
        for (language, title, waits, close) in [
            (Language::En, "A print job is still being sent", "as soon as it has finished", "Close this window again to quit without"),
            (Language::De, "Ein Druckauftrag wird noch gesendet", "sobald er fertig ist", "Schließen Sie dieses Fenster noch einmal"),
        ] {
            for late in [false, true] {
                let ctx = egui::Context::default();
                crate::framework::install_headless(&ctx);
                i18n::set_current(&ctx, language);
                let mut app = SheetApp::new(facthorygrid_engine::Session::new(), crate::Services::default());
                app.print_hold = PrintHold { told: false, since: Some(if late { -20.0 } else { 0.0 }) };
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.show_print_hold(ui));
                out.textures_delta.clear(); // not painted
                let mut text = String::new();
                out.shapes.iter().for_each(|s| words(&s.shape, &mut text));
                assert!(text.contains(title), "{text}");
                assert_eq!((text.contains(waits), text.contains(close)), (!late, late), "{text}");
            }
        }
    }
}
