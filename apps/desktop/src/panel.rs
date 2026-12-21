//! The open task, beside the board.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use rattleboard_client::Task as BoardTask;
use serde_json::{Map, Value, json};

use crate::desk::Desk;
use crate::draft::Draft;
use crate::style::{KINDS, PRIORITIES, chip, color, dot, named};

/// Typing is saved when it stops for this long, and when the field or the task is left.
const SAVE_AFTER: Duration = Duration::from_millis(800);

pub struct Panel {
    pub task_id: String,
    pub title: Entity<InputState>,
    pub notes: Entity<TextareaState>,
    pub due: Entity<InputState>,
    pub drafts: Drafts,
    /// Replacing it drops the one before, which starts the wait again.
    saving: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

#[derive(Default)]
pub struct Drafts {
    pub title: Draft,
    pub notes: Draft,
    pub due: Draft,
}

/// A choice in a menu: its words, whether it is the current one, and what to change.
struct Choice {
    label: SharedString,
    is_chosen: bool,
    edit: Value,
}

impl Panel {
    pub fn new(task: &BoardTask, window: &mut Window, cx: &mut Context<Desk>) -> Panel {
        let due_text = task.due_date.clone().unwrap_or_default();
        let title = cx.new(|cx| InputState::new(window, cx).default_value(task.title.clone()));
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(6, 24)
                .placeholder("Notes")
                .default_value(task.notes.clone())
        });
        let due = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("YYYY-MM-DD")
                .default_value(due_text.clone())
        });
        let subscriptions = vec![
            cx.subscribe_in(&title, window, |desk, _, event, window, cx| {
                desk.typed(event, true, window, cx)
            }),
            cx.subscribe_in(&notes, window, |desk, _, event, window, cx| match event {
                // Enter is a new line here.
                InputEvent::PressEnter { .. } => {}
                event => desk.typed(event, true, window, cx),
            }),
            // Half a date is refused, so it waits for the end.
            cx.subscribe_in(&due, window, |desk, _, event, window, cx| {
                desk.typed(event, false, window, cx)
            }),
        ];
        Panel {
            task_id: task.id.clone(),
            title,
            notes,
            due,
            drafts: Drafts {
                title: Draft::new(&task.title),
                notes: Draft::new(&task.notes),
                due: Draft::new(&due_text),
            },
            saving: None,
            _subscriptions: subscriptions,
        }
    }
}

impl Desk {
    fn typed(
        &mut self,
        event: &InputEvent,
        while_typing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change if while_typing => {
                let wait = cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(SAVE_AFTER).await;
                    let _ =
                        this.update_in(cx, |this, window, cx| this.save_panel(false, window, cx));
                });
                if let Some(panel) = &mut self.panel {
                    panel.saving = Some(wait);
                }
            }
            InputEvent::Blur | InputEvent::PressEnter { .. } => self.save_panel(true, window, cx),
            _ => {}
        }
    }

    /// The unsaved fields as one call, so they are saved together or not at all.
    fn unsaved(&mut self, with_due: bool, cx: &App) -> Option<Value> {
        let panel = self.panel.as_mut()?;
        let task = self.board.task(&panel.task_id)?;
        let mut args = Map::new();
        let title = panel.title.read(cx).value();
        // A task can't be without a title; the old one comes back when the field is left.
        if !title.trim().is_empty()
            && let Some(title) = panel.drafts.title.take_unsaved(title.trim())
        {
            args.insert("title".into(), title.into());
        }
        if let Some(notes) = panel
            .drafts
            .notes
            .take_unsaved(&panel.notes.read(cx).value())
        {
            args.insert("notes".into(), notes.into());
        }
        if with_due
            && let Some(due) = panel
                .drafts
                .due
                .take_unsaved(panel.due.read(cx).value().trim())
        {
            args.insert("due".into(), due.into());
        }
        if args.is_empty() {
            return None;
        }
        args.insert("id".into(), self.board.name_of(task).into());
        Some(Value::Object(args))
    }

    pub fn save_panel(&mut self, with_due: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(args) = self.unsaved(with_due, cx) else {
            return;
        };
        let task_id = self.panel.as_ref().map(|panel| panel.task_id.clone());
        self.ask(
            "update_task",
            args,
            window,
            cx,
            move |this, answer, _, _| {
                if answer.is_none()
                    && let Some(panel) = this
                        .panel
                        .as_mut()
                        .filter(|panel| Some(&panel.task_id) == task_id.as_ref())
                {
                    panel.drafts.title.refused();
                    panel.drafts.notes.refused();
                    panel.drafts.due.refused();
                }
            },
        );
    }

    /// For the end of the app, which doesn't wait for answers.
    pub fn save_drafts(&mut self, cx: &App) {
        if let Some(args) = self.unsaved(true, cx) {
            self.send("update_task", args);
        }
    }

    pub fn close_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_panel(true, window, cx);
        self.panel = None;
    }

    /// Takes over what others changed of the open task.
    pub fn refresh_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.panel else { return };
        let Some(task) = self.board.task(&panel.task_id) else {
            self.panel = None;
            return;
        };
        let typed = panel.title.read(cx).value();
        if let Some(text) = panel.drafts.title.board_has(&task.title, typed.trim()) {
            panel
                .title
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        let typed = panel.notes.read(cx).value();
        if let Some(text) = panel.drafts.notes.board_has(&task.notes, &typed) {
            panel
                .notes
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        let typed = panel.due.read(cx).value();
        if let Some(text) = panel
            .drafts
            .due
            .board_has(task.due_date.as_deref().unwrap_or(""), typed.trim())
        {
            panel
                .due
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    fn choose_version(&mut self, mine: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &mut self.panel else { return };
        if mine {
            panel.drafts.title.keep_mine();
            panel.drafts.notes.keep_mine();
            panel.drafts.due.keep_mine();
            self.save_panel(true, window, cx);
        } else {
            if let Some(text) = panel.drafts.title.use_theirs() {
                panel
                    .title
                    .update(cx, |input, cx| input.set_value(text, window, cx));
            }
            if let Some(text) = panel.drafts.notes.use_theirs() {
                panel
                    .notes
                    .update(cx, |input, cx| input.set_value(text, window, cx));
            }
            if let Some(text) = panel.drafts.due.use_theirs() {
                panel
                    .due
                    .update(cx, |input, cx| input.set_value(text, window, cx));
            }
        }
        cx.notify();
    }

    fn conflict(&self, panel: &Panel, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let drafts = &panel.drafts;
        let fields = [
            ("title", &drafts.title),
            ("notes", &drafts.notes),
            ("due date", &drafts.due),
        ];
        let theirs: Vec<_> = fields
            .iter()
            .filter_map(|(name, draft)| Some(format!("{name}: {}", draft.theirs.as_ref()?)))
            .collect();
        if theirs.is_empty() {
            return None;
        }
        Some(
            div()
                .id("conflict")
                .test_support()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(cx.theme().warning.opacity(0.15))
                .child("Someone else changed this while you were typing:")
                .children(theirs.into_iter().map(|text| {
                    div()
                        .max_h_32()
                        .overflow_hidden()
                        .text_color(cx.theme().muted_foreground)
                        .child(text)
                }))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("keep-mine")
                                .small()
                                .primary()
                                .label("Keep mine")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.choose_version(true, window, cx)
                                })),
                        )
                        .child(
                            Button::new("use-theirs")
                                .small()
                                .label("Use theirs")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.choose_version(false, window, cx)
                                })),
                        ),
                ),
        )
    }

    /// A button that shows the current choice and opens the others.
    fn menu(
        &self,
        id: &'static str,
        name: &str,
        current: SharedString,
        choices: Vec<Choice>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let choices = Rc::new(choices);
        let desk = cx.weak_entity();
        let name: SharedString = name.to_string().into();
        Button::new(id)
            .small()
            .label(current)
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for choice in choices.iter() {
                    let (desk, name, edit) = (desk.clone(), name.clone(), choice.edit.clone());
                    let item = PopupMenuItem::new(choice.label.clone()).checked(choice.is_chosen);
                    menu = menu.item(item.on_click(move |_, window, cx| {
                        let mut args = edit.clone();
                        args["id"] = name.as_ref().into();
                        let _ =
                            desk.update(cx, |desk, cx| desk.run("update_task", args, window, cx));
                    }));
                }
                menu
            })
    }

    pub fn panel_view(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let panel = self.panel.as_ref()?;
        let task = self.board.task(&panel.task_id)?;
        let name = self.board.name_of(task);
        let lanes = self.board.lanes_of(&task.project_id);
        let lane = lanes
            .iter()
            .find(|lane| lane.id == task.lane_id)
            .map_or("", |lane| lane.name.as_str());
        let lane: SharedString = lane.to_string().into();
        let lanes = lanes
            .iter()
            .map(|it| Choice {
                label: it.name.clone().into(),
                is_chosen: it.id == task.lane_id,
                edit: json!({ "status": it.name }),
            })
            .collect();
        let values =
            |field: &str, values: &[(&str, &'static str, &str)], current: &str| -> Vec<Choice> {
                let choice = |value: &(&str, &'static str, &str)| Choice {
                    label: value.1.into(),
                    is_chosen: value.0 == current,
                    edit: json!({ field: value.0 }),
                };
                values.iter().map(choice).collect()
            };
        let labels = self.board.labels_of(&task.project_id);
        let chosen: Vec<_> = labels
            .iter()
            .filter(|label| task.label_ids.contains(&label.id))
            .collect();
        let label_chips: Vec<_> = chosen
            .iter()
            .map(|label| chip(label.name.clone(), color(&label.color)))
            .collect();
        let label_choices: Vec<_> = labels
            .iter()
            .map(|label| {
                let is_chosen = task.label_ids.contains(&label.id);
                let field = if is_chosen {
                    "remove_labels"
                } else {
                    "add_labels"
                };
                Choice {
                    label: label.name.clone().into(),
                    is_chosen,
                    edit: json!({ field: [label.name] }),
                }
            })
            .collect();
        let modules: Vec<_> = self
            .board
            .modules
            .iter()
            .filter(|module| module.project_id == task.project_id)
            .collect();
        let module = modules
            .iter()
            .find(|module| Some(&module.id) == task.module_id.as_ref());
        let module_name: SharedString =
            module.map_or("No module".into(), |module| module.name.clone().into());
        let mut module_choices = vec![Choice {
            label: "No module".into(),
            is_chosen: module.is_none(),
            edit: json!({ "module": "" }),
        }];
        module_choices.extend(modules.iter().map(|module| Choice {
            label: module.name.clone().into(),
            is_chosen: Some(&module.id) == task.module_id.as_ref(),
            edit: json!({ "module": module.name }),
        }));
        let muted = cx.theme().muted_foreground;
        let row = |name: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_h_8()
                .child(div().w_20().flex_none().text_color(muted).child(name))
                .child(value)
        };
        let archived = task.archived_at.is_some();
        let archive_name = name.clone();
        Some(
            div()
                .id("panel")
                .test_support()
                .w_96()
                .flex_none()
                .h_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .border_l_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_color(muted).child(name.clone()))
                        .when(archived, |this| this.child(chip("Archived", color("gray"))))
                        .child(div().flex_1())
                        .child(
                            Button::new("archive")
                                .ghost()
                                .small()
                                .label(if archived { "Restore" } else { "Archive" })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let call = if archived {
                                        "restore_task"
                                    } else {
                                        "archive_task"
                                    };
                                    this.run(call, json!({ "id": archive_name }), window, cx);
                                })),
                        )
                        .child(
                            Button::new("close-panel")
                                .ghost()
                                .small()
                                .icon(IconName::Close)
                                .accessibility_label("Close")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.close_panel(window, cx);
                                    cx.notify();
                                })),
                        ),
                )
                .children(self.conflict(panel, cx))
                .child(Input::new(&panel.title).id("title").aria_label("Title"))
                .when(task.is_held(), |this| {
                    let tint = if task.agent_session == "blocked" {
                        "red"
                    } else {
                        "green"
                    };
                    let state = if task.agent_session == "blocked" {
                        "is stuck on this"
                    } else {
                        "is working on this"
                    };
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(dot(tint))
                            .child(format!("{} {state}", task.agent)),
                    )
                })
                .child(row(
                    "Lane",
                    self.menu("lane", &name, lane, lanes, cx).into_any_element(),
                ))
                .child(row("Priority", {
                    let choices = values("priority", &PRIORITIES, &task.priority);
                    self.menu(
                        "priority",
                        &name,
                        named(&PRIORITIES, &task.priority).0.into(),
                        choices,
                        cx,
                    )
                    .into_any_element()
                }))
                .child(row("Type", {
                    let choices = values("type", &KINDS, &task.kind);
                    self.menu(
                        "kind",
                        &name,
                        named(&KINDS, &task.kind).0.into(),
                        choices,
                        cx,
                    )
                    .into_any_element()
                }))
                .child(row(
                    "Due",
                    div()
                        .w_40()
                        .child(Input::new(&panel.due).id("due").small().aria_label("Due"))
                        .into_any_element(),
                ))
                .when(!label_choices.is_empty(), |this| {
                    let menu = self.menu("labels", &name, "Labels".into(), label_choices, cx);
                    this.child(row(
                        "Labels",
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .children(label_chips)
                            .child(menu)
                            .into_any_element(),
                    ))
                })
                .when(!modules.is_empty(), |this| {
                    let menu = self.menu("module", &name, module_name, module_choices, cx);
                    this.child(row("Module", menu.into_any_element()))
                })
                .child(Textarea::new(&panel.notes).aria_label("Notes")),
        )
    }
}
