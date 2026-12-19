//! The bar at the bottom, the full-window now-playing view, and the queue.

use super::parts::*;
use super::{PLAYER_BAR, QUEUE, Root, Size, TITLE_BAR};
use amadeus_core::TrackId;
use amadeus_core::queue::Repeat;
use gpui::{AnyElement, Context, Window, div, img, prelude::*, px};

/// Enough to see what's coming without building thousands of rows.
const SHOWN: usize = 100;

impl Root {
    fn title_and_artist(&self, track: TrackId, cx: &Context<Self>) -> (String, String) {
        self.player.read(cx).library.tracks.get(&track).map_or_else(Default::default, |t| {
            let by = if t.tags.guests.is_empty() { t.tags.artist.clone() } else { format!("{} feat. {}", t.tags.artist, t.tags.guests) };
            (t.tags.title.clone(), by)
        })
    }

    fn transport(&self, big: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tint = self.playing_tint(cx);
        let player = self.player.read(cx);
        let (playing, shuffle, repeat) = (player.status.playing, player.queue.shuffle(), player.queue.repeat);
        let (repeat_icon, repeat_name) = match repeat {
            Repeat::Off => ("repeat", "Repeat is off"),
            Repeat::Lineup => ("repeat", "Repeating everything"),
            Repeat::Track => ("repeat-one", "Repeating this track"),
        };
        let toggle_shuffle = cx.listener(|this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.player.update(cx, |p, cx| p.change_queue(|q| q.set_shuffle(!q.shuffle()), cx))
        });
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .child(icon_button(
                "shuffle",
                "shuffle",
                18.0,
                if shuffle { tint } else { dim() },
                if shuffle { "Shuffle is on" } else { "Shuffle is off" },
                toggle_shuffle,
            ))
            .child(icon_button(
                "previous",
                "previous",
                18.0,
                bright(),
                "Previous",
                cx.listener(|this, _, _, cx| this.player.update(cx, |p, cx| p.previous(cx))),
            ))
            .child(
                icon_button(
                    "play",
                    if playing { "pause" } else { "play" },
                    big,
                    wall(),
                    if playing { "Pause" } else { "Play" },
                    cx.listener(|this, _, _, cx| this.player.update(cx, |p, cx| p.toggle(cx))),
                )
                .bg(bright())
                .hover(|s| s.bg(wash(0.85))),
            )
            .child(icon_button(
                "next",
                "next",
                18.0,
                bright(),
                "Next",
                cx.listener(|this, _, _, cx| this.player.update(cx, |p, cx| p.skip(cx))),
            ))
            .child(icon_button(
                "repeat",
                repeat_icon,
                18.0,
                if repeat == Repeat::Off { dim() } else { tint },
                repeat_name,
                cx.listener(|this, _, _, cx| this.player.update(cx, |p, cx| p.cycle_repeat(cx))),
            ))
    }

    fn progress(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tint = self.playing_tint(cx);
        let player = self.player.read(cx);
        let length = player.length();
        let fraction = match self.sliding {
            Some((Slide::Position, v)) => v,
            _ if length > 0.0 => (player.position() / length) as f32,
            _ => 0.0,
        };
        let clock = |s: f64| div().min_w(px(32.0)).flex_none().text_size(px(12.0)).text_color(wash(0.65)).child(time(s));
        div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .child(clock(fraction as f64 * length))
            .child(self.position.render(Slide::Position, fraction, tint, cx))
            .child(clock(length).text_right())
    }

    fn volume_control(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let volume = self.player.read(cx).volume;
        div().flex().items_center().gap_2().w(px(130.0)).child(icon("volume", 18.0, dim())).child(self.volume.render(Slide::Volume, volume, bright(), cx))
    }

    fn queue_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let color = if self.queue_open { self.playing_tint(cx) } else { dim() };
        let toggle = cx.listener(|this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.queue_open = !this.queue_open;
            cx.notify()
        });
        icon_button("queue", "queue", 18.0, color, "Queue", toggle)
    }

    pub(super) fn player_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.player.read(cx).queue.current();
        let bar = div().flex().items_center().gap_5().h(PLAYER_BAR).flex_none().px_4().bg(raised());
        let right = div().flex().flex_none().items_center().gap_2().child(self.queue_button(cx)).child(self.volume_control(cx));
        let Some(track) = current else {
            return bar.child(div().flex_1().text_color(dim()).child("Nothing is playing")).child(right).into_any_element();
        };
        let image = self.cover_of(track, Size::Tile, cx);
        let (title, artist) = self.title_and_artist(track, cx);
        let playing = div()
            .id("open-now-playing")
            .flex()
            .items_center()
            .gap_3()
            .w(px(270.0))
            .flex_none()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.now_playing = true;
                cx.notify()
            }))
            .child(cover(image, &title, px(60.0), 4.0))
            .child(
                div().min_w_0().flex_1().child(div().truncate().child(title)).child(div().truncate().text_size(px(13.0)).text_color(dim()).child(artist)),
            );
        let controls = div().flex_1().min_w_0().flex().flex_col().items_center().child(self.transport(18.0, cx)).child(self.progress(cx));
        bar.child(playing).child(controls).child(right).into_any_element()
    }

    pub(super) fn now_playing_view(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(track) = self.player.read(cx).queue.current() else { return div().into_any_element() };
        let backdrop = self.cover_of(track, Size::Backdrop, cx);
        let image = self.cover_of(track, Size::Full, cx).or_else(|| self.cover_of(track, Size::Tile, cx));
        let (title, artist) = self.title_and_artist(track, cx);
        let library = &self.player.read(cx).library;
        let album = library.album_of(track).map(|a| library.albums[a].title.clone()).unwrap_or_default();
        let room = window.viewport_size();
        let width = room.width - if self.queue_open { QUEUE } else { px(0.0) } - px(96.0);
        // Everything under the cover needs about 250 pixels.
        let side = (room.height - TITLE_BAR - px(250.0)).min(width).max(px(160.0)).floor();
        let below_width = side.max(px(520.0)).min(width);
        let names = div()
            .mt_1()
            .flex()
            .gap_4()
            .text_size(px(16.0))
            .text_color(wash(0.72))
            .child(div().truncate().child(artist))
            .child(div().truncate().text_color(wash(0.5)).child(album));
        let buttons = div()
            .mt_2()
            .flex()
            .items_center()
            .child(div().flex_1().flex().child(self.queue_button(cx)))
            .child(self.transport(24.0, cx))
            .child(div().flex_1().flex().justify_end().when(below_width >= px(520.0), |d| d.child(self.volume_control(cx))));
        let below = div()
            .w(below_width)
            .mt(px(20.0))
            .child(div().text_size(px(26.0)).line_height(px(32.0)).truncate().child(title.clone()))
            .child(names)
            .child(div().mt_3().child(self.progress(cx)))
            .child(buttons);
        let main = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .pt(TITLE_BAR)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(div().rounded(px(6.0)).shadow_lg().child(cover(image, &title, side, 6.0)))
            .child(below);
        let queue = self.queue_open.then(|| self.queue_panel(true, cx));
        div()
            .relative()
            .size_full()
            .children(backdrop.map(|b| img(b.image).absolute().inset_0().size_full().object_fit(gpui::ObjectFit::Cover)))
            .child(div().relative().size_full().flex().child(main).children(queue))
            .into_any_element()
    }

    pub(super) fn queue_panel(&self, over_cover: bool, cx: &mut Context<Self>) -> AnyElement {
        let queue = &self.player.read(cx).queue;
        let picks: Vec<_> = queue.picks().take(SHOWN).collect();
        let rest: Vec<_> = queue.rest().iter().take(SHOWN).copied().collect();
        let more = queue.rest().len() - rest.len();
        let name = queue.lineup_name.clone();
        let (has_picks, has_rest) = (!picks.is_empty(), !rest.is_empty());
        let pick_rows: Vec<_> = picks.into_iter().enumerate().map(|(i, t)| self.queue_row(true, i, t, cx)).collect();
        let rest_rows: Vec<_> = rest.into_iter().enumerate().map(|(i, t)| self.queue_row(false, i, t, cx)).collect();
        let clear = div()
            .id("clear")
            .text_size(px(13.0))
            .text_color(dim())
            .cursor_pointer()
            .hover(|s| s.text_color(bright()))
            .on_click(cx.listener(|this, _, _, cx| this.player.update(cx, |p, cx| p.change_queue(|q| q.clear_picks(), cx))))
            .child("Clear");
        let list = div()
            .id("queue-list")
            .size_full()
            .overflow_y_scroll()
            .px_3()
            .pb_4()
            .when(!has_picks && !has_rest, |d| {
                d.child(div().p_3().text_color(dim()).child("Nothing is queued. Point at a track and choose Add to queue."))
            })
            .when(has_picks, |d| {
                d.child(div().flex().items_center().px_2().pt_3().pb_1().child(div().flex_1().child("Your picks")).child(clear)).children(pick_rows)
            })
            .when(has_rest, |d| d.child(div().px_2().pt_4().pb_1().truncate().child(format!("Next from {name}"))).children(rest_rows))
            .when(more > 0, |d| d.child(div().px_2().pt_2().text_color(dim()).child(format!("and {more} more"))));
        div()
            .w(QUEUE)
            .flex_none()
            .h_full()
            .map(|d| if over_cover { d.pt(TITLE_BAR).bg(gpui::black().opacity(0.28)) } else { d.bg(wash(0.03)) })
            .child(list)
            .into_any_element()
    }

    fn queue_row(&self, pick: bool, i: usize, track: TrackId, cx: &mut Context<Self>) -> AnyElement {
        let image = self.cover_of(track, Size::Tile, cx);
        let (title, artist) = self.title_and_artist(track, cx);
        div()
            .id((if pick { "pick" } else { "rest" }, i))
            .flex()
            .items_center()
            .gap_3()
            .h(px(52.0))
            .px_2()
            .rounded(px(4.0))
            .cursor_pointer()
            .hover(|s| s.bg(wash(0.08)))
            .on_click(cx.listener(move |this, _, _, cx| this.player.update(cx, |p, cx| p.jump(pick, i, cx))))
            .child(cover(image, &title, px(38.0), 3.0))
            .child(
                div().flex_1().min_w_0().child(div().truncate().child(title)).child(div().truncate().text_size(px(12.0)).text_color(dim()).child(artist)),
            )
            .into_any_element()
    }
}
