//! The board, and the list of what a search found.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, IconName, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use rattleboard_client::{Lane, Task};

use crate::desk::{Desk, Found};
use crate::style::{KINDS, PRIORITIES, chip, color, dot, named};

/// How many tasks a lane shows before someone asks for more.
const FIRST: usize = 100;

/// A task on its way to another place, and what is drawn under the pointer.
#[derive(Clone)]
struct Dragged {
    id: String,
    title: SharedString,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_56()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().primary)
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .text_sm()
            .opacity(0.9)
            .child(self.title.clone())
    }
}

impl Desk {
    pub fn lanes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = |text: &'static str| {
            div()
                .p_6()
                .text_color(cx.theme().muted_foreground)
                .child(text)
        };
        let Some(project_id) = &self.project_id else {
            return match self.is_loaded {
                true => {
                    hint("There are no projects yet. Type a name under “New project” to start one.")
                }
                false => hint(""),
            }
            .into_any_element();
        };
        let lanes: Vec<_> = self
            .board
            .lanes_of(project_id)
            .into_iter()
            .cloned()
            .collect();
        div()
            .id("lanes")
            .size_full()
            .overflow_x_scroll()
            .flex()
            .gap_3()
            .p_4()
            .children(lanes.iter().map(|lane| self.lane(lane, cx)))
            .into_any_element()
    }

    fn lane(&self, lane: &Lane, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tasks = self.board.tasks_in(&lane.id);
        let shown = self.shown.get(&lane.id).copied().unwrap_or(FIRST);
        let cards: Vec<_> = tasks
            .iter()
            .take(shown)
            .map(|task| self.card(task, true, cx).into_any_element())
            .collect();
        let left = tasks.len().saturating_sub(shown);
        let theme = cx.theme();
        let (muted, over) = (theme.muted_foreground, theme.primary);
        let (add_lane, more_id, drop_id) = (lane.clone(), lane.id.clone(), lane.id.clone());
        div()
            .id(SharedString::from(format!("lane-{}", lane.name)))
            .test_support()
            .w_72()
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .rounded_lg()
            .border_1()
            .border_color(transparent_black())
            .bg(theme.secondary.opacity(0.4))
            .drag_over::<Dragged>(move |style, _, _, _| style.border_color(over))
            .on_drop(cx.listener(move |this, dragged: &Dragged, window, cx| {
                this.drop_task(&dragged.id, &drop_id, None, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .pl_3()
                    .pr_1()
                    .h_10()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(lane.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(muted)
                            .child(tasks.len().to_string()),
                    )
                    .child(
                        Button::new(SharedString::from(format!("add-{}", lane.name)))
                            .ghost()
                            .small()
                            .icon(IconName::Plus)
                            .accessibility_label(format!("New task in {}", lane.name))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_new_task(Some(&add_lane), window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("cards-{}", lane.id)))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_2()
                    .pb_2()
                    .children(cards)
                    .when(left > 0, |this| {
                        this.child(
                            Button::new("more")
                                .ghost()
                                .small()
                                .label(format!("Show more ({left} left)"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shown.insert(more_id.clone(), shown + FIRST);
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }

    /// A task on the board, or in the list of a search, where it can't be moved.
    fn card(
        &self,
        task: &Task,
        on_board: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let is_open = self
            .panel
            .as_ref()
            .is_some_and(|panel| panel.task_id == task.id);
        let is_blocked = self.board.blocked.contains(&task.id);
        let (over, hover) = (theme.primary, theme.accent);
        let name = self.board.name_of(task);
        let labels = self
            .board
            .labels
            .iter()
            .filter(|label| task.label_ids.contains(&label.id));
        let labels = labels.map(|label| chip(label.name.clone(), color(&label.color)));
        let (priority, tint) = named(&PRIORITIES, &task.priority);
        let (kind, kind_tint) = named(&KINDS, &task.kind);
        let held = task.is_held().then(|| {
            let is_stuck = task.agent_session == "blocked";
            let text = if is_stuck {
                format!("{} is stuck", task.agent)
            } else {
                task.agent.clone()
            };
            chip(text, color(if is_stuck { "red" } else { "green" }))
        });
        let kind = (task.kind != "task").then(|| chip(kind, color(kind_tint)));
        let blocked = is_blocked.then(|| chip("Blocked", color("red")));
        let chips: Vec<_> = kind
            .into_iter()
            .chain(labels)
            .chain(blocked)
            .chain(held)
            .collect();
        let clicked = task.clone();
        let dragged = Dragged {
            id: task.id.clone(),
            title: task.title.clone().into(),
        };
        let (before, lane_id) = (task.id.clone(), task.lane_id.clone());
        div()
            .id(SharedString::from(format!("card-{name}")))
            .test_support()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(if is_open { theme.primary } else { theme.border })
            .bg(theme.background)
            .cursor_pointer()
            .hover(|this| this.bg(hover))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(name)
                    .when(task.priority != "none", |this| {
                        this.child(dot(tint)).child(priority)
                    })
                    .child(div().flex_1())
                    .children(task.due_date.clone()),
            )
            .child(div().child(task.title.clone()))
            .when(!chips.is_empty(), |this| {
                this.child(div().flex().flex_wrap().gap_1().children(chips))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.open_found(&clicked, window, cx)))
            .when(on_board, |this| {
                this.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                    .drag_over::<Dragged>(move |style, _, _, _| style.border_color(over))
                    .on_drop(cx.listener(move |this, dragged: &Dragged, window, cx| {
                        cx.stop_propagation();
                        this.drop_task(&dragged.id, &lane_id, Some(&before), window, cx);
                    }))
            })
    }

    pub fn results(&self, found: &Found, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tasks: Vec<_> = found
            .tasks
            .iter()
            .filter_map(|name| self.board.task_named(name))
            .collect();
        let muted = cx.theme().muted_foreground;
        let cards: Vec<_> = tasks
            .iter()
            .map(|task| self.card(task, false, cx).into_any_element())
            .collect();
        div()
            .id("results")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .when(cards.is_empty(), |this| {
                this.child(div().text_color(muted).child("Nothing found."))
            })
            .children(cards)
    }
}
