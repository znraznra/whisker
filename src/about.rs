// SPDX-License-Identifier: GPL-3.0-only
//! The About window. It is drawn over the main window, not a window of its own.

use cosmic::iced::{Alignment, Background, Border, Color, Length, Shadow, Vector};
use cosmic::widget::{self, button, column, container, row, text};
use cosmic::Element;

use crate::Message;

const APP: &str = "https://github.com/znraznra/whisker";

/// The logo is part of the program, so it shows without an installed icon.
const LOGO: &[u8] = include_bytes!("../data/dev.lapinux.Whisker.svg");

/// Height of the card's title, the Close button and the margins. The text
/// between them scrolls when the window is too low for all of it.
const FRAME: f32 = 170.0;

/// `page` with the About card over it.
pub fn over(page: Element<'_, Message>) -> Element<'_, Message> {
    let shade = widget::responsive(|size| shade((size.height - FRAME).max(80.0)));
    cosmic::iced::widget::stack![page, shade].into()
}

fn shade(max_text: f32) -> Element<'static, Message> {
    let head = row::with_capacity(2)
        .align_y(Alignment::Center)
        .padding([16, 16, 16, 24])
        .push(text::title4("About Whisker").width(Length::Fill))
        .push(button::icon(widget::icon::from_name("window-close-symbolic").size(16)).name("Close").on_press(Message::CloseAbout));

    let note = |s: &'static str| text::caption(s).width(Length::Fill);
    let notes = column::with_capacity(6)
        .spacing(8)
        .push(note("Your files stay on this computer. Whisker uses the network only to check for a new release, and only when you ask for it or turn it on."))
        .push(note("Copyright \u{00a9} the Whisker contributors. Free software under the GNU General Public License, version 3 only (GPL-3.0-only). It comes with no warranty."))
        .push(note("Part of Lapin UX. Built with libcosmic and iced (MPL-2.0), syntect (MIT), encoding_rs, chardetng, regex and unicode-width (MIT or Apache-2.0)."))
        .push(note("The feature set takes inspiration from Notepad++. Whisker uses none of its code or artwork."))
        .push(note("Whisker is an independent project. It is not affiliated with or endorsed by Microsoft."))
        .push(note(APP));
    let notes = container(notes).padding(16).width(Length::Fill).class(cosmic::theme::Container::custom(|t| widget::container::Style {
        background: Some(Background::Color(t.cosmic().primary(false).base.into())),
        border: Border { radius: 8.0.into(), ..Default::default() },
        ..Default::default()
    }));

    let body = column::with_capacity(5)
        .spacing(8)
        .padding([24, 32])
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .push(lapin_ux_ui::a11y::hidden(widget::icon::from_svg_bytes(LOGO).icon().size(84)))
        .push(text::title2("Whisker"))
        .push(text::caption(concat!("Version ", env!("CARGO_PKG_VERSION"))))
        .push(container(text::body("The text and code editor for Lapin UX.")).padding([8, 0]))
        .push(notes);

    let card = column::with_capacity(5)
        .push(head)
        .push(widget::divider::horizontal::light())
        .push(container(widget::scrollable(body)).max_height(max_text))
        .push(widget::divider::horizontal::light())
        .push(container(button::suggested("Close").on_press(Message::CloseAbout)).padding(16).center_x(Length::Fill));
    let card = container(lapin_ux_ui::a11y::group("About Whisker", card)).width(Length::Fill).max_width(520).class(cosmic::theme::Container::custom(|t| {
        let bg = t.cosmic().background(false);
        widget::container::Style {
            background: Some(Background::Color(bg.base.into())),
            border: Border { radius: 12.0.into(), width: 1.0, color: bg.divider.into() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.3), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 },
            ..Default::default()
        }
    }));

    // A click on the card must not reach the shade, which closes the window.
    let card = widget::mouse_area(card).on_press(Message::Noop);
    let shade = container(card).center(Length::Fill).padding(16).class(cosmic::theme::Container::custom(|_| widget::container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.35))),
        ..Default::default()
    }));
    cosmic::iced::widget::opaque(widget::mouse_area(shade).on_press(Message::CloseAbout))
}
