//! Colours and words for the board's values.

use gpui_kit::*;

/// The board's colour names, as OpenBoard uses them.
pub fn color(name: &str) -> Hsla {
    let hex = match name {
        "indigo" => 0x6366f1,
        "blue" => 0x3b82f6,
        "teal" => 0x14b8a6,
        "green" => 0x22c55e,
        "yellow" => 0xeab308,
        "orange" => 0xf97316,
        "red" => 0xef4444,
        "pink" => 0xec4899,
        "purple" => 0xa855f7,
        _ => 0x6b7280,
    };
    rgb(hex).into()
}

pub fn dot(name: &str) -> Div {
    div().size_2().flex_none().rounded_full().bg(color(name))
}

/// A small tinted label.
pub fn chip(text: impl Into<SharedString>, tint: Hsla) -> Div {
    div()
        .px_1p5()
        .rounded_sm()
        .bg(tint.opacity(0.18))
        .text_color(tint)
        .text_xs()
        .whitespace_nowrap()
        .child(text.into())
}

pub const PRIORITIES: [(&str, &str, &str); 5] = [
    ("urgent", "Urgent", "red"),
    ("high", "High", "orange"),
    ("medium", "Medium", "yellow"),
    ("low", "Low", "blue"),
    ("none", "No priority", "gray"),
];

pub const KINDS: [(&str, &str, &str); 4] = [
    ("task", "Task", "gray"),
    ("bug", "Bug", "red"),
    ("feature", "Feature", "purple"),
    ("improvement", "Improvement", "teal"),
];

/// The word and the colour for a value of `PRIORITIES` or `KINDS`.
pub fn named(
    values: &[(&str, &'static str, &'static str)],
    value: &str,
) -> (&'static str, &'static str) {
    values
        .iter()
        .find(|entry| entry.0 == value)
        .map_or(("?", "gray"), |entry| (entry.1, entry.2))
}
