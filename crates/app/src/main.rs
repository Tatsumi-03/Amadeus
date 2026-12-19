#![windows_subsystem = "windows"]

mod covers;
mod player;
mod ui;

use gpui::{App, AppContext, AssetSource, Bounds, SharedString, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use std::borrow::Cow;
use std::path::PathBuf;

struct Icons;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        impl AssetSource for Icons {
            fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
                Ok(match path {
                    $($name => Some(Cow::Borrowed(include_bytes!(concat!("icons/", $name, ".svg")).as_slice())),)*
                    _ => None,
                })
            }
            fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
                Ok(vec![$($name.into()),*])
            }
        }
    };
}
icons!(
    "play", "pause", "next", "previous", "shuffle", "repeat", "repeat-one", "queue", "volume", "back", "down", "play-next", "add", "min", "max",
    "restore", "close",
);

/// Where the library lives. `AMADEUS_DATA` points somewhere else for trying things out.
fn data_dir() -> PathBuf {
    std::env::var_os("AMADEUS_DATA").map(PathBuf::from).unwrap_or_else(|| {
        let base = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
        PathBuf::from(base).join("Amadeus")
    })
}

fn main() {
    gpui_platform::application().with_assets(Icons).run(|cx: &mut App| {
        ui::bind_keys(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1240.0), px(780.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(720.0), px(520.0))),
            titlebar: Some(TitlebarOptions { title: Some("Amadeus".into()), appears_transparent: true, ..Default::default() }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| cx.new(|cx| ui::Root::new(data_dir(), window, cx))).detach_and_log_err(cx);
        cx.activate(true);
    });
}
