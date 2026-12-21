//! The Rattleboard desktop app.

use std::path::{Path, PathBuf};

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use crate::desk::{Close, Desk, NewTask, Search};

mod desk;
mod draft;
mod lanes;
mod panel;
mod sidebar;
mod style;
#[cfg(test)]
mod tests;

/// `RATTLEBOARD_BIN`, or the installed one. An app launcher's PATH may not have `~/.local/bin`.
fn server() -> PathBuf {
    if let Some(program) = std::env::var_os("RATTLEBOARD_BIN") {
        return program.into();
    }
    let installed =
        std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/bin/rattleboard"));
    installed
        .filter(|path| path.exists())
        .unwrap_or_else(|| "rattleboard".into())
}

fn store() -> Result<Option<PathBuf>, String> {
    let mut args = std::env::args_os().skip(1);
    let store = match args.next() {
        None => return Ok(None),
        Some(flag) if flag == "--store" => args.next().map(PathBuf::from),
        Some(_) => None,
    };
    match (store, args.next()) {
        (Some(store), None) => Ok(Some(store)),
        _ => Err("Usage: rattleboard-desktop [--store PATH]".to_string()),
    }
}

fn main() {
    let store = match store() {
        Ok(store) => store,
        Err(usage) => {
            eprintln!("{usage}");
            std::process::exit(2);
        }
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            bind_keys(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                app_id: Some("rattleboard".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("Rattleboard".into()),
                    ..Default::default()
                }),
                window_min_size: Some(size(px(640.), px(400.))),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Desk::new(server(), store, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewTask, Some(desk::CONTEXT)),
        KeyBinding::new("ctrl-f", Search, Some(desk::CONTEXT)),
        KeyBinding::new("escape", Close, Some(desk::CONTEXT)),
    ]);
}
