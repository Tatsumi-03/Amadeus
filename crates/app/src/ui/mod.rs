//! The window: which view is showing, and what the keys and the title bar do.

mod library;
mod parts;
mod playing;

use crate::covers::{Cover, Covers, Size, plain_tint};
use crate::player::Player;
use amadeus_core::TrackId;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Hsla, KeyBinding, MouseButton, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Pixels, Render,
    ScrollHandle, UniformListScrollHandle, Window, WindowControlArea, actions, div, prelude::*, px,
};
use parts::*;
use std::path::PathBuf;

actions!(amadeus, [PlayPause, NextTrack, PreviousTrack, Back, ToggleQueue, ToggleNowPlaying, Louder, Quieter]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("space", PlayPause, None),
        KeyBinding::new("ctrl-right", NextTrack, None),
        KeyBinding::new("ctrl-left", PreviousTrack, None),
        KeyBinding::new("ctrl-up", Louder, None),
        KeyBinding::new("ctrl-down", Quieter, None),
        KeyBinding::new("escape", Back, None),
        KeyBinding::new("alt-left", Back, None),
        KeyBinding::new("ctrl-q", ToggleQueue, None),
        KeyBinding::new("ctrl-n", ToggleNowPlaying, None),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Albums,
    /// Named by one of its tracks, because album positions shift when the library is read again.
    Album(TrackId),
    Loose,
}

pub struct Root {
    player: Entity<Player>,
    covers: Entity<Covers>,
    focus: FocusHandle,
    page: Page,
    queue_open: bool,
    now_playing: bool,
    sliding: Option<(Slide, f32)>,
    position: Slider,
    volume: Slider,
    albums_scroll: UniformListScrollHandle,
    album_scroll: ScrollHandle,
}

pub const TITLE_BAR: Pixels = px(40.0);
pub const PLAYER_BAR: Pixels = px(88.0);
pub const QUEUE: Pixels = px(340.0);

impl Root {
    pub fn new(data: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let covers = cx.new(|_| Covers::new(data.join("covers")));
        let player = cx.new(|cx| Player::new(data, cx).expect("open the library database"));
        cx.observe(&player, |_, _, cx| cx.notify()).detach();
        cx.observe(&covers, |_, _, cx| cx.notify()).detach();
        // The window is already gone by the time the app quits, so this holds the player itself.
        let last = player.clone();
        App::on_app_quit(cx, move |cx| {
            last.update(cx, |p, _| p.closing());
            async {}
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            player,
            covers,
            focus,
            page: Page::Albums,
            queue_open: false,
            now_playing: false,
            sliding: None,
            position: Slider::default(),
            volume: Slider::default(),
            albums_scroll: UniformListScrollHandle::new(),
            album_scroll: ScrollHandle::new(),
        }
    }

    /// The cover for a track, which is its album's when it has one.
    fn cover_of(&self, track: TrackId, size: Size, cx: &mut Context<Self>) -> Option<Cover> {
        let library = &self.player.read(cx).library;
        let tracks: Vec<TrackId> = match library.album_of(track) {
            Some(a) => library.albums[a].tracks.iter().take(3).map(|t| t.1).collect(),
            None => vec![track],
        };
        let files: Vec<PathBuf> = tracks.iter().filter_map(|t| library.tracks.get(t)).map(|t| t.path.clone()).collect();
        let id = *tracks.first()?;
        self.covers.update(cx, |c, cx| c.get(id, size, || files, cx))
    }

    fn playing_tint(&self, cx: &mut Context<Self>) -> Hsla {
        let current = self.player.read(cx).queue.current();
        current.and_then(|t| self.cover_of(t, Size::Tile, cx)).map_or_else(plain_tint, |c| c.tint)
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: true, prompt: Some("Choose music folder".into()) });
        let player = self.player.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(folders))) = answer.await {
                player.update(cx, |p, cx| p.add_folders(folders, cx));
            }
        })
        .detach();
    }

    fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        if matches!(page, Page::Album(_)) {
            self.album_scroll = ScrollHandle::new();
        }
        self.page = page;
        self.now_playing = false;
        cx.notify();
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if self.now_playing {
            self.now_playing = false;
        } else if matches!(self.page, Page::Album(_)) {
            self.page = Page::Albums;
        }
        cx.notify();
    }

    fn slide_to(&mut self, which: Slide, x: Pixels, cx: &mut Context<Self>) {
        let value = match which {
            Slide::Position => self.position.at(x),
            Slide::Volume => self.volume.at(x),
        };
        self.sliding = Some((which, value));
        if which == Slide::Volume {
            self.player.update(cx, |p, cx| p.set_volume(value, cx));
        }
        cx.notify();
    }

    fn stop_sliding(&mut self, cx: &mut Context<Self>) {
        if let Some((Slide::Position, value)) = self.sliding.take() {
            self.player.update(cx, |p, cx| p.seek(value as f64 * p.length(), cx));
        }
        cx.notify();
    }

    fn louder(&mut self, by: f32, cx: &mut Context<Self>) {
        self.player.update(cx, |p, cx| p.set_volume(p.volume + by, cx));
    }

    fn tab(&self, name: &'static str, page: Page, on: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .id(name)
            .px_3()
            .h_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .text_color(if on { bright() } else { dim() })
            .hover(|s| s.text_color(bright()))
            .on_click(cx.listener(move |this, _, _, cx| this.open(page, cx)))
            .child(name)
    }

    fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let player = self.player.read(cx);
        let scanning = player.scanning.filter(|s| s.1 > 0).map(|(done, total)| format!("Reading your music: {done} of {total}"));
        let has_folders = player.has_folders();
        let has_loose = !player.library.loose.is_empty();
        let in_library = !self.now_playing && has_folders;
        let in_album = in_library && matches!(self.page, Page::Album(_));
        let caption = |name: &'static str, area: WindowControlArea, hover: Hsla| {
            div()
                .id(name)
                .w(px(46.0))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .window_control_area(area)
                .hover(move |s| s.bg(hover))
                .child(icon(name, 18.0, bright()))
        };
        let left = div()
            .flex()
            .items_center()
            .h_full()
            .pl(px(14.0))
            .when(self.now_playing, |d| {
                d.child(icon_button("close-now-playing", "down", 20.0, bright(), "Back to your library", cx.listener(|this, _, _, cx| this.back(cx))))
            })
            .when(in_album, |d| d.child(icon_button("back", "back", 18.0, bright(), "Back to albums", cx.listener(|this, _, _, cx| this.back(cx)))))
            .when(in_library, |d| d.child(self.tab("Albums", Page::Albums, self.page != Page::Loose, cx)))
            .when(in_library && has_loose, |d| d.child(self.tab("Loose tracks", Page::Loose, self.page == Page::Loose, cx)));
        let drag = div()
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_end()
            .px_4()
            .text_size(px(12.0))
            .text_color(dim())
            .window_control_area(WindowControlArea::Drag)
            .children(scanning.filter(|_| in_library));
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(TITLE_BAR)
            .flex()
            .items_center()
            .text_size(px(14.0))
            .child(left)
            .child(drag)
            .when(in_library, |d| {
                d.child(
                    div()
                        .id("add-folder")
                        .px_3()
                        .text_size(px(12.0))
                        .text_color(dim())
                        .cursor_pointer()
                        .hover(|s| s.text_color(bright()))
                        .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx)))
                        .child("Add folder"),
                )
            })
            .child(caption("min", WindowControlArea::Min, wash(0.1)))
            .child(caption(if window.is_maximized() { "restore" } else { "max" }, WindowControlArea::Max, wash(0.1)))
            .child(caption("close", WindowControlArea::Close, gpui::rgb(0xc42b1c).into()))
    }

    fn welcome(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_size(px(26.0)).child("Where is your music?"))
            .child(div().text_color(dim()).child("Amadeus reads your files and never changes them."))
            .child(
                div()
                    .id("choose")
                    .mt_2()
                    .px_5()
                    .py(px(10.0))
                    .rounded(px(6.0))
                    .bg(bright())
                    .text_color(wall())
                    .cursor_pointer()
                    .hover(|s| s.bg(wash(0.85)))
                    .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx)))
                    .child("Choose folder"),
            )
            .into_any_element()
    }

    fn message(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let text = self.player.read(cx).message.clone()?;
        let player = self.player.clone();
        Some(
            div()
                .id("message")
                .absolute()
                .bottom(PLAYER_BAR + px(16.0))
                .left(px(24.0))
                .max_w(px(460.0))
                .px_4()
                .py_3()
                .rounded(px(6.0))
                .bg(gpui::rgb(0x3a3a3a))
                .shadow_lg()
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    player.update(cx, |p, cx| {
                        p.message = None;
                        cx.notify();
                    })
                })
                .child(text),
        )
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let player = self.player.read(cx);
        let (has_folders, has_current) = (player.has_folders(), player.queue.current().is_some());
        if !has_current {
            self.now_playing = false;
        }
        let content = if self.now_playing {
            self.now_playing_view(window, cx)
        } else {
            let page = match self.page {
                _ if !has_folders => self.welcome(cx),
                Page::Albums => self.albums(window, cx),
                Page::Album(track) => self.album(track, cx),
                Page::Loose => self.loose(cx),
            };
            let queue = self.queue_open.then(|| self.queue_panel(false, cx));
            let bar = has_folders.then(|| self.player_bar(cx));
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(div().flex_1().min_h_0().pt(TITLE_BAR).flex().child(div().flex_1().min_w_0().h_full().child(page)).children(queue))
                .children(bar)
                .into_any_element()
        };
        div()
            .id("root")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &PlayPause, _, cx| this.player.update(cx, |p, cx| p.toggle(cx))))
            .on_action(cx.listener(|this, _: &NextTrack, _, cx| this.player.update(cx, |p, cx| p.skip(cx))))
            .on_action(cx.listener(|this, _: &PreviousTrack, _, cx| this.player.update(cx, |p, cx| p.previous(cx))))
            .on_action(cx.listener(|this, _: &Louder, _, cx| this.louder(0.05, cx)))
            .on_action(cx.listener(|this, _: &Quieter, _, cx| this.louder(-0.05, cx)))
            .on_action(cx.listener(|this, _: &Back, _, cx| this.back(cx)))
            .on_action(cx.listener(|this, _: &ToggleQueue, _, cx| {
                this.queue_open = !this.queue_open;
                cx.notify()
            }))
            .on_action(cx.listener(|this, _: &ToggleNowPlaying, _, cx| {
                this.now_playing = !this.now_playing;
                cx.notify()
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let Some((which, _)) = this.sliding else { return };
                if e.pressed_button == Some(MouseButton::Left) {
                    this.slide_to(which, e.position.x, cx);
                } else {
                    this.stop_sliding(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.sliding.is_some() {
                        this.stop_sliding(cx);
                    }
                }),
            )
            .size_full()
            .relative()
            .bg(wall())
            .text_color(bright())
            .text_size(px(14.0))
            .font_family("Segoe UI")
            .child(content)
            .children(self.message(cx))
            .child(self.title_bar(window, cx))
    }
}
