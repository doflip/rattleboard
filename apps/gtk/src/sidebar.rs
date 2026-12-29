//! The sidebar: one project at a time, its tabs, pins, modules, and labels, and the projects along
//! the bottom.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gtk::cairo;
use gtk::prelude::*;
use gtk4 as gtk;
use openboard_core::PinKind;

use crate::ui::{self, Glyph};
use crate::{A, Filter, View, dialogs};

fn row(icon: &impl IsA<gtk::Widget>, text: &str, trailing: &str, selected: bool, f: impl Fn() + 'static) -> gtk::Box {
    let row = ui::tab_stop(gtk::Orientation::Horizontal, 10);
    row.add_css_class("ob-row");
    if selected {
        row.add_css_class("ob-sel");
    }
    row.append(icon);
    let label = ui::lbl(text, "");
    label.set_hexpand(true);
    row.append(&label);
    if !trailing.is_empty() {
        row.append(&ui::lbl(trailing, "dim small"));
    }
    ui::on_click(&row, f);
    row
}

pub fn build(app: &A) {
    let bar = &app.sidebar;
    ui::clear(bar);
    let s = app.st.borrow();

    // Window buttons and the app name; dragging here moves the window.
    let top = ui::vbox(6);
    let controls = ui::hbox(0);
    controls.set_height_request(26);
    let lights = gtk::WindowControls::new(gtk::PackType::Start);
    lights.add_css_class("ob-lights");
    lights.set_valign(gtk::Align::Center);
    controls.append(&lights);
    top.append(&controls);
    let brand = ui::hbox(8);
    brand.set_margin_start(8);
    brand.set_margin_bottom(8);
    // The app icon chosen in Settings, as the Mac app shows its own.
    match crate::assets::icon_texture(&s.icon) {
        Some(texture) => {
            let logo = gtk::Image::from_paintable(Some(&texture));
            logo.set_pixel_size(20);
            logo.add_css_class("ob-logo");
            brand.append(&logo);
        }
        None => brand.append(&ui::icon("kanban")),
    }
    // The credit sits by the name like a trademark sign.
    let name = ui::hbox(1);
    name.append(&ui::lbl("Rattleboard", "brand"));
    let a = app.clone();
    let credit = ui::button(
        &ui::glyph(Glyph::Icon("info"), 11),
        "bare dim credit",
        "Based on OpenBoard, the original project by igorsyrbu and contributors.\nClick to open it on GitHub.",
        move || crate::links::launch(&a, "https://github.com/igorsyrbu/openboard"),
    );
    credit.set_valign(gtk::Align::Start);
    name.append(&credit);
    brand.append(&name);
    top.append(&brand);
    let handle = gtk::WindowHandle::new();
    handle.set_child(Some(&top));
    bar.append(&handle);

    let a = app.clone();
    bar.append(&row(&ui::icon("compose"), "New work item", "Ctrl N", false, move || dialogs::new_task(&a, None)));
    let a = app.clone();
    bar.append(&row(&ui::icon("search"), "Search", "Ctrl K", false, move || dialogs::palette(&a)));

    let list = ui::vbox(1);
    list.set_margin_top(10);
    let tabs = [
        (View::Home, "home", "Home"),
        (View::Overview, "grid", "Overview"),
        (View::Items, "layers", "Work items"),
        (View::Modules, "cube", "Modules"),
        (View::Labels, "tag", "Labels"),
    ];
    // A module or label row below is the selected one when the filter is just that row.
    let shortcut = s.modules.iter().any(|m| s.filter == Filter::module(&m.id))
        || s.labels.iter().any(|l| s.filter == Filter::label(&l.id));
    for (view, icon, title) in tabs {
        if view != View::Home && s.pid.is_empty() {
            continue;
        }
        let a = app.clone();
        let tab = row(&ui::icon(icon), title, "", s.view == view && !shortcut, move || a.go(view));
        if view == View::Home {
            tab.set_margin_bottom(10);
        }
        list.append(&tab);
    }

    if !s.pins.is_empty() {
        list.append(&ui::lbl("Pinned", "section"));
    }
    for (at, pin) in s.pins.iter().enumerate() {
        let pin_row = match pin.kind {
            PinKind::Task => {
                let Some(task) = s.tasks.iter().find(|t| t.id == pin.item_id) else { continue };
                let key = s.projects.iter().find(|p| p.id == s.pid).map(|p| p.key.clone()).unwrap_or_default();
                let (a, id) = (app.clone(), task.id.clone());
                let selected = s.selected.as_ref() == Some(&task.id);
                row(
                    &ui::glyph(Glyph::Kind(task.kind), 16),
                    &task.title,
                    &format!("{key}-{}", task.number),
                    selected,
                    move || {
                        a.st.borrow_mut().view = View::Items;
                        a.select(Some(id.clone()));
                    },
                )
            }
            PinKind::Module => {
                let Some(module) = s.modules.iter().find(|m| m.id == pin.item_id) else { continue };
                let (a, id) = (app.clone(), module.id.clone());
                row(&ui::icon("cube"), &module.name, "", false, move || a.show_items(Filter::module(&id)))
            }
            // Cycles were removed from the app; the core still stores them.
            PinKind::Cycle => continue,
        };
        let (a, pin, last, target) = (app.clone(), pin.clone(), s.pins.len() - 1, pin_row.clone());
        ui::on_right_click(&pin_row, move |x, y| {
            let mut items = Vec::new();
            for (title, to) in [("Move up", at.wrapping_sub(1)), ("Move down", at + 1)] {
                if to <= last {
                    let (a, id) = (a.clone(), pin.id.clone());
                    items.push(ui::item(title, move || {
                        a.act(a.store.move_pin(id.clone(), to as u32));
                    }));
                }
            }
            let (a, pin) = (a.clone(), pin.clone());
            items.push(ui::item("Unpin", move || a.toggle_pin(pin.kind, &pin.item_id, true)));
            ui::context_menu(&target, x, y, items);
        });
        list.append(&pin_row);
    }

    if !s.modules.is_empty() {
        list.append(&ui::lbl("Modules", "section"));
    }
    for module in &s.modules {
        let (a, id) = (app.clone(), module.id.clone());
        let selected = s.filter == Filter::module(&module.id);
        let module_row = row(&ui::icon("cube"), &module.name, "", selected, move || a.show_items(Filter::module(&id)));
        let (a, id, target) = (app.clone(), module.id.clone(), module_row.clone());
        let pinned = s.pins.iter().any(|p| p.kind == PinKind::Module && p.item_id == module.id);
        ui::on_right_click(&module_row, move |x, y| {
            let (a, id) = (a.clone(), id.clone());
            let pin =
                ui::item(if pinned { "Unpin" } else { "Pin" }, move || a.toggle_pin(PinKind::Module, &id, pinned));
            ui::context_menu(&target, x, y, vec![pin]);
        });
        list.append(&module_row);
    }

    if !s.labels.is_empty() {
        list.append(&ui::lbl("Labels", "section"));
    }
    for label in &s.labels {
        let (a, id) = (app.clone(), label.id.clone());
        let selected = s.filter == Filter::label(&label.id);
        list.append(&row(
            &ui::glyph(Glyph::Dot(ui::Rgb::token(&label.color)), 12),
            &label.name,
            "",
            selected,
            move || a.show_items(Filter::label(&id)),
        ));
    }

    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vadjustment(&app.adjustment("sidebar"))
        .vexpand(true)
        .child(&list)
        .build();
    bar.append(&scroller);

    // Settings, the projects, New Project.
    let bottom = ui::hbox(4);
    let a = app.clone();
    let gear = ui::button(&ui::icon("gear"), "bare step", "Settings (Ctrl ,)", move || dialogs::settings(&a));
    let a = app.clone();
    let new = ui::button(&ui::icon("plus"), "bare step", "New project (Ctrl Shift N)", move || {
        dialogs::edit_project(&a, None)
    });

    // The projects are dots, as in Arc, but the sidebar keeps its width: only so many fit, and
    // when there are more, arrows step the window along them, one project at a time, dimming at
    // the ends. The window follows the open project when that changes; the arrows alone can move
    // it away from the open one.
    let n = s.projects.len();
    // The sidebar's minimum width (`main.rs`) minus its padding (`style.css`).
    let row = 240 - 10 - 10;
    let dot = width_of(&ui::button(&ui::glyph(Glyph::Bullet, 16), "bare step", "", || {}));
    let arrow = width_of(&ui::button(&ui::icon("chevron"), "bare step", "", || {}));
    let slots = project_slots(row, dot, width_of(&gear) + width_of(&new), arrow, 4, n);
    let current = s.projects.iter().position(|p| p.id == s.pid).unwrap_or(0);
    let at = {
        let mut followed = app.project_pid.borrow_mut();
        let at = if *followed != s.pid {
            project_window(n, slots, app.project_at.get(), current)
        } else {
            app.project_at.get().min(n.saturating_sub(slots))
        };
        followed.clone_from(&s.pid);
        at
    };
    app.project_at.set(at);

    // The halo the last arrow click left, while it still plays: on the edge dot the window moved
    // toward, unless that dot is the open project's, which its icon or brightness already marks.
    let halo = app
        .halo
        .get()
        .filter(|h| h.last.elapsed() < Duration::from_millis(700))
        .filter(|_| n > slots);
    let halo_dir = halo.map(|h| h.dir);
    let halo_at = match halo_dir {
        Some(dir) if dir > 0 => {
            let i = at + slots - 1;
            (i < n && s.projects[i].id != s.pid).then_some(i)
        }
        Some(_) => (s.projects[at].id != s.pid).then_some(at),
        _ => None,
    };
    // The phase the rebuilt dot starts at: the burst's brightness now, so a mid-burst rebuild
    // doesn't flash the plain dot for a frame before the ticker takes over.
    let halo_phase_now = Rc::new(Cell::new(match halo {
        Some(h) => halo_phase(h.started.elapsed(), h.last.elapsed()),
        None => 0.0,
    }));
    let mut halo_area: Option<gtk::DrawingArea> = None;

    bottom.append(&gear);
    bottom.append(&ui::spacer());
    if n > slots {
        let a = app.clone();
        let prev = ui::button(&ui::icon("back"), "bare step", "Previous projects", move || {
            a.page_projects(-1)
        });
        if at == 0 {
            prev.set_sensitive(false);
        }
        bottom.append(&prev);
    }
    for (index, project) in s.projects.iter().enumerate().skip(at).take(slots) {
        let (a, pid) = (app.clone(), project.id.clone());
        // The current project shows its icon, if it has one.
        let tile: gtk::Widget = if project.id == s.pid && !project.icon.is_empty() {
            ui::project_tile(project, 16)
        } else if halo_at == Some(index) {
            let halo = halo_dot(halo_phase_now.clone());
            halo_area = Some(halo.clone());
            halo.upcast()
        } else {
            ui::glyph(Glyph::Bullet, 16).upcast()
        };
        if project.id != s.pid {
            tile.set_opacity(0.45);
        }
        let tip = if index < 9 { format!("{} (Alt {})", project.name, index + 1) } else { project.name.clone() };
        let b = ui::button(&tile, "bare step", &tip, move || a.open_project(&pid));
        let (a, p, target) = (app.clone(), project.clone(), b.clone());
        ui::on_right_click(&b, move |x, y| ui::context_menu(&target, x, y, dialogs::project_items(&a, &p)));
        bottom.append(&b);
    }
    if n > slots {
        let a = app.clone();
        let next = ui::button(&ui::icon("chevron"), "bare step", "More projects", move || {
            a.page_projects(1)
        });
        if at + slots >= n {
            next.set_sensitive(false);
        }
        bottom.append(&next);
    }
    bottom.append(&ui::spacer());
    bottom.append(&new);
    bar.append(&bottom);

    // The halo plays on the rebuilt row: grown once by the burst's first click, up through the
    // rest, faded out a moment after the last, and never past the burst it belongs to.
    if let Some(area) = halo_area {
        let (a, halo_no) = (app.clone(), app.halo_gen.get());
        let phase = halo_phase_now.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(16), move || {
            if a.halo_gen.get() != halo_no {
                return gtk::glib::ControlFlow::Break;
            }
            if let Some(h) = a.halo.get() {
                phase.set(halo_phase(h.started.elapsed(), h.last.elapsed()));
                area.queue_draw();
                if h.last.elapsed() < Duration::from_millis(720) {
                    return gtk::glib::ControlFlow::Continue;
                }
            }
            gtk::glib::ControlFlow::Break
        });
    }
}

/// How wide a widget asks to be before anything allocates it one.
fn width_of(w: &impl IsA<gtk::Widget>) -> i32 {
    w.measure(gtk::Orientation::Horizontal, -1).1
}

/// How many project dots fit the bottom row, whose width is `row`: `dot` is one dot, `ends` the
/// gear and the plus together, `arrow` a paging arrow and `gap` the row's spacing. Without arrows
/// the row is gear, spacer, dots, spacer, plus; with both it is gear, spacer, arrows and dots,
/// spacer, plus.
fn project_slots(row: i32, dot: i32, ends: i32, arrow: i32, gap: i32, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let fit = |fixed: i32, gaps: i32| (row - fixed - gaps * gap) / (dot + gap);
    if n <= fit(ends, 3).max(0) as usize {
        return n;
    }
    fit(ends + 2 * arrow, 5).max(1) as usize
}

/// The first dot the bottom row shows: the window keeps its place unless the open project
/// leaves it, and never runs past the last dot.
fn project_window(n: usize, slots: usize, at: usize, current: usize) -> usize {
    if slots >= n {
        return 0;
    }
    let at = at.min(n - slots);
    if current < at {
        current
    } else if current >= at + slots {
        current + 1 - slots
    } else {
        at
    }
}

/// The halo's brightness `since_start`, the burst's first click, and `since_last`, its last one:
/// it grows once, stays up while the clicks keep coming at any rate, and fades out a moment
/// after they stop.
fn halo_phase(since_start: Duration, since_last: Duration) -> f64 {
    let fade_in = (since_start.as_secs_f64() / 0.12).min(1.0);
    let fade_out = ((since_last.as_secs_f64() - 0.45) / 0.25).clamp(0.0, 1.0);
    fade_in * (1.0 - fade_out)
}

/// A project dot wearing the halo of the arrow that just moved the window, so the row's slide
/// stays visible while the dots are alike: a circle outline that detaches from the dot as it
/// brightens and settles back as it fades.
fn halo_dot(phase: Rc<Cell<f64>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(16);
    area.set_content_height(16);
    area.set_valign(gtk::Align::Center);
    area.set_draw_func(move |area, cr, w, _| {
        let fg = area.color();
        cr.scale(w as f64 / 16.0, w as f64 / 16.0);
        cr.set_line_width(1.3);
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_line_join(cairo::LineJoin::Round);
        let (r, g, b, a) = (fg.red() as f64, fg.green() as f64, fg.blue() as f64, fg.alpha() as f64);
        cr.set_source_rgba(r, g, b, a);
        ui::circle(cr, 8.0, 8.0, 3.0);
        let _ = cr.fill();
        let halo = phase.get();
        if halo > 0.0 {
            cr.set_source_rgba(r, g, b, a * halo);
            // The ring detaches: its radius grows as the halo brightens, and settles back as it
            // fades.
            ui::circle(cr, 8.0, 8.0, 3.6 + 2.4 * halo);
            let _ = cr.stroke();
        }
    });
    area
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_dots_fit_the_sidebar_and_five_once_the_arrows_arrive() {
        // The sizes the widgets measure: every bottom-bar button is 20 px wide.
        assert_eq!(project_slots(220, 20, 40, 20, 4, 0), 0);
        assert_eq!(project_slots(220, 20, 40, 20, 4, 7), 7);
        assert_eq!(project_slots(220, 20, 40, 20, 4, 8), 5);
        assert_eq!(project_slots(220, 20, 40, 20, 4, 22), 5);
    }

    #[test]
    fn the_window_follows_the_open_project() {
        // Alt 9 jumps past the window: the window moves to show that project.
        assert_eq!(project_window(22, 3, 0, 8), 6);
        assert_eq!(project_window(22, 3, 6, 2), 2);
        // It stays where the arrows left it otherwise, and never runs past the last dot.
        assert_eq!(project_window(22, 3, 6, 7), 6);
        assert_eq!(project_window(22, 3, 40, 21), 19);
        assert_eq!(project_window(4, 3, 2, 1), 1);
        assert_eq!(project_window(0, 0, 5, 0), 0);
    }

    #[test]
    fn the_halo_grows_once_holds_through_the_burst_and_fades_out_after_it() {
        // It grows from the burst's first click.
        assert!(halo_phase(Duration::from_millis(10), Duration::from_millis(10)) < 1.0);
        assert_eq!(halo_phase(Duration::from_millis(150), Duration::from_millis(150)), 1.0);
        // A third click half a second later keeps it up: no fresh growth.
        assert_eq!(halo_phase(Duration::from_millis(600), Duration::from_millis(100)), 1.0);
        // Once the clicks stop, it recedes: a moment of grace, then the fade.
        assert!(halo_phase(Duration::from_millis(1000), Duration::from_millis(480)) > 0.8);
        assert!(halo_phase(Duration::from_millis(1300), Duration::from_millis(700)) < 0.001);
    }
}
