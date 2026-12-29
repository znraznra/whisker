// SPDX-License-Identifier: GPL-3.0-only
//! The Preferences tab: its pages, and the state only they use.

use std::sync::LazyLock;

use cosmic::cosmic_theme::palette::{FromColor, Srgb};
use cosmic::iced::keyboard::{key::Named, Key, Modifiers};
use cosmic::iced::{Alignment, Color, Length, Padding};
use cosmic::widget::color_picker::ColorPickerUpdate;
use cosmic::widget::{self, button, column, container, row, text, ColorPickerModel};
use cosmic::Element;

use crate::lang::{self, Highlighter, Rgb};
use crate::{editor, keys, settings, style, update, App, Cmd, Message, Task};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrefPage {
    Appearance,
    Editor,
    Shortcuts,
    Updates,
}

/// The shortcut the user is changing.
pub struct Recording {
    pub id: &'static str,
    /// The keys pressed so far, not saved yet.
    pub chord: Option<keys::Chord>,
}

/// The open colour picker.
pub struct Picker {
    pub class: &'static str,
    /// The colour before the picker opened, for Cancel.
    before: Option<String>,
    model: ColorPickerModel,
}

/// Below this window width the page list goes above the settings, and wide
/// controls go below their labels.
const NARROW: f32 = 700.0;

type Page<'a> = cosmic::iced::widget::Column<'a, Message, cosmic::Theme, cosmic::Renderer>;

const FOLLOW: &str = "Follow light and dark";
const SYSTEM_FONT: &str = "System monospace";

const SAMPLE: &[&str] = &[
    "/// Count the words in one line.",
    "pub fn count(line: &str) -> usize {",
    "    let limit: usize = 1024;",
    "    if line.is_empty() {",
    "        println!(\"No words here\");",
    "        return 0;",
    "    }",
    "    line.split(' ').take(limit).count() // done",
    "}",
];

/// The names in the scheme list. The first one follows light and dark.
fn schemes() -> &'static [String] {
    static S: LazyLock<Vec<String>> = LazyLock::new(|| std::iter::once(FOLLOW.to_owned()).chain(lang::scheme_names()).collect());
    &S
}

/// Every monospace font family on this computer, sorted.
fn monospace() -> &'static [String] {
    static F: LazyLock<Vec<String>> = LazyLock::new(|| {
        let Ok(mut fonts) = cosmic::iced::advanced::graphics::text::font_system().write() else { return Vec::new() };
        let mut v: Vec<String> = fonts
            .raw()
            .db()
            .faces()
            .filter(|f| f.monospaced)
            .filter_map(|f| f.families.first().map(|n| n.0.clone()))
            .filter(|n| !n.starts_with('.') && !n.contains("Emoji"))
            .collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup();
        v
    });
    &F
}

/// The font list: the system font, the installed ones, and the chosen one if it
/// is not installed here.
fn font_choices(current: &str) -> Vec<String> {
    let mut v = vec![SYSTEM_FONT.to_owned()];
    v.extend(monospace().iter().cloned());
    if !current.is_empty() && !v.iter().any(|n| n == current) {
        v.push(current.to_owned());
    }
    v
}

fn class_label(class: &str) -> &'static str {
    match class {
        "comment" => "Comments",
        "string" => "Strings",
        "keyword" => "Keywords",
        "number" => "Numbers",
        "function" => "Functions",
        _ => "Types",
    }
}

fn to_hex((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn color((r, g, b): Rgb) -> Color {
    Color::from_rgb8(r, g, b)
}

fn card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).padding([10, 14]).width(Length::Fill).class(style::card()).into()
}

/// A label with its control on the right.
fn line<'a>(label: impl Into<std::borrow::Cow<'a, str>> + 'a, ctl: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row::with_capacity(2).spacing(12).align_y(Alignment::Center).push(container(style::strong(label)).width(Length::Fill)).push(ctl).into()
}

/// One setting: a card with a label and its control.
fn setting<'a>(label: impl Into<std::borrow::Cow<'a, str>> + 'a, ctl: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    card(row::with_capacity(2).align_y(Alignment::Center).push(widget::Space::new().height(32)).push(line(label, ctl)))
}

fn switch(label: &'static str, on: bool, c: Cmd) -> Element<'static, Message> {
    setting(label, widget::toggler(on).on_toggle(move |_| Message::Cmd(c.clone())))
}

/// A button with a thin border.
fn plain(label: &'static str) -> button::TextButton<'static, Message> {
    button::text(label).class(style::btn(false)).padding([5, 12])
}

/// A key in a small box.
fn key_box<'a>(s: String) -> Element<'a, Message> {
    container(text::caption(s)).class(style::field()).padding([2, 8]).into()
}

impl App {
    pub fn open_prefs(&mut self, page: PrefPage) {
        if self.prefs.is_none() {
            self.line_height_text = format!("{}", self.settings.line_height);
        }
        if self.prefs != Some(page) {
            self.recording = None;
            self.picker = None;
        }
        self.prefs = Some(page);
        self.prefs_front = true;
    }

    pub fn close_prefs(&mut self) {
        self.recording = None;
        self.picker = None;
        self.key_filter.clear();
        self.prefs = None;
        self.prefs_front = false;
    }

    // ------------------------------------------------------------ messages

    pub fn pick_scheme(&mut self, i: usize) {
        self.settings.scheme = if i == 0 { String::new() } else { schemes().get(i).cloned().unwrap_or_default() };
        self.picker = None;
        settings::save_settings(&self.settings);
    }

    pub fn pick_font(&mut self, i: usize) {
        let mut names = font_choices(&self.settings.font_family);
        self.settings.font_family = if i == 0 || i >= names.len() { String::new() } else { names.swap_remove(i) };
        settings::save_settings(&self.settings);
    }

    pub fn set_style(&mut self, class: &str, value: &str) {
        let value = value.trim();
        if value.is_empty() {
            self.settings.styles.remove(class);
        } else {
            self.settings.styles.insert(class.to_owned(), value.to_owned());
        }
    }

    /// The scheme's own colour for a token class.
    fn scheme_color(&self, class: &str) -> Rgb {
        lang::scheme_color(class, cosmic::theme::is_dark(), &self.settings.scheme)
    }

    pub fn toggle_picker(&mut self, class: &'static str) {
        if self.picker.take().is_some_and(|p| p.class == class) {
            settings::save_settings(&self.settings);
            return;
        }
        let before = self.settings.styles.get(class).cloned();
        let own = self.scheme_color(class);
        let now = before.as_deref().and_then(lang::parse_hex).unwrap_or(own);
        let model = ColorPickerModel::new("Hex", "RGB", Some(color(own)), Some(color(now)));
        self.picker = Some(Picker { class, before, model });
    }

    pub fn picker_event(&mut self, ev: ColorPickerUpdate) -> Task<Message> {
        let Some(mut p) = self.picker.take() else { return Task::none() };
        let mut open = true;
        match &ev {
            ColorPickerUpdate::ActiveColor(hsv) => {
                let c = Srgb::from_color(*hsv).into_format::<u8>();
                self.set_style(p.class, &to_hex((c.red, c.green, c.blue)));
            }
            ColorPickerUpdate::Input(s) => {
                if let Some(c) = lang::parse_hex(s) {
                    self.set_style(p.class, &to_hex(c));
                }
            }
            ColorPickerUpdate::Reset => self.set_style(p.class, ""),
            ColorPickerUpdate::Cancel => {
                self.set_style(p.class, p.before.as_deref().unwrap_or(""));
                open = false;
            }
            ColorPickerUpdate::AppliedColor => open = false,
            _ => {}
        }
        if !matches!(ev, ColorPickerUpdate::ActiveColor(_)) {
            settings::save_settings(&self.settings);
        }
        let task = p.model.update(ev);
        if open {
            self.picker = Some(p);
        }
        task
    }

    /// A key pressed while the user changes a shortcut.
    pub fn record_key(&mut self, key: &Key, mods: Modifiers) -> Task<Message> {
        let plain = !(mods.control() || mods.alt() || mods.logo());
        match key {
            Key::Named(Named::Escape) if plain => self.recording = None,
            // Tab still moves to the Save button.
            Key::Named(Named::Tab) if plain => {}
            Key::Named(Named::Enter) if plain => self.save_recording(),
            _ => {
                if let (Some(r), Some(c)) = (&mut self.recording, keys::Chord::from_event(key, mods)) {
                    r.chord = Some(c);
                }
            }
        }
        Task::none()
    }

    pub fn save_recording(&mut self) {
        let Some(r) = &self.recording else { return };
        let Some(c) = r.chord.as_ref().filter(|c| c.refusal().is_none()) else { return };
        keys::assign(&mut self.settings.keys, r.id, Some(c));
        self.recording = None;
        settings::save_settings(&self.settings);
    }

    pub fn check_updates(&mut self) -> Task<Message> {
        if self.update == update::State::Checking {
            return Task::none();
        }
        self.update = update::State::Checking;
        Task::future(async { cosmic::Action::App(Message::Updated(update::check().await)) })
    }

    pub fn open_release_page(&self) -> Task<Message> {
        let update::State::Newer(_, url) = &self.update else { return Task::none() };
        if !update::is_release_page(url) {
            return Task::none();
        }
        let url = url.clone();
        Task::future(async move {
            let ok = tokio::process::Command::new("xdg-open").arg(url).status().await.is_ok_and(|s| s.success());
            cosmic::Action::App(Message::ReleasesOpened(ok))
        })
    }

    // --------------------------------------------------------------- pages

    pub fn prefs_view(&self, page: PrefPage) -> Element<'_, Message> {
        let narrow = self.window.width < NARROW;
        let pages = [
            ("Appearance", PrefPage::Appearance),
            ("Editor", PrefPage::Editor),
            ("Keyboard shortcuts", PrefPage::Shortcuts),
            ("Updates", PrefPage::Updates),
        ];
        let name = pages.iter().find(|(_, p)| *p == page).map_or("Preferences", |(n, _)| n);
        let nav = pages.map(|(label, p)| -> Element<'_, Message> {
            let width = if narrow { Length::Shrink } else { Length::Fill };
            button::custom(text::body(label)).width(width).padding([6, 12]).class(style::category(page == p)).on_press(Message::PrefsPage(p)).into()
        });
        let body = match page {
            PrefPage::Appearance => self.appearance_page(),
            PrefPage::Editor => self.editor_page(),
            PrefPage::Shortcuts => self.shortcuts_page(),
            PrefPage::Updates => self.updates_page(),
        };
        let body = lapin_ux_ui::a11y::group(name, body.spacing(8).width(Length::Fill));
        let title = style::title("Preferences");
        let all: Element<'_, Message> = if narrow {
            // A small window has no room to spare: everything scrolls.
            let nav = lapin_ux_ui::a11y::group("Preferences pages", row::with_children(nav).spacing(2).wrap());
            let all = column::with_capacity(3).spacing(12).push(title).push(nav).push(body);
            self.prefs_scroll(container(all).padding(12).width(Length::Fill).into())
        } else {
            // The title and the list of pages stay in place.
            let nav = lapin_ux_ui::a11y::group("Preferences pages", column::with_children(nav).spacing(2).width(170));
            let body = container(body).padding(Padding { top: 0.0, right: 20.0, bottom: 20.0, left: 0.0 }).max_width(660);
            let split = row::with_capacity(2).spacing(16).push(nav).push(self.prefs_scroll(container(body).width(Length::Fill).into()));
            let all = column::with_capacity(2).spacing(16).push(title).push(split);
            container(all).padding(Padding { top: 20.0, right: 0.0, bottom: 0.0, left: 20.0 }).into()
        };
        container(all).class(style::page()).width(Length::Fill).height(Length::Fill).into()
    }

    fn prefs_scroll<'a>(&self, page: Element<'a, Message>) -> Element<'a, Message> {
        widget::scrollable(page).id(self.prefs_id.clone()).height(Length::Fill).width(Length::Fill).into()
    }

    /// A setting with a wide control: below the label if the window is narrow.
    fn wide_setting<'a>(&self, label: &'static str, ctl: impl Fn(Length) -> Element<'a, Message>) -> Element<'a, Message> {
        if self.window.width < NARROW {
            card(column::with_capacity(2).spacing(8).push(style::strong(label)).push(ctl(Length::Fill)))
        } else {
            setting(label, ctl(Length::Fixed(280.0)))
        }
    }

    fn preview(&self) -> Element<'_, Message> {
        use cosmic::iced::widget::{rich_text, span};
        let st = &self.settings;
        let mut hl = Highlighter::with_scheme("Rust", cosmic::theme::is_dark(), &st.scheme, &st.styles);
        let lines: Vec<String> = SAMPLE.iter().map(|s| (*s).to_owned()).collect();
        let mut spans = Vec::new();
        for i in 0..lines.len() {
            if i > 0 {
                spans.push(span("\n"));
            }
            spans.extend(hl.line(&lines, i).into_iter().map(|s| span(s.text).color(color(s.color))));
        }
        let code = rich_text::<(), Message, cosmic::Theme, cosmic::Renderer>(spans)
            .font(editor::font_named(&st.font_family))
            .size(st.font_size)
            .line_height(st.line_height)
            .wrapping(cosmic::iced::widget::text::Wrapping::None);
        lapin_ux_ui::a11y::group("Colour scheme preview", {
            let bg = hl.bg.map_or_else(|| cosmic::theme::active().cosmic().background(false).base.into(), color);
            container(code).class(style::sample(bg, 8.0)).padding(14).width(Length::Fill).clip(true)
        })
    }

    fn appearance_page(&self) -> Page<'_> {
        let st = &self.settings;
        let scheme = schemes().iter().position(|n| *n == st.scheme).unwrap_or(0);
        let fonts = font_choices(&st.font_family);
        let font = if st.font_family.is_empty() { Some(0) } else { fonts.iter().position(|n| *n == st.font_family) };
        let drop = |list: Element<'static, Message>, width: Length| -> Element<'static, Message> { container(list).class(style::field()).width(width).into() };
        let mut body = column::with_capacity(20)
            .push(self.wide_setting("Colour scheme", |w| drop(widget::dropdown(schemes(), Some(scheme), Message::PickScheme).gap(12.0).width(Length::Fill).into(), w)))
            .push(self.preview())
            .push(style::heading("Font"))
            .push(self.wide_setting("Font family", |w| drop(widget::dropdown(fonts.clone(), font, Message::PickFont).gap(12.0).width(Length::Fill).into(), w)))
            .push(setting(
                "Font size",
                row::with_capacity(3)
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .push(text::body(format!("{}", st.font_size)))
                    .push(plain("\u{2212}").name("Smaller text").on_press(Message::Cmd(Cmd::ZoomOut)))
                    .push(plain("+").name("Larger text").on_press(Message::Cmd(Cmd::ZoomIn))),
            ))
            .push(setting(
                "Line height (1.0 to 2.5)",
                widget::text_input("1.4", self.line_height_text.clone()).style(style::input()).on_input(Message::LineHeight).width(90),
            ))
            .push(style::heading("Token colours"))
            .push(style::dim("Select a colour to change it, or type its hex code."));
        for (class, _) in lang::STYLE_CLASSES {
            let set = st.styles.get(class);
            let own = self.scheme_color(class);
            let valid = set.map(|v| lang::parse_hex(v));
            let shown = valid.flatten().unwrap_or(own);
            let label = class_label(class);
            let open = self.picker.as_ref().filter(|p| p.class == class);
            let swatch = button::custom(container(widget::Space::new().width(36).height(20)).class(style::sample(color(shown), 4.0)))
                .padding(4)
                .class(style::btn(open.is_some()))
                .name(format!("Pick a colour for {}", label.to_lowercase()))
                .on_press(Message::OpenPicker(class));
            let mut swatch = widget::popover(swatch).position(widget::popover::Position::Bottom);
            if let Some(p) = open {
                swatch = swatch.popup(self.picker_popup(p)).on_close(Message::OpenPicker(class));
            }
            let mut ctl = row::with_capacity(3).spacing(8).align_y(Alignment::Center);
            // The slot is always there: a row that gains a child loses the
            // text box's focus after the first character.
            let reset: Element<'_, Message> = if set.is_some() {
                button::text("Reset").name(format!("Reset {}", label.to_lowercase())).on_press(Message::StyleColor(class, String::new())).into()
            } else {
                widget::Space::new().into()
            };
            ctl = ctl.push(container(reset).width(64).align_x(Alignment::End));
            ctl = ctl
                .push(swatch)
                .push(widget::text_input(to_hex(own), set.cloned().unwrap_or_default()).style(style::input()).on_input(move |v| Message::StyleColor(class, v)).width(100));
            let mut item = column::with_capacity(2).spacing(6).push(line(label, ctl));
            if valid == Some(None) {
                item = item.push(style::dim("Type six digits, for example #3a7bd5."));
            }
            body = body.push(card(item));
        }
        body
    }

    /// The colour picker, over the page at its swatch. It scrolls in a window
    /// that is too low for it.
    fn picker_popup<'a>(&self, p: &'a Picker) -> Element<'a, Message> {
        let picker = p
            .model
            .builder(Message::Picker)
            .width(Length::Fixed(260.0))
            .height(Length::Fixed(140.0))
            .reset_label("Use the scheme colour")
            .save_label("Done")
            .cancel_label("Cancel")
            .build("Recent colours", "Copy", "Copied");
        let picker = lapin_ux_ui::a11y::group("Colour picker", container(picker).padding(4));
        container(widget::scrollable(picker))
            .class(style::popup())
            .padding(4)
            // The Hex and RGB buttons fill the width, so the pop-up sets it.
            .width(Length::Fixed(308.0))
            .max_height((self.window.height - 16.0).max(80.0))
            .into()
    }

    fn editor_page(&self) -> Page<'_> {
        let st = &self.settings;
        let mut widths = row::with_capacity(3).spacing(4);
        for w in [2usize, 4, 8] {
            widths = widths.push(button::custom(text::body(format!("{w}"))).padding([5, 12]).class(style::btn(st.tab_width == w)).on_press(Message::Cmd(Cmd::TabWidth(w))));
        }
        column::with_capacity(12)
            .push(switch("Indent with spaces", st.use_spaces, Cmd::UseSpaces(!st.use_spaces)))
            .push(setting("Tab width", widths))
            .push(switch("Auto-close brackets and quotes", st.auto_close, Cmd::AutoClose))
            .push(switch("Auto-indent", st.auto_indent, Cmd::AutoIndent))
            .push(style::heading("View"))
            .push(switch("Wrap long lines", st.wrap, Cmd::Wrap))
            .push(switch("Show whitespace", st.show_ws, Cmd::Whitespace))
            .push(switch("Show line endings", st.show_eol, Cmd::Eols))
            .push(switch("Line numbers", st.line_numbers, Cmd::LineNumbers))
            .push(switch("Highlight current line", st.hl_line, Cmd::HlLine))
            .push(switch("Minimap", st.minimap, Cmd::Minimap))
    }

    fn shortcuts_page(&self) -> Page<'_> {
        let user = &self.settings.keys;
        let reset_all = plain("Reset all").on_press_maybe((!user.is_empty()).then_some(Message::KeyResetAll));
        let search = widget::search_input("Search for a command or keys", self.key_filter.clone())
            .style(style::input())
            .on_input(Message::KeyFilter)
            .on_clear(Message::KeyFilter(String::new()));
        let mut body = column::with_capacity(80).push(row::with_capacity(2).spacing(8).align_y(Alignment::Center).push(search).push(reset_all));
        let filter = self.key_filter.trim().to_lowercase();
        let mut group = "";
        for a in keys::actions() {
            let chords = keys::chords(user, a);
            let hit = filter.is_empty()
                || a.label.to_lowercase().contains(&filter)
                || a.group.to_lowercase().contains(&filter)
                || chords.iter().any(|c| c.to_string().to_lowercase().contains(&filter));
            let rec = self.recording.as_ref().filter(|r| r.id == a.id);
            if !hit && rec.is_none() {
                continue;
            }
            if a.group != group {
                group = a.group;
                body = body.push(style::heading(a.group));
            }
            let mut r = row::with_capacity(6).spacing(6).align_y(Alignment::Center);
            if chords.is_empty() {
                r = r.push(style::dim("None"));
            }
            for c in &chords {
                r = r.push(key_box(c.to_string()));
            }
            if user.contains_key(a.id) {
                r = r.push(button::text("Reset").name(format!("Reset {}", a.label)).on_press(Message::KeyReset(a.id)));
            }
            r = r.push(plain("Change").name(format!("Change the shortcut for {}", a.label)).on_press_maybe(rec.is_none().then_some(Message::KeyRecord(a.id))));
            let mut item = column::with_capacity(3).spacing(8);
            item = if self.window.width < NARROW {
                item.push(style::strong(a.label)).push(r.wrap())
            } else {
                item.push(line(a.label, r))
            };
            if let Some(rec) = rec {
                item = item.push(self.recorder(a, rec, !chords.is_empty()));
            }
            body = body.push(card(item));
        }
        if group.is_empty() {
            body = body.push(text::body("No command matches your search."));
        }
        body.push(style::dim("The arrow keys, Tab, Esc and the other editing keys always do the same thing."))
    }

    /// The box under a command while its shortcut is changed.
    fn recorder<'a>(&self, a: &keys::Action, rec: &Recording, has_keys: bool) -> Element<'a, Message> {
        let refusal = rec.chord.as_ref().and_then(keys::Chord::refusal);
        let (keys_text, note) = match &rec.chord {
            None => ("Press the new keys".to_owned(), "Press Esc to cancel.".to_owned()),
            Some(c) => {
                let note = match (refusal, keys::owner(&self.settings.keys, c)) {
                    (Some(why), _) => why.to_owned(),
                    (None, Some(o)) if o.id == a.id => "This command already has these keys.".to_owned(),
                    (None, Some(o)) => format!("\u{201c}{}\u{201d} has these keys. Save moves them here.", o.label),
                    (None, None) => "These keys are free.".to_owned(),
                };
                (c.to_string(), note)
            }
        };
        let can_save = rec.chord.is_some() && refusal.is_none();
        let mut buttons = row::with_capacity(4).spacing(8).align_y(Alignment::Center);
        if has_keys {
            buttons = buttons.push(button::text("Remove shortcut").on_press(Message::KeyRemove(a.id)));
        }
        buttons = buttons
            .push(widget::Space::new().width(Length::Fill))
            .push(plain("Cancel").on_press(Message::KeyCancel))
            .push(button::suggested("Save").on_press_maybe(can_save.then_some(Message::KeySave)));
        let inner = column::with_capacity(3).spacing(8).push(text::title4(keys_text)).push(text::body(note)).push(buttons);
        lapin_ux_ui::a11y::group("New shortcut", container(inner).class(style::field()).padding(12).width(Length::Fill))
    }

    fn updates_page(&self) -> Page<'_> {
        let busy = self.update == update::State::Checking;
        let mut buttons = row::with_capacity(2).spacing(8).push(plain("Check now").on_press_maybe((!busy).then_some(Message::CheckUpdates)));
        if let update::State::Newer(_, url) = &self.update {
            if update::is_release_page(url) {
                buttons = buttons.push(button::suggested("Open the release page").on_press(Message::OpenReleases));
            }
        }
        column::with_capacity(8)
            .push(setting("Installed version", text::body(update::VERSION)))
            .push(setting("Check when Whisker starts", widget::toggler(self.settings.check_updates).on_toggle(Message::CheckAtStart)))
            .push(card(column::with_capacity(2).spacing(10).push(text::body(self.update.text())).push(buttons.wrap())))
            .push(style::dim(
                "The check asks GitHub for the latest release of Whisker. The request has no information about you or your files. Whisker does not install the update: use your package manager or the release page.",
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_font_stays_in_the_list() {
        let v = font_choices("No Such Font 123");
        assert_eq!(v.first().map(String::as_str), Some(SYSTEM_FONT));
        assert_eq!(v.last().map(String::as_str), Some("No Such Font 123"));
        assert!(!font_choices("").iter().any(String::is_empty));
    }

    #[test]
    fn hex_codes_read_back() {
        assert_eq!(lang::parse_hex(&to_hex((1, 171, 255))), Some((1, 171, 255)));
    }

    #[test]
    fn the_scheme_list_starts_with_the_default() {
        assert_eq!(schemes()[0], FOLLOW);
        assert_eq!(schemes().len(), lang::scheme_names().len() + 1);
    }
}
