//! Git commits on work items: the panel's rows, choosing a commit, and reading one. OpenBoard has
//! these screens only in its Mac app; `git` itself runs in the core.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4 as gtk;
use openboard_core::{CommitDetails, RecentCommit, TaskItem};

use crate::dialogs::{self, modal};
use crate::panel::prop;
use crate::{A, ui};

fn short(id: &str) -> &str {
    id.get(..7).unwrap_or(id)
}

/// When it was committed, in this computer's time zone.
fn when(date: &str) -> String {
    glib::DateTime::from_iso8601(date, None).map(|time| ui::stamp(time.to_unix() * 1000)).unwrap_or_default()
}

/// Whether `text` can be all or the start of a commit's hash.
fn is_id(text: &str) -> bool {
    (4..=64).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn copy(app: &A, id: &str) {
    app.win.clipboard().set_text(id);
}

/// The Commit row, and Committed below it when there is one.
pub fn rows(app: &A, task: &TaskItem) -> Vec<gtk::Box> {
    let (a, tid) = (app.clone(), task.id.clone());
    let choose = move || choose(&a, &tid);
    let Some(id) = task.commit_id.clone() else {
        return vec![prop("commit", "Commit", &ui::text_button("Add commit…", "pill", choose))];
    };
    let value = ui::hbox(4);
    let (a, pid, full) = (app.clone(), task.project_id.clone(), id.clone());
    let hash = ui::lbl(short(&id), "mono");
    value.append(&ui::button(&hash, "pill", "Open commit (Ctrl Alt O)", move || open(&a, &pid, &full)));
    let (a, full) = (app.clone(), id.clone());
    let (b, tid) = (app.clone(), task.id.clone());
    let items = vec![
        ui::item("Copy full commit ID", move || copy(&a, &full)),
        ui::item("Change commit…", choose),
        ui::item("Unlink commit", move || b.edit_task(&tid, |t| (t.commit_id, t.commit_date) = (None, None))),
    ];
    value.append(&ui::menu_button(&ui::icon("dots"), "Commit options", items));
    let date = ui::lbl(&when(task.commit_date.as_deref().unwrap_or("")), "dim");
    vec![prop("commit", "Commit", &value), prop("clock", "Committed", &date)]
}

/// Ctrl Alt O and Ctrl Alt C on the selected work item, as on the Mac.
pub fn open_selected(app: &A) {
    if let Some((task, id)) = selected(app) {
        open(app, &task.project_id, &id);
    }
}

pub fn copy_selected(app: &A) {
    if let Some((_, id)) = selected(app) {
        copy(app, &id);
    }
}

fn selected(app: &A) -> Option<(TaskItem, String)> {
    let id = app.st.borrow().selected.clone()?;
    let task = app.task(&id)?;
    let commit = task.commit_id.clone()?;
    Some((task, commit))
}

fn open(app: &A, project_id: &str, id: &str) {
    match app.store.commit_details(project_id.to_string(), id.to_string()) {
        Ok(details) => show(app, details),
        Err(error) => app.error(&error.to_string()),
    }
}

/// A window with what `git show --stat` says of the commit.
fn show(app: &A, details: CommitDetails) {
    let (window, body) = modal(app, &format!("Commit {}", short(&details.id)), 760);
    let text = gtk::TextView::new();
    text.buffer().set_text(&details.text);
    text.set_editable(false);
    text.set_cursor_visible(false);
    text.set_monospace(true);
    text.add_css_class("ob-notes");
    let scroller = gtk::ScrolledWindow::builder().min_content_height(420).vexpand(true).child(&text).build();
    body.append(&scroller);
    let place = ui::lbl(&details.repository, "dim small");
    place.set_hexpand(true);
    let row = ui::hbox(8);
    row.append(&place);
    let copied = gtk::Label::new(Some("Copy full ID"));
    let (a, id, label) = (app.clone(), details.id.clone(), copied.clone());
    row.append(&ui::button(&copied, "pill", &details.id, move || {
        copy(&a, &id);
        label.set_text("Copied");
    }));
    if let Some(address) = details.github_url {
        let (a, weak) = (app.clone(), window.downgrade());
        row.append(&ui::text_button("Open on GitHub", "pill", move || {
            let (a, address) = (a.clone(), address.clone());
            let shown = address.clone();
            gtk::UriLauncher::new(&address).launch(weak.upgrade().as_ref(), gio::Cancellable::NONE, move |opened| {
                if let Err(error) = opened {
                    a.error(&format!("Couldn't open {shown}: {error}"));
                }
            });
        }));
    }
    let weak = window.downgrade();
    let done = ui::text_button("Done", "pill primary", move || {
        if let Some(window) = weak.upgrade() {
            window.close();
        }
    });
    row.append(&done);
    body.append(&row);
    window.present();
    done.grab_focus();
}

/// Asks for the commit of a work item: one of the repository's newest, or any by its ID.
fn choose(app: &A, task_id: &str) {
    let Some(task) = app.task(task_id) else { return };
    match app.store.project_repository(task.project_id.clone()) {
        Ok(Some(_)) => {}
        Ok(None) => {
            let Some(project) = app.st.borrow().projects.iter().find(|p| p.id == task.project_id).cloned() else {
                return;
            };
            let a = app.clone();
            return dialogs::confirm(
                app,
                "This project has no Git repository",
                "Choose its folder in Project settings, then link commits to its work items.",
                "Project settings…",
                move || dialogs::edit_project(&a, Some(project.clone())),
            );
        }
        Err(error) => return app.error(&error.to_string()),
    }
    let recent = app.store.recent_commits(task.project_id.clone());
    let (window, body) = modal(app, "Link a commit", 560);
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some("Find a recent commit, or enter any commit ID"));
    body.append(&entry);
    let problem = ui::wrapped("", "dim", 70);
    problem.set_visible(false);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Browse);
    list.add_css_class("ob-plain");
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(360)
        .child(&list)
        .build();
    body.append(&scroller);
    body.append(&problem);
    let say = move |text: &str| {
        problem.set_text(text);
        problem.set_visible(!text.is_empty());
    };
    let recent = recent.unwrap_or_else(|error| {
        say(&error.to_string());
        Vec::new()
    });

    let shown: Rc<RefCell<Vec<String>>> = Rc::default();
    let fill = {
        let (list, shown, say) = (list.clone(), shown.clone(), say.clone());
        move |query: &str| {
            list.remove_all();
            let query = query.trim().to_lowercase();
            let mut ids = Vec::new();
            for commit in recent.iter().filter(|commit| fits(commit, &query)) {
                list.append(&line(short(&commit.commit_id), &commit.title, &when(&commit.commit_date)));
                ids.push(commit.commit_id.clone());
            }
            if is_id(&query) && !ids.iter().any(|id| id.starts_with(&query)) {
                list.append(&line(short(&query), "Look up this commit ID", ""));
                ids.push(query.clone());
            }
            if !query.is_empty() {
                say(if ids.is_empty() {
                    "None of the newest 50 commits. Enter an ID to link an older one."
                } else {
                    ""
                });
            }
            shown.replace(ids);
            list.select_row(list.row_at_index(0).as_ref());
        }
    };
    fill("");
    entry.connect_changed(move |entry| fill(&entry.text()));

    let link = {
        let (a, weak, tid) = (app.clone(), window.downgrade(), task_id.to_string());
        let list = list.clone();
        Rc::new(move || {
            let index = list.selected_row().map_or(0, |row| row.index()) as usize;
            let Some(id) = shown.borrow().get(index).cloned() else { return };
            if let Some(before) = a.task(&tid)
                && before.commit_id.as_ref() != Some(&id)
            {
                // The core finds the full ID and the date.
                let edited = TaskItem { commit_id: Some(id), commit_date: None, ..before.clone() };
                if let Err(error) = a.store.update_task_from(before, edited) {
                    return say(&error.to_string());
                }
                a.refresh();
            }
            if let Some(window) = weak.upgrade() {
                window.close();
            }
        })
    };
    let on_click = link.clone();
    list.connect_row_activated(move |_, _| on_click());
    let on_enter = link.clone();
    entry.connect_activate(move |_| on_enter());
    // Up and Down move the selection while the caret stays in the field.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let rows = list.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        let step = match key {
            gdk::Key::Down => 1,
            gdk::Key::Up => -1,
            _ => return glib::Propagation::Proceed,
        };
        let at = rows.selected_row().map_or(0, |row| row.index());
        if let Some(row) = rows.row_at_index(at + step) {
            rows.select_row(Some(&row));
            let area = scroller.vadjustment();
            if let Some(bounds) = row.compute_bounds(&rows) {
                area.clamp_page(bounds.y() as f64, (bounds.y() + bounds.height()) as f64);
            }
        }
        glib::Propagation::Stop
    });
    entry.add_controller(keys);
    body.append(&dialogs::buttons(&window, "Link", move || link()));
    window.present();
    entry.grab_focus();
}

fn fits(commit: &RecentCommit, query: &str) -> bool {
    commit.title.to_lowercase().contains(query) || (query.len() <= 64 && commit.commit_id.starts_with(query))
}

fn line(id: &str, title: &str, date: &str) -> gtk::Box {
    let row = ui::hbox(10);
    row.set_margin_top(5);
    row.set_margin_bottom(5);
    row.set_margin_start(6);
    row.set_margin_end(6);
    row.append(&ui::lbl(id, "mono"));
    let title = ui::lbl(title, "");
    title.set_hexpand(true);
    row.append(&title);
    row.append(&ui::lbl(date, "dim small"));
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_is_found_by_title_or_by_the_start_of_its_id() {
        let commit = RecentCommit {
            commit_id: "b682b3f0".into(),
            commit_date: "2026-11-20T10:30:00+01:00".into(),
            title: "Fix the Board".into(),
        };
        assert!(fits(&commit, "") && fits(&commit, "board") && fits(&commit, "b682"));
        assert!(!fits(&commit, "682b"));
        assert!(is_id("b682") && !is_id("b68") && !is_id("HEAD"));
        assert_eq!((short("b682b3f0"), short("ab")), ("b682b3f", "ab"));
        assert!(!when(&commit.commit_date).is_empty() && when("").is_empty());
    }
}
