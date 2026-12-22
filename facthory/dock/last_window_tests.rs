//! The Dock's click after the last window closed (`doc_windows/last_window.rs`): part of the
//! Facthory patch set (`facthory/dock/`), not of upstream.

use egui::{ViewportCommand, ViewportId};
use facthorygrid_ui_egui::SaveAnswer;
use serde_json::json;

use super::{Desk, sent_to};

/// A click in the Dock, as the app's `logic` passes it on.
fn click(desk: &mut Desk) -> Vec<(ViewportId, ViewportCommand)> {
    desk.windows.show_a_window(&mut desk.app);
    desk.frames(3)
}

#[test]
fn the_last_window_closes_the_app_stays_and_a_dock_click_opens_a_window() {
    let mut desk = Desk::new(false);
    for _ in 0..2 {
        assert!(!desk.windows.without_window(&desk.app));
        let sent = desk.close(desk.window_of(0));
        assert!(sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Visible(false)), "{sent:?}");
        assert!(!sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Close), "the app stays: {sent:?}");
        assert!(desk.windows.without_window(&desk.app));

        let sent = click(&mut desk);
        assert!(sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Visible(true)), "{sent:?}");
        assert!(sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Focus), "{sent:?}");
        assert_eq!(desk.windows.root_window(), Some(desk.window_of(0)), "on a workbook, as at start");
        assert_eq!(desk.app.session.documents().len(), 1);
    }
}

#[test]
fn a_dock_click_leaves_open_windows_alone() {
    let mut desk = Desk::new(false);
    desk.app.run("cell.set", json!({"cell": "A1", "input": "kept"})).unwrap();
    click(&mut desk);
    assert_eq!(desk.app.session.documents().len(), 1);

    // The last window asks about its changes: it is still there, and so is the question.
    desk.close(desk.window_of(0));
    click(&mut desk);
    assert_eq!((desk.app.session.documents().len(), desk.app.dialog.as_ref().map(|d| d.name())), (1, Some("saveChanges")));
    desk.answer(SaveAnswer::DontSave);
    desk.frames(2);
    assert!(desk.windows.without_window(&desk.app));
    click(&mut desk);
    assert_eq!(desk.app.session.documents().len(), 1);
    assert!(!desk.app.session.documents()[0].is_dirty(), "a new workbook, not the one that closed");
}

#[test]
fn quit_ends_the_app_without_a_window() {
    let mut desk = Desk::new(false);
    desk.close(desk.window_of(0));
    let sent = desk.frame_with(|app, ctx| app.request_quit(ctx));
    assert!(sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Close), "{sent:?}");
    assert!(desk.app.allow_close);
}
