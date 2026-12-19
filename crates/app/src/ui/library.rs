//! Albums, one album, and loose tracks.

use super::parts::*;
use super::{Page, QUEUE, Root, Size};
use amadeus_core::TrackId;
use gpui::{AnyElement, ClickEvent, Context, Hsla, Window, div, prelude::*, px, uniform_list};
use std::ops::Range;

const EDGE: f32 = 24.0;
const GAP: f32 = 20.0;
const SMALLEST: f32 = 164.0;
/// Title and artist under each cover.
const CAPTION: f32 = 62.0;

impl Root {
    pub(super) fn albums(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let player = self.player.read(cx);
        let count = player.library.albums.len();
        if count == 0 {
            let text = if player.scanning.is_some() { "Reading your music…" } else { "No albums here yet. Add a folder that has music in it." };
            return div().size_full().flex().items_center().justify_center().text_color(dim()).child(text).into_any_element();
        }
        let queue = if self.queue_open { f32::from(QUEUE) } else { 0.0 };
        let width = f32::from(window.viewport_size().width) - 2.0 * EDGE - queue;
        let across = (((width + GAP) / (SMALLEST + GAP)) as usize).max(1);
        let side = ((width - GAP * (across - 1) as f32) / across as f32).floor();
        uniform_list(
            "albums",
            count.div_ceil(across),
            cx.processor(move |this, rows: Range<usize>, _, cx| {
                rows.map(|row| {
                    let tiles: Vec<_> = (row * across..((row + 1) * across).min(count)).map(|i| this.album_tile(i, side, cx)).collect();
                    div().flex().gap(px(GAP)).px(px(EDGE)).h(px(side + CAPTION)).children(tiles)
                })
                .collect()
            }),
        )
        .track_scroll(&self.albums_scroll)
        .size_full()
        .pt_2()
        .into_any_element()
    }

    fn album_tile(&self, i: usize, side: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(album) = self.player.read(cx).library.albums.get(i).cloned() else { return div().into_any_element() };
        let first = album.tracks[0].1;
        let image = self.cover_of(first, Size::Tile, cx);
        let play = icon_button(
            ("play-album", i),
            "play",
            20.0,
            bright(),
            "Play album",
            cx.listener(move |this, _, _, cx| this.player.update(cx, |p, cx| p.play_album(i, 0, cx))),
        );
        div()
            .id(("album", i))
            .group("tile")
            .w(px(side))
            .flex_none()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.open(Page::Album(first), cx)))
            .child(
                div().relative().size(px(side)).child(cover(image, &album.title, px(side), 4.0)).child(
                    div()
                        .absolute()
                        .right(px(10.0))
                        .bottom(px(10.0))
                        .rounded_full()
                        .bg(wall().opacity(0.85))
                        .invisible()
                        .group_hover("tile", |s| s.visible())
                        .child(play),
                ),
            )
            .child(div().mt(px(8.0)).truncate().child(album.title.clone()))
            .child(div().truncate().text_size(px(13.0)).text_color(dim()).child(album.artist.clone()))
            .into_any_element()
    }

    pub(super) fn album(&self, track: TrackId, cx: &mut Context<Self>) -> AnyElement {
        let player = self.player.read(cx);
        let Some(i) = player.library.album_of(track) else {
            let text = "This album's files can't be found right now.";
            return div().size_full().flex().items_center().justify_center().text_color(dim()).child(text).into_any_element();
        };
        let album = player.library.albums[i].clone();
        let seconds = player.library.seconds(&album);
        let first = album.tracks[0].1;
        let image = self.cover_of(first, Size::Full, cx).or_else(|| self.cover_of(first, Size::Tile, cx));
        let tint = self.playing_tint(cx);

        let mut facts: Vec<String> = album.year.map(|y| y.to_string()).into_iter().collect();
        facts.push(match album.tracks.len() {
            1 => "1 track".into(),
            n => format!("{n} tracks"),
        });
        facts.push(minutes(seconds));

        let mut rows = Vec::new();
        let (discs, mut disc) = (album.discs(), 0);
        for (n, (d, t)) in album.tracks.iter().enumerate() {
            if discs > 1 && *d != disc {
                disc = *d;
                rows.push(div().pt_5().pb_2().px_3().text_color(dim()).child(format!("Disc {d}")).into_any_element());
            }
            let play = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| this.player.update(cx, |p, cx| p.play_album(i, n, cx)));
            rows.push(self.track_row(*t, &album.artist, tint, play, cx));
        }

        let play_all = div()
            .id("play-all")
            .mt_4()
            .flex()
            .w(px(104.0))
            .h(px(40.0))
            .items_center()
            .justify_center()
            .gap_2()
            .rounded_full()
            .bg(bright())
            .text_color(wall())
            .cursor_pointer()
            .hover(|s| s.bg(wash(0.85)))
            .on_click(cx.listener(move |this, _, _, cx| this.player.update(cx, |p, cx| p.play_album(i, 0, cx))))
            .child(icon("play", 16.0, wall()))
            .child("Play");
        let about = div()
            .flex_1()
            .min_w_0()
            .child(div().text_size(px(34.0)).line_height(px(48.0)).line_clamp(3).child(album.title.clone()))
            .child(div().mt_1().text_size(px(18.0)).truncate().child(album.artist.clone()))
            .child(div().mt_2().flex().gap_4().text_color(dim()).children(facts))
            .child(play_all);
        let top = div().flex().gap(px(28.0)).items_end().mb(px(24.0)).child(cover(image, &album.title, px(240.0), 4.0)).child(about);
        div()
            .id("album-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.album_scroll)
            .child(div().px(px(32.0)).pt_4().pb_8().max_w(px(1080.0)).mx_auto().child(top).children(rows))
            .into_any_element()
    }

    pub(super) fn loose(&self, cx: &mut Context<Self>) -> AnyElement {
        let tracks = self.player.read(cx).library.loose.clone();
        uniform_list(
            "loose",
            tracks.len(),
            cx.processor(move |this, range: Range<usize>, _, cx| {
                let tint = this.playing_tint(cx);
                range
                    .filter_map(|n| {
                        let all = tracks.clone();
                        let play = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                            this.player.update(cx, |p, cx| p.play(all.clone(), n, "Loose tracks".into(), false, cx))
                        });
                        Some(div().px(px(EDGE)).child(this.track_row(*tracks.get(n)?, "", tint, play, cx)))
                    })
                    .collect()
            }),
        )
        .size_full()
        .into_any_element()
    }

    /// `known_artist` is already on the page, so the row only names a different one.
    fn track_row(
        &self,
        track: TrackId,
        known_artist: &str,
        tint: Hsla,
        play: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let player = self.player.read(cx);
        let Some(t) = player.library.tracks.get(&track).cloned() else { return div().into_any_element() };
        let current = player.queue.current() == Some(track);
        let artist = if t.tags.artist == known_artist { "" } else { &t.tags.artist };
        let byline = match (artist, t.tags.guests.as_str()) {
            (a, "") => a.to_owned(),
            ("", g) => format!("feat. {g}"),
            (a, g) => format!("{a} feat. {g}"),
        };
        let number = t.tags.no.filter(|_| !known_artist.is_empty()).map(|n| n.to_string()).unwrap_or_default();
        let id = track as usize;
        let (next, add) = (self.player.clone(), self.player.clone());
        let names = div()
            .flex_1()
            .min_w_0()
            .flex()
            .gap_3()
            .child(div().truncate().when(current, |d| d.text_color(tint)).child(t.tags.title.clone()))
            .child(div().flex_none().max_w(px(280.0)).truncate().text_color(dim()).child(byline));
        let actions = div()
            .flex()
            .flex_none()
            .invisible()
            .group_hover("row", |s| s.visible())
            .child(icon_button(("next", id), "play-next", 18.0, dim(), "Play next", move |_, _, cx| {
                next.update(cx, |p, cx| p.change_queue(|q| q.play_next(track), cx))
            }))
            .child(icon_button(("add", id), "add", 18.0, dim(), "Add to queue", move |_, _, cx| {
                add.update(cx, |p, cx| p.change_queue(|q| q.add(track), cx))
            }));
        div()
            .id(("track", id))
            .group("row")
            .flex()
            .items_center()
            .gap_3()
            .h(px(44.0))
            .px_3()
            .rounded(px(4.0))
            .cursor_pointer()
            .hover(|s| s.bg(wash(0.06)))
            .on_click(play)
            .child(div().w(px(28.0)).flex_none().text_color(dim()).map(|d| if current { d.child(icon("volume", 16.0, tint)) } else { d.child(number) }))
            .child(names)
            .child(actions)
            .child(div().w(px(52.0)).flex_none().text_right().text_color(dim()).child(time(t.tags.seconds)))
            .into_any_element()
    }
}
