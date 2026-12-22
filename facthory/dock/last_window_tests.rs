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

/// The red button closes its own workbook, and no other that was opened or edited while it asked.
#[test]
fn the_red_button_closes_its_own_workbook_and_no_other_opened_meanwhile() {
    for (edited, answer) in [(true, SaveAnswer::DontSave), (false, SaveAnswer::DontSave)] {
        let mut desk = Desk::new(false);
        desk.app.run("cell.set", json!({"cell": "A1", "input": "first"})).unwrap();
        let first = desk.window_of(0);
        desk.close(first);
        desk.app.run("file.new", json!({})).unwrap();
        desk.frames(2);
        let second = desk.app.session.active_window().unwrap();
        assert_ne!(first, second);
        if edited {
            desk.app.run("cell.set", json!({"cell": "A1", "input": "meanwhile"})).unwrap();
        }
        desk.app.enter_window(first);
        desk.answer(answer);
        desk.frames(2);
        assert_eq!(desk.app.session.documents().len(), 1, "edited: {edited}");
        assert_eq!((desk.app.session.documents()[0].is_dirty(), desk.window_of(0)), (edited, second));
        assert!(!desk.windows.without_window(&desk.app) && !desk.app.allow_close);
    }
}

/// Quit asks about a workbook that was edited while it asked about another.
#[test]
fn quit_asks_about_a_workbook_edited_while_it_asked_about_another() {
    let mut desk = Desk::new(false);
    desk.app.run("cell.set", json!({"cell": "A1", "input": "first"})).unwrap();
    let first = desk.window_of(0);
    desk.frame_with(|app, ctx| app.request_quit(ctx));
    desk.app.run("file.new", json!({})).unwrap();
    desk.app.run("cell.set", json!({"cell": "A1", "input": "meanwhile"})).unwrap();
    desk.frames(2);
    desk.app.enter_window(first);
    desk.answer(SaveAnswer::DontSave);
    assert_eq!((desk.app.session.documents().len(), desk.app.allow_close), (1, false));
    assert_eq!(desk.app.dialog.as_ref().map(|d| d.name()), Some("saveChanges"));
    desk.answer(SaveAnswer::Cancel);
    assert_eq!((desk.app.session.documents().len(), desk.app.allow_close), (1, false), "Cancel keeps the app and the work");
}

/// A workbook from the Finder that needs a password, or is damaged, with no window open.
#[test]
fn a_question_or_an_error_with_no_window_open_gets_one() {
    let dir = std::env::temp_dir().join(format!("facthory-grid-no-window-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (damaged, locked) = (dir.join("damaged.xlsx"), dir.join("locked.xlsx"));
    std::fs::write(&damaged, b"PK\x03\x04 and nothing that follows").unwrap();
    let mut session = facthorygrid_engine::Session::new();
    session.new_workbook();
    session.execute("cell.set", json!({"cell": "A1", "input": "secret"})).unwrap();
    session.execute("file.saveAs", json!({"path": locked})).unwrap();
    std::fs::write(&locked, facthorygrid_xlsx::testing::encrypt_workbook(&std::fs::read(&locked).unwrap(), "open")).unwrap();

    for (path, question) in [(&damaged, false), (&locked, true)] {
        let mut desk = Desk::new(false);
        desk.close(desk.window_of(0));
        assert!(desk.windows.without_window(&desk.app));
        desk.app.open_path(path.to_str().unwrap());
        assert!(desk.app.session.documents().is_empty() && (desk.app.message.is_some() || question), "{path:?} does not open");
        assert!(!desk.windows.without_window(&desk.app), "an update does not install over it");
        let sent = desk.frames(3);
        assert!(sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Visible(true)), "{path:?}: {sent:?}");
        assert_eq!(desk.app.dialog.as_ref().map(|d| d.name()), question.then_some("openPassword"), "{path:?}");
        assert_eq!(desk.app.message.is_some(), !question, "{path:?}: {:?}", desk.app.message);
        assert_eq!(desk.app.session.documents().len(), 1, "over a blank workbook");
        if question {
            // The answer opens the workbook in the blank one's place, as in any window.
            let r = desk.app.run("file.open", json!({"path": path, "password": "open"})).unwrap();
            desk.app.after_open(path.to_str(), &r);
            assert_eq!(desk.app.session.documents().len(), 1);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A print job that never ends. The sender goes with the test.
fn print_for_ever(desk: &mut Desk) -> std::sync::mpsc::Sender<Result<String, String>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let receiver = std::cell::Cell::new(Some(receiver));
    desk.app.services.print_native = Some(Box::new(move |_, _| receiver.take().unwrap()));
    desk.app.printing.printers.push(facthorygrid_ui_egui::printing::Printer::new("Queue").is_default(true));
    desk.app.printing.settings.destination = facthorygrid_ui_egui::printing::Destination::Printer("Queue".into());
    desk.app.run("cell.set", json!({"cell": "A1", "input": "printed"})).unwrap();
    desk.app.print_now(json!({}));
    assert!(desk.app.printing.busy(), "{:?}", desk.app.message);
    sender
}

/// Quit while a print job runs: held once, and said; then the red button is a window's own again.
#[test]
fn a_quit_that_a_print_job_held_leaves_the_red_button_to_the_window() {
    let mut desk = Desk::new(false);
    let _job = print_for_ever(&mut desk);
    // The close that upstream's quit sends once every workbook is answered for.
    desk.app.allow_close = true;
    let decision = desk.app.close_decision(&desk.ctx.clone());
    assert_eq!((decision, desk.app.allow_close), (craft_ui::shell::embed::CloseDecision::Hold, false));

    let sent = desk.close(desk.window_of(0));
    assert!(!sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Close), "{sent:?}");
    assert_eq!(desk.app.dialog.as_ref().map(|d| d.name()), Some("saveChanges"), "it asks about the workbook");
}

#[test]
fn quit_chosen_twice_goes_on_without_a_print_job_that_hangs() {
    let mut desk = Desk::new(false);
    let _job = print_for_ever(&mut desk);
    let sent = desk.frame_with(|app, ctx| app.request_quit(ctx));
    assert!(!sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Close));
    assert!(desk.app.message.as_ref().is_some_and(|m| m.1.contains("Quit again")), "{:?}", desk.app.message);
    assert!(desk.app.dialog.is_none());

    desk.frame_with(|app, ctx| app.request_quit(ctx));
    assert_eq!(desk.app.dialog.as_ref().map(|d| d.name()), Some("saveChanges"), "now it asks about the workbook");
    desk.answer(SaveAnswer::DontSave);
    assert!(desk.app.allow_close, "and quits");
}

/// The last window closes in full screen: it leaves full screen first, or its space stays black.
#[test]
fn a_window_in_full_screen_leaves_it_before_it_is_hidden() {
    let mut desk = Desk::new(false);
    desk.windows.fills_screen(true);
    let sent = desk.close(desk.window_of(0));
    let left = sent.iter().filter(|(_, c)| *c == ViewportCommand::Fullscreen(false)).count();
    assert_eq!(left, 1, "{sent:?}");
    assert!(!sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Visible(false)), "{sent:?}");
    desk.windows.fills_screen(false);
    let sent = desk.frames(1);
    assert!(sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Visible(false)), "{sent:?}");
}

/// Where the app quits with its last window (Windows, Linux), a print job holds that for as long as
/// it takes, and the app ends by itself once the job has.
#[test]
fn the_last_window_waits_for_a_print_job_and_then_quits() {
    let mut desk = Desk::new(true);
    let job = print_for_ever(&mut desk);
    let mut sent = desk.close(desk.window_of(0));
    sent.extend(desk.answer(SaveAnswer::DontSave));
    sent.extend(desk.frames(5));
    assert!(!sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Close) && !desk.app.allow_close, "{sent:?}");
    job.send(Ok("job 7".into())).unwrap();
    let sent = desk.frames(3);
    assert!(sent_to(&sent, ViewportId::ROOT, &ViewportCommand::Close) && desk.app.allow_close, "{sent:?}");
}

/// Text still being typed, in a cell or in a field that writes it as it loses the focus (a sheet's
/// name): the red button and Quit write it into the workbook and ask about it.
#[test]
fn text_still_being_typed_is_written_and_asked_about() {
    for (in_a_cell, quit) in [(true, false), (true, true), (false, false), (false, true)] {
        let case = format!("in a cell: {in_a_cell}, quit: {quit}");
        let mut desk = Desk::new(false);
        if in_a_cell {
            desk.app.begin_edit(Some("typed".into()), false);
        } else {
            desk.app.grid.renaming_tab = Some(0);
            desk.app.grid.rename_text = "typed".into();
        }
        desk.frames(3);
        assert!(!desk.app.session.documents()[0].is_dirty(), "{case}: still a draft");
        if quit {
            desk.frame_with(|app, ctx| app.request_quit(ctx));
            desk.frames(3);
        } else {
            desk.close(desk.window_of(0));
            desk.frames(2);
        }
        assert_eq!(desk.app.dialog.as_ref().map(|d| d.name()), Some("saveChanges"), "{case}: it asks");
        assert!(!desk.app.allow_close);
        let wb = &desk.app.session.documents()[0].wb;
        if in_a_cell {
            let shown = desk.app.session.execute("cell.get", json!({"cell": "A1"})).unwrap().to_string();
            assert!(shown.contains("typed"), "{case}: {shown}");
        } else {
            assert_eq!(wb.sheets[0].name, "typed", "{case}");
        }
        desk.answer(SaveAnswer::Cancel);
        assert_eq!(desk.app.session.documents().len(), 1, "{case}: Cancel keeps it");
        // And it closes the next time without another wait.
        desk.close(desk.window_of(0));
        assert_eq!(desk.app.dialog.as_ref().map(|d| d.name()), Some("saveChanges"), "{case}");
        desk.answer(SaveAnswer::DontSave);
        assert!(desk.windows.without_window(&desk.app), "{case}");
    }
}
