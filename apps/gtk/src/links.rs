//! Links between work items (`blocks`, `relates`) and evidence (a URL or a file path): the panel's
//! Links section and the window that adds one. OpenBoard has these screens only in its Mac app.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4 as gtk;
use openboard_core::{ItemLink, LinkKind, TaskItem, TaskStatus};

use crate::dialogs::{self, modal};
use crate::{A, ui};

/// `WEB-12`, for a work item of any project.
fn key(app: &A, task: &TaskItem) -> String {
    let s = app.st.borrow();
    let project = s.projects.iter().find(|p| p.id == task.project_id);
    format!("{}-{}", project.map_or("", |p| p.key.as_str()), task.number)
}

/// How a link reads from `task`'s side.
fn badge(link: &ItemLink, task_id: &str) -> &'static str {
    match (link.kind, link.source_item == task_id) {
        (LinkKind::Blocks, true) => "Blocks",
        (LinkKind::Blocks, false) => "Blocked by",
        (LinkKind::Relates, _) => "Relates to",
        (LinkKind::Evidence, _) => "Evidence",
    }
}

/// A reference that opens in the browser, or as a file with its usual app.
fn address(reference: &str) -> Option<String> {
    let reference = reference.trim();
    let lower = reference.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(reference.to_string())
    } else if reference.starts_with('/') {
        Some(gio::File::for_path(reference).uri().to_string())
    } else {
        None
    }
}

pub fn launch(app: &A, uri: &str) {
    let (a, shown) = (app.clone(), uri.to_string());
    gtk::UriLauncher::new(uri).launch(Some(&app.win), gio::Cancellable::NONE, move |opened| {
        if let Err(error) = opened {
            a.error(&format!("Couldn't open {shown}: {error}"));
        }
    });
}

/// The Links title with its add button, then one row per link.
pub fn section(app: &A, task: &TaskItem, links: &Result<Vec<ItemLink>, String>) -> gtk::Box {
    let section = ui::vbox(6);
    section.set_margin_top(8);
    let head = ui::hbox(6);
    let title = ui::lbl("Links", "strong small");
    title.set_hexpand(true);
    head.append(&title);
    let (a, tid) = (app.clone(), task.id.clone());
    head.append(&ui::button(&ui::icon("plus"), "bare", "Add link (Ctrl L)", move || add(&a, &tid)));
    section.append(&head);
    match links {
        Err(error) => section.append(&ui::wrapped(error, "dim small", 40)),
        Ok(links) if links.is_empty() => section.append(&ui::lbl("None", "dim small")),
        Ok(links) => {
            for link in links {
                section.append(&row(app, task, link));
            }
        }
    }
    section
}

fn row(app: &A, task: &TaskItem, link: &ItemLink) -> gtk::Box {
    let outgoing = link.source_item == task.id;
    let other_id = if outgoing { link.target_item.clone() } else { Some(link.source_item.clone()) };
    let other = match link.kind {
        LinkKind::Evidence => None,
        _ => other_id.as_ref().and_then(|id| app.store.task(id.clone()).ok().flatten()),
    };
    let text = match (&other, link.kind) {
        (_, LinkKind::Evidence) => link.target_ref.clone().unwrap_or_default(),
        (Some(other), _) => format!("{} · {}", key(app, other), other.title),
        (None, _) => other_id.unwrap_or_default(),
    };
    // A blocker that isn't finished yet is what holds this item up.
    let holding =
        link.kind == LinkKind::Blocks && !outgoing && other.as_ref().is_some_and(|o| o.status != TaskStatus::Done);
    let words = ui::vbox(1);
    words.append(&ui::lbl(badge(link, &task.id), "dim small"));
    let label = ui::lbl(&text, if holding { "critical" } else { "" });
    label.set_tooltip_text(Some(&text));
    words.append(&label);
    words.set_hexpand(true);

    let line = ui::hbox(6);
    let reference = link.target_ref.as_deref().and_then(address);
    let a = app.clone();
    match (other, reference) {
        (Some(other), _) => {
            line.append(&ui::button(&words, "bare", "Open this work item", move || a.open_task(&other)))
        }
        (None, Some(uri)) => line.append(&ui::button(&words, "bare", &uri.clone(), move || launch(&a, &uri))),
        (None, None) => line.append(&words),
    }
    let (a, id) = (app.clone(), link.id.clone());
    line.append(&ui::button(&ui::glyph(ui::Glyph::Icon("close"), 12), "bare", "Remove link", move || {
        if a.act(a.store.delete_item_link(id.clone())).is_some() {
            a.refresh();
        }
    }));
    line
}

/// Ctrl L on the selected work item.
pub fn add_selected(app: &A) {
    let id = app.st.borrow().selected.clone();
    if let Some(id) = id {
        add(app, &id);
    }
}

struct Candidate {
    task: TaskItem,
    key: String,
    project: String,
}

impl Candidate {
    fn fits(&self, words: &[&str]) -> bool {
        let text = format!("{} {} {}", self.key, self.task.title, self.project).to_lowercase();
        words.iter().all(|word| text.contains(word))
    }
}

const KINDS: [(&str, LinkKind); 3] = [
    ("Blocks (this item blocks another)", LinkKind::Blocks),
    ("Relates to (another work item)", LinkKind::Relates),
    ("Evidence (URL or file path)", LinkKind::Evidence),
];

/// Asks what to link the work item to: another open item of any project, or a URL or path.
fn add(app: &A, task_id: &str) {
    let Some(task) = app.task(task_id) else { return };
    let mut candidates = Vec::new();
    let projects = app.st.borrow().projects.clone();
    for project in &projects {
        for other in app.store.tasks(project.id.clone()).unwrap_or_default() {
            if other.id != task.id && other.status != TaskStatus::Done {
                let key = format!("{}-{}", project.key, other.number);
                candidates.push(Candidate { task: other, key, project: project.name.clone() });
            }
        }
    }
    let candidates = Rc::new(candidates);

    let (window, body) = modal(app, &format!("Add link to {}", key(app, &task)), 560);
    let kinds = gtk::DropDown::from_strings(&KINDS.map(|(name, _)| name));
    body.append(&kinds);
    let entry = gtk::Entry::new();
    body.append(&entry);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Browse);
    list.add_css_class("ob-plain");
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(300)
        .child(&list)
        .build();
    body.append(&scroller);
    let problem = ui::wrapped("", "dim", 70);
    problem.set_visible(false);
    body.append(&problem);
    let say = move |text: &str| {
        problem.set_text(text);
        problem.set_visible(!text.is_empty());
    };

    let shown: Rc<RefCell<Vec<usize>>> = Rc::default();
    let fill = {
        let (list, shown, candidates, kinds, entry, scroller, say) = (
            list.clone(),
            shown.clone(),
            candidates.clone(),
            kinds.clone(),
            entry.clone(),
            scroller.clone(),
            say.clone(),
        );
        let here = task.project_id.clone();
        move || {
            let evidence = KINDS[kinds.selected() as usize].1 == LinkKind::Evidence;
            scroller.set_visible(!evidence);
            entry.set_placeholder_text(Some(if evidence {
                "https://… or /path/to/file"
            } else {
                "Search open work items"
            }));
            list.remove_all();
            let query = entry.text().to_lowercase();
            let words: Vec<&str> = query.split_whitespace().collect();
            let mut at = Vec::new();
            for (index, candidate) in candidates.iter().enumerate().filter(|(_, c)| c.fits(&words)) {
                let project = if candidate.task.project_id == here { "" } else { candidate.project.as_str() };
                list.append(&line(&candidate.key, &candidate.task.title, project));
                at.push(index);
            }
            say(match () {
                _ if evidence => "",
                _ if candidates.is_empty() => "No open work items available to link.",
                _ if at.is_empty() => "No open work item matches.",
                _ => "",
            });
            shown.replace(at);
            list.select_row(list.row_at_index(0).as_ref());
        }
    };
    let fill = Rc::new(fill);
    fill();
    let refill = fill.clone();
    entry.connect_changed(move |_| refill());
    let (refill, field) = (fill.clone(), entry.clone());
    kinds.connect_selected_notify(move |_| {
        refill();
        field.grab_focus();
    });

    let link = {
        let (a, weak, tid, list, entry, kinds) =
            (app.clone(), window.downgrade(), task.id.clone(), list.clone(), entry.clone(), kinds.clone());
        Rc::new(move || {
            let kind = KINDS[kinds.selected() as usize].1;
            let (target, reference) = if kind == LinkKind::Evidence {
                (None, Some(entry.text().trim().to_string()))
            } else {
                let index = list.selected_row().map_or(0, |row| row.index()) as usize;
                let Some(&at) = shown.borrow().get(index) else { return };
                (Some(candidates[at].task.id.clone()), None)
            };
            if let Err(error) = a.store.create_item_link(tid.clone(), kind, target, reference) {
                return say(&error.to_string());
            }
            a.refresh();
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
    body.append(&dialogs::buttons(&window, "Add", move || link()));
    window.present();
    entry.grab_focus();
}

fn line(key: &str, title: &str, project: &str) -> gtk::Box {
    let row = ui::hbox(10);
    row.set_margin_top(5);
    row.set_margin_bottom(5);
    row.set_margin_start(6);
    row.set_margin_end(6);
    row.append(&ui::lbl(key, "mono dim"));
    let title = ui::lbl(title, "");
    title.set_hexpand(true);
    row.append(&title);
    row.append(&ui::lbl(project, "dim small"));
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_read_from_either_side_and_evidence_opens_only_urls_and_paths() {
        let link = ItemLink {
            id: "l".into(),
            source_item: "a".into(),
            kind: LinkKind::Blocks,
            target_item: Some("b".into()),
            target_ref: None,
            created_at: 0,
        };
        assert_eq!((badge(&link, "a"), badge(&link, "b")), ("Blocks", "Blocked by"));
        assert_eq!(address(" https://x.org/a "), Some("https://x.org/a".into()));
        assert_eq!(address("/tmp/a b"), Some("file:///tmp/a%20b".into()));
        assert_eq!(address("notes.txt"), None);
    }
}
