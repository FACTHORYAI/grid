//! Text still being typed as a window closes or the app quits: part of the Facthory patch set
//! (`facthory/dock/`), not of upstream. The cell and text-box drafts are entered by the close
//! itself (`settle_drafts`); the other fields (a sheet's name, the workbook's properties, a pane's)
//! write their text as they lose the focus, which neither a close button nor Quit takes from them.
//! So the close waits a frame, in which they do.

use egui::{Context, ViewportCommand, ViewportId};

use super::SheetApp;

/// The windows' focused text fields, and what waits for them.
#[derive(Default)]
pub(crate) struct Fields {
    /// Windows where a text field has the focus.
    typing: Vec<u64>,
    /// Windows that take the focus from their field the next time they are drawn.
    writing: Vec<u64>,
    /// Windows whose close waits for that.
    closes: Vec<u64>,
    /// Windows whose close has waited: it goes on, whatever has the focus now. Some dialogs (Go To)
    /// take the focus back in every frame.
    waited: Vec<u64>,
    /// The quit waits for it.
    quits: bool,
    /// The quit has waited.
    written: bool,
    /// ... and asks something.
    asks: bool,
}

/// What goes on now that every field has written its text.
#[derive(Default)]
pub(crate) struct GoesOn {
    pub closes: Vec<u64>,
    pub quits: bool,
}

impl SheetApp {
    /// Before window `window` is drawn: takes the focus from its field, if a close waits for it.
    pub(crate) fn write_the_field(&mut self, ctx: &Context, window: u64) {
        if self.fields.writing.contains(&window) {
            self.fields.writing.retain(|w| *w != window);
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }

    /// After it: notes whether a field has the focus now.
    pub(crate) fn note_the_field(&mut self, ctx: &Context, window: u64) {
        self.fields.typing.retain(|w| *w != window);
        let field = ctx.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
        if field && self.editor.is_none() && self.text_box_editor.is_none() {
            self.fields.typing.push(window);
        }
    }

    /// The close button of `window` was pressed: whether the close waits for a field.
    pub(crate) fn a_field_holds_the_close(&mut self, window: u64) -> bool {
        if self.fields.waited.contains(&window) {
            self.fields.waited.retain(|w| *w != window);
            return false;
        }
        if !self.fields.typing.contains(&window) {
            return false;
        }
        if !self.fields.closes.contains(&window) {
            self.fields.writing.push(window);
            self.fields.closes.push(window);
        }
        self.bring_forward = true;
        true
    }

    /// Quit was chosen: whether it waits for a field.
    pub(crate) fn a_field_holds_the_quit(&mut self, ctx: &Context) -> bool {
        let session = &self.session;
        self.fields.typing.retain(|w| session.window(*w).is_some());
        if std::mem::take(&mut self.fields.written) || self.fields.typing.is_empty() {
            return false;
        }
        self.fields.writing = self.fields.typing.clone();
        self.fields.quits = true;
        // A minimized root draws no window at all, nor does one of a hidden app.
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint_of(ViewportId::ROOT);
        true
    }

    /// After the windows are drawn: the closes and the quit that waited.
    pub(crate) fn fields_are_written(&mut self) -> GoesOn {
        if !self.fields.writing.is_empty() {
            let session = &self.session;
            self.fields.writing.retain(|w| session.window(*w).is_some());
        }
        if !self.fields.writing.is_empty() {
            return GoesOn::default();
        }
        let quits = std::mem::take(&mut self.fields.quits);
        self.fields.written = quits;
        let closes = std::mem::take(&mut self.fields.closes);
        self.fields.waited.clone_from(&closes);
        GoesOn { closes, quits }
    }

    /// After a quit that waited: whether its question has come up since, which has to be seen. The
    /// app may be hidden or behind others.
    pub fn take_quit_question(&mut self) -> bool {
        std::mem::take(&mut self.fields.asks)
    }

    /// A quit that waited goes on.
    pub(crate) fn quit_after_the_fields(&mut self, ctx: &Context) {
        self.request_quit(ctx);
        self.fields.asks = self.dialog.is_some() || self.message.is_some();
        ctx.request_repaint_of(ViewportId::ROOT);
    }
}
