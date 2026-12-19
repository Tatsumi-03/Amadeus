//! Small pieces shared by the views.

use super::Root;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Div, ElementId, Hsla, MouseButton, MouseDownEvent, Pixels, Render, SharedString, Stateful, Window, canvas, div,
    hsla, img, prelude::*, px, relative, rgb, svg,
};
use std::cell::Cell;
use std::rc::Rc;

pub fn wall() -> Hsla {
    rgb(0x1f1f1f).into()
}
pub fn raised() -> Hsla {
    rgb(0x2a2a2a).into()
}
pub fn bright() -> Hsla {
    rgb(0xf2f2f2).into()
}
pub fn dim() -> Hsla {
    rgb(0xa8a8a8).into()
}
pub fn wash(strength: f32) -> Hsla {
    hsla(0.0, 0.0, 1.0, strength)
}

pub fn time(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

pub fn minutes(seconds: f64) -> String {
    let m = (seconds / 60.0).round() as u64;
    if m >= 60 { format!("{} hr {} min", m / 60, m % 60) } else { format!("{m} min") }
}

struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().bg(rgb(0x3a3a3a)).text_color(bright()).text_size(px(12.0)).px_2().py_1().rounded(px(4.0)).child(self.0.clone())
    }
}

pub fn icon(name: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg().path(name).size(px(size)).flex_none().text_color(color)
}

/// A button with only an icon. Its name shows when you point at it.
pub fn icon_button(
    id: impl Into<ElementId>,
    name: &'static str,
    size: f32,
    color: Hsla,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size + 16.0))
        .rounded_full()
        .cursor_pointer()
        .hover(|s| s.bg(wash(0.1)))
        .active(|s| s.bg(wash(0.16)))
        .tooltip(move |_, cx| cx.new(|_| Tip(label.clone())).into())
        .on_click(move |e, w, cx| {
            cx.stop_propagation();
            on_click(e, w, cx)
        })
        .child(icon(name, size, color))
}

/// A cover, or a plain tile with the title when there isn't one.
pub fn cover(image: Option<super::Cover>, title: &str, side: Pixels, round: f32) -> AnyElement {
    let tile = div().size(side).flex_none().rounded(px(round)).overflow_hidden().bg(raised());
    match image {
        Some(c) => tile.child(img(c.image).size_full().rounded(px(round))).into_any_element(),
        None if side > px(90.0) => tile
            .flex()
            .items_end()
            .p(side * 0.08)
            .text_size(side * 0.1)
            .line_height(relative(1.15))
            .text_color(wash(0.4))
            .child(div().line_clamp(3).child(title.to_owned()))
            .into_any_element(),
        None => tile.into_any_element(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slide {
    Position,
    Volume,
}

#[derive(Default)]
pub struct Slider {
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Slider {
    pub fn at(&self, x: Pixels) -> f32 {
        let b = self.bounds.get();
        if b.size.width <= px(0.0) { 0.0 } else { ((x - b.origin.x) / b.size.width).clamp(0.0, 1.0) }
    }

    pub fn render(&self, which: Slide, value: f32, color: Hsla, cx: &mut Context<Root>) -> impl IntoElement + use<> {
        let bounds = self.bounds.clone();
        let value = value.clamp(0.0, 1.0);
        let handle = div()
            .absolute()
            .top(px(-4.0))
            .left(relative(value))
            .ml(px(-6.0))
            .size(px(12.0))
            .rounded_full()
            .bg(bright())
            .invisible()
            .group_hover("slider", |s| s.visible());
        div()
            .id(match which {
                Slide::Position => "position",
                Slide::Volume => "volume-level",
            })
            .group("slider")
            .relative()
            .flex()
            .items_center()
            .flex_1()
            .h(px(20.0))
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _, cx| this.slide_to(which, e.position.x, cx)))
            .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().inset_0())
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(4.0))
                    .rounded_full()
                    .bg(wash(0.18))
                    .child(div().h_full().w(relative(value)).rounded_full().bg(color))
                    .child(handle),
            )
    }
}
