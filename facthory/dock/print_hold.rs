//! A quit while a print job is still being sent: part of the Facthory patch set (`facthory/dock/`),
//! not of upstream, which holds the quit until the job ends, however long that takes. Here Quit says
//! so, and Quit again goes on without the job. The words are here, in English and German: the
//! interface catalogs are upstream's.

use super::{SheetApp, now_ms};

/// How long the close waits for the job once no workbook is open, and so nobody is left to choose.
const ALONE_MS: f64 = 15_000.0;

/// What a quit knows of the running print job.
#[derive(Default)]
pub(crate) struct PrintHold {
    /// Quit was chosen while the job ran, and the person was told.
    told: bool,
    /// Since when the job has held the close.
    since: Option<f64>,
}

impl SheetApp {
    /// Quit was chosen: whether the print job holds it. The second time it does not.
    pub(crate) fn print_holds_quit(&mut self, ctx: &egui::Context) -> bool {
        if !self.printing.busy() {
            return false;
        }
        if self.print_hold.told {
            // Nothing more is heard of the job; what already reached the printer still prints.
            let old = std::mem::take(&mut self.printing);
            self.printing.settings = old.settings;
            self.printing.printers = old.printers;
            self.print_hold = PrintHold::default();
            self.message = None;
            return false;
        }
        self.print_hold.told = true;
        let text = if crate::i18n::current(ctx) == crate::i18n::Language::De {
            "Ein Druckauftrag wird noch gesendet. Warten Sie, bis er fertig ist, oder wählen Sie noch einmal „Beenden“, um ohne ihn zu beenden."
        } else {
            "A print job is still being sent. Wait for it to finish, or choose Quit again to quit without it."
        };
        self.message = Some(("Facthory Grid".into(), text.into()));
        true
    }

    /// The root was asked to close: whether the print job holds it. The close is off then, so that
    /// the next one, a window's own, does not end the app.
    pub(crate) fn print_holds_close(&mut self) -> bool {
        if !self.printing.busy() {
            return false;
        }
        let since = *self.print_hold.since.get_or_insert_with(now_ms);
        if self.session.documents().is_empty() && now_ms() - since > ALONE_MS {
            return false;
        }
        self.allow_close = false;
        true
    }

    /// Each frame: forgets the job once it has ended.
    pub(crate) fn watch_print_hold(&mut self) {
        if !self.printing.busy() {
            self.print_hold = PrintHold::default();
        }
    }
}
