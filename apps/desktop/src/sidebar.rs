use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::desk::Desk;
use crate::style::dot;

impl Desk {
    pub fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (chosen_background, hover) = (theme.sidebar_accent, theme.sidebar_accent.opacity(0.5));
        let muted = theme.muted_foreground;
        let projects: Vec<_> = self
            .board
            .active_projects()
            .into_iter()
            .map(|project| {
                let id = project.id.clone();
                let is_chosen = self.project_id.as_ref() == Some(&project.id);
                div()
                    .id(SharedString::from(format!("project-{}", project.key)))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .h_8()
                    .rounded_md()
                    .cursor_pointer()
                    .when(is_chosen, |this| this.bg(chosen_background))
                    .when(!is_chosen, |this| this.hover(|this| this.bg(hover)))
                    .child(dot(&project.color))
                    .child(div().flex_1().truncate().child(project.name.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(self.board.open_count(&project.id).to_string()),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.choose_project(id.clone(), window, cx)
                    }))
            })
            .collect();
        let theme = cx.theme();
        div()
            .w_56()
            .flex_none()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(
                div()
                    .px_4()
                    .pt_4()
                    .pb_2()
                    .text_xs()
                    .text_color(muted)
                    .child("Projects"),
            )
            .child(
                div()
                    .id("projects")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_2()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(projects),
            )
            .child(
                div()
                    .p_2()
                    .child(Input::new(&self.new_project).id("new-project").small()),
            )
    }
}
