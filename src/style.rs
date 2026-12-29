// SPDX-License-Identifier: GPL-3.0-only
//! The surfaces of Preferences: the page, its cards, fields and buttons, in the
//! same colours as Leapy's Settings. The accent comes from the COSMIC theme.

use cosmic::iced::{Background, Border, Color, Shadow, Vector};
use cosmic::widget::container::Style;
use cosmic::widget::{button, text};
use cosmic::{theme, Element};

struct Surfaces {
    page: Color,
    card: Color,
    line: Color,
    dim: Color,
    hover: Color,
}

const DARK: Surfaces = Surfaces { page: rgb(0x1b1b1f), card: rgb(0x2c2c31), line: rgb(0x4a4a52), dim: rgb(0x9a9aa3), hover: rgb(0x34343b) };
const LIGHT: Surfaces = Surfaces { page: rgb(0xf3f3f6), card: rgb(0xffffff), line: rgb(0xcdcdd5), dim: rgb(0x6b6b75), hover: rgb(0xe8e8ee) };

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn now() -> &'static Surfaces {
    if theme::is_dark() { &DARK } else { &LIGHT }
}

fn accent(t: &cosmic::Theme) -> Color {
    t.cosmic().accent_color().into()
}

fn ink(t: &cosmic::Theme) -> Color {
    t.cosmic().on_bg_color().into()
}

fn fill(t: &cosmic::Theme, bg: Color, line: Option<Color>, radius: f32) -> Style {
    Style {
        text_color: Some(ink(t)),
        icon_color: Some(ink(t)),
        background: Some(Background::Color(bg)),
        border: Border { radius: radius.into(), width: if line.is_some() { 1.0 } else { 0.0 }, color: line.unwrap_or(Color::TRANSPARENT) },
        ..Default::default()
    }
}

/// The ground of the whole page.
pub fn page() -> theme::Container<'static> {
    theme::Container::custom(|t| fill(t, now().page, None, 0.0))
}

/// One setting.
pub fn card() -> theme::Container<'static> {
    theme::Container::custom(|t| fill(t, now().card, None, 8.0))
}

/// The box around a drop-down or a key.
pub fn field() -> theme::Container<'static> {
    theme::Container::custom(|t| fill(t, now().page, Some(now().line), 6.0))
}

/// A box in a colour of its own, for the preview and the swatches.
pub fn sample(bg: Color, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |t| fill(t, bg, Some(now().line), radius))
}

/// A pop-up over the page.
pub fn popup() -> theme::Container<'static> {
    theme::Container::custom(|t| Style {
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.3), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 },
        ..fill(t, now().card, Some(now().line), 10.0)
    })
}

/// A button from its fill, text colour and border, at rest and under the pointer.
fn look(f: impl Fn(&cosmic::Theme, bool) -> (Option<Color>, Color, Option<Color>) + Clone + 'static) -> theme::Button {
    fn style((bg, ink, line): (Option<Color>, Color, Option<Color>), focused: Option<Color>, alpha: f32) -> button::Style {
        let fade = |c: Color| Color { a: c.a * alpha, ..c };
        button::Style {
            background: bg.map(|c| Background::Color(fade(c))),
            text_color: Some(fade(ink)),
            icon_color: Some(fade(ink)),
            border_radius: 6.0.into(),
            border_width: if line.is_some() { 1.0 } else { 0.0 },
            border_color: line.unwrap_or(Color::TRANSPARENT),
            // The keyboard focus ring.
            outline_width: if focused.is_some() { 2.0 } else { 0.0 },
            outline_color: focused.unwrap_or(Color::TRANSPARENT),
            ..Default::default()
        }
    }
    let (a, d, h, p) = (f.clone(), f.clone(), f.clone(), f);
    theme::Button::Custom {
        active: Box::new(move |focus, t| style(a(t, false), focus.then(|| accent(t)), 1.0)),
        disabled: Box::new(move |t| style(d(t, false), None, 0.4)),
        hovered: Box::new(move |focus, t| style(h(t, true), focus.then(|| accent(t)), 1.0)),
        pressed: Box::new(move |focus, t| style(p(t, true), focus.then(|| accent(t)), 1.0)),
    }
}

/// A Preferences page in the list: the open one is a card.
pub fn category(open: bool) -> theme::Button {
    look(move |t, hover| (if open { Some(now().card) } else { hover.then_some(now().hover) }, ink(t), None))
}

/// A button with a thin border, or in the accent colour when `on`.
pub fn btn(on: bool) -> theme::Button {
    look(move |t, hover| {
        if on {
            (Some(accent(t)), t.cosmic().on_accent_color().into(), Some(accent(t)))
        } else {
            (Some(if hover { now().hover } else { now().card }), ink(t), Some(now().line))
        }
    })
}

pub fn input() -> theme::TextInput {
    fn look(t: &cosmic::Theme, line: Color) -> cosmic::widget::text_input::Appearance {
        cosmic::widget::text_input::Appearance {
            background: now().page.into(),
            border_radius: 6.0.into(),
            border_offset: None,
            border_width: 1.0,
            border_color: line,
            label_color: ink(t),
            placeholder_color: now().dim,
            selected_text_color: t.cosmic().on_accent_color().into(),
            icon_color: Some(now().dim),
            text_color: Some(ink(t)),
            selected_fill: accent(t),
        }
    }
    theme::TextInput::Custom {
        active: Box::new(|t| look(t, now().line)),
        error: Box::new(|t| look(t, rgb(0xc42b1c))),
        hovered: Box::new(|t| look(t, now().dim)),
        focused: Box::new(|t| look(t, accent(t))),
        disabled: Box::new(|t| look(t, now().line)),
    }
}

pub fn strong<'a, M: 'a>(s: impl Into<std::borrow::Cow<'a, str>> + 'a) -> Element<'a, M> {
    text::body(s).font(cosmic::font::semibold()).into()
}

pub fn title<'a, M: 'a>(s: &'a str) -> Element<'a, M> {
    text(s).size(22).font(cosmic::font::semibold()).into()
}

/// The name of a group of cards.
pub fn heading<'a, M: 'a>(s: &'a str) -> Element<'a, M> {
    let t = text(s).size(13).font(cosmic::font::semibold()).class(theme::Text::Color(now().dim));
    cosmic::widget::container(t).padding([8, 0, 0, 0]).into()
}

pub fn dim<'a, M: 'a>(s: impl Into<std::borrow::Cow<'a, str>> + 'a) -> Element<'a, M> {
    text::caption(s).class(theme::Text::Color(now().dim)).into()
}
