//! The menu bar (File, Edit…) with shortcuts shown at the right. It used to
//! live in Lapin UX's `lapin-ux-ui`; Whisker is its only user, so it moved here
//! with the editor. The look comes from `lapin_ux_ui::nav_item`.

use lapin_ux_ui::{a11y, nav_item};

/// One entry of a menu in [`menu_bar`]. `msg: None` draws a separator.
pub struct MenuItem<M> {
    pub label: String,
    /// Shortcut shown at the right ("Ctrl+S"). The app handles the keys.
    pub accel: String,
    pub msg: Option<M>,
    /// `Some` draws a check mark column (on or off).
    pub checked: Option<bool>,
    /// Entries of a submenu; when not empty, `msg` is unused.
    pub sub: Vec<MenuItem<M>>,
    /// `false` greys the entry out and takes no click.
    pub enabled: bool,
}

impl<M> MenuItem<M> {
    pub fn new(label: impl Into<String>, accel: impl Into<String>, msg: M) -> Self {
        Self { label: label.into(), accel: accel.into(), msg: Some(msg), checked: None, sub: Vec::new(), enabled: true }
    }
    pub fn check(label: impl Into<String>, on: bool, msg: M) -> Self {
        Self { label: label.into(), accel: String::new(), msg: Some(msg), checked: Some(on), sub: Vec::new(), enabled: true }
    }
    pub fn separator() -> Self {
        Self { label: String::new(), accel: String::new(), msg: None, checked: None, sub: Vec::new(), enabled: true }
    }
    pub fn submenu(label: impl Into<String>, sub: Vec<MenuItem<M>>) -> Self {
        Self { label: label.into(), accel: String::new(), msg: None, checked: None, sub, enabled: true }
    }
}

/// Turn off the entries whose message matches `off`, in submenus too. They
/// lose their check mark: it would describe something that is not in front.
pub fn disable<M>(items: &mut [MenuItem<M>], off: &impl Fn(&M) -> bool) {
    for it in items {
        if it.msg.as_ref().is_some_and(off) {
            it.enabled = false;
            it.checked = None;
        }
        disable(&mut it.sub, off);
    }
}

const TITLE_HEIGHT: f32 = 30.0;
const ENTRY_HEIGHT: f32 = 28.0;
/// A divider with its padding.
const SEPARATOR_HEIGHT: f32 = 7.0;
/// The margin between a panel's edge and its rows, the same on all sides.
const MARGIN: f32 = 4.0;
const PANEL_WIDTH: f32 = 280.0;
/// Panels scroll beyond this, or sooner in a low window.
const MAX_HEIGHT: f32 = 560.0;
/// The title bar, two lines of menu titles and a gap: what a panel can't use.
const ABOVE: f32 = 120.0;
/// Below this window width there is no room for a submenu beside every menu, so
/// submenus open inside their menu.
const FLYOUT_MIN: f32 = 860.0;

fn height<M>(it: &MenuItem<M>) -> f32 {
    let row = if it.msg.is_none() && it.sub.is_empty() { SEPARATOR_HEIGHT } else { ENTRY_HEIGHT };
    row + 1.0 // the column's spacing
}

/// The height of a panel with all its rows.
fn list_height<M>(items: &[MenuItem<M>]) -> f32 {
    items.iter().map(height).sum::<f32>() - 1.0 + 2.0 * MARGIN
}

/// The tallest panel that fits a window of this height.
fn room(window: f32) -> f32 {
    (window - ABOVE).clamp(ENTRY_HEIGHT * 3.0, MAX_HEIGHT)
}

fn mark(checked: Option<bool>) -> &'static str {
    match checked {
        Some(true) => "\u{2713}",
        _ => "",
    }
}

fn faded(theme: &cosmic::Theme) -> cosmic::iced::widget::text::Style {
    let mut c: cosmic::iced::Color = theme.cosmic().background(false).on.into();
    c.a *= 0.4;
    cosmic::iced::widget::text::Style { color: Some(c), ..Default::default() }
}

/// What a row shows. `marks` keeps a column for check marks, in lists where
/// something is ticked, so that the labels line up. `indent` is for rows of an inline submenu.
fn line<'a, M: 'a>(marks: bool, checked: Option<bool>, label: String, end: String, enabled: bool, indent: bool) -> cosmic::Element<'a, M> {
    let class = || if enabled { cosmic::theme::Text::Default } else { cosmic::theme::Text::Custom(faded) };
    use cosmic::widget::{container, row, text, Space};
    let mut r = row::with_capacity(4).align_y(cosmic::iced::Alignment::Center);
    if indent {
        r = r.push(Space::new().width(16));
    }
    if marks {
        r = r.push(container(text::body(mark(checked))).width(20));
    }
    r.push(container(text::body(label).class(class()).wrapping(cosmic::iced::core::text::Wrapping::None)).width(cosmic::iced::Length::Fill).clip(true))
        .push(Space::new().width(12))
        .push(text::caption(end).class(class()))
        .into()
}

fn entry<'a, M: Clone + 'static>(content: cosmic::Element<'a, M>, msg: Option<M>, on: bool) -> cosmic::Element<'a, M> {
    cosmic::widget::button::custom(content)
        .padding([4, 8])
        .width(cosmic::iced::Length::Fill)
        .height(ENTRY_HEIGHT)
        .class(nav_item(on))
        .on_press_maybe(msg)
        .into()
}

fn separator<'a, M: 'a>() -> cosmic::Element<'a, M> {
    use cosmic::widget::{container, divider};
    container(divider::horizontal::light()).padding([3, 0]).into()
}

/// Whether a list needs a column for check marks. Without a tick the column
/// would be an empty strip.
fn has_marks<M>(items: &[MenuItem<M>]) -> bool {
    items.iter().any(|it| it.checked == Some(true))
}

/// The rows of a submenu, beside its menu or inside it (`inline`).
fn sub_rows<'a, M: Clone + 'static>(sub: Vec<MenuItem<M>>, marks: bool, inline: bool) -> Vec<cosmic::Element<'a, M>> {
    sub.into_iter()
        .map(|it| match it.msg {
            None => separator(),
            Some(msg) => entry(line(marks, it.checked, it.label, it.accel, it.enabled, inline), it.enabled.then_some(msg), false),
        })
        .collect()
}

/// Long lists (every language, every encoding) scroll instead of running off
/// the screen.
fn panel<'a, M: Clone + 'static>(rows: Vec<cosmic::Element<'a, M>>, full: f32, room: f32) -> cosmic::Element<'a, M> {
    use cosmic::widget::{column, container, scrollable};
    let scrolls = full > room;
    // The scrollbar gets a lane of its own, or it would cover the shortcuts.
    let right = if scrolls { 16.0 } else { MARGIN };
    let col = column::with_children(rows).spacing(1).padding(cosmic::iced::Padding { top: MARGIN, right, bottom: MARGIN, left: MARGIN });
    let body: cosmic::Element<'a, M> = if scrolls { scrollable(col).width(cosmic::iced::Length::Fill).into() } else { col.into() };
    container(body).class(cosmic::theme::Container::Dialog(false)).width(PANEL_WIDTH).max_height(room).into()
}

/// A row of menu titles (File, Edit…) whose pop-ups list their entries with
/// shortcuts. `open` is the menu currently shown; `on_open` is sent when a
/// title is clicked (`Some(i)`) or the pop-up should close (`None`). Entries
/// send their message and the app should then close the menu. `submenu` is the
/// index of the submenu shown with the open menu, set through `on_sub`: beside
/// its row, or below it in a small window. `window` is the window's size.
pub fn menu_bar<'a, M: Clone + 'static>(
    menus: Vec<(String, Vec<MenuItem<M>>)>,
    open: Option<usize>,
    on_open: impl Fn(Option<usize>) -> M + 'a,
    submenu: Option<usize>,
    on_sub: impl Fn(Option<usize>) -> M + 'a,
    window: cosmic::iced::Size,
) -> cosmic::Element<'a, M> {
    use cosmic::widget::{self, button, column, mouse_area, popover, row, text};
    let room = room(window.height);
    let mut bar = row::with_capacity(menus.len()).spacing(2).align_y(cosmic::iced::Alignment::Center);
    for (i, (title, items)) in menus.into_iter().enumerate() {
        let is_open = open == Some(i);
        let head = button::custom(text::body(title.clone()))
            .padding([4, 10])
            .class(nav_item(is_open))
            .on_press(on_open(if is_open { None } else { Some(i) }));
        let head: cosmic::Element<'a, M> = if is_open {
            // The rows have fixed heights, so a submenu can be placed level
            // with its row. In a list that scrolls that is not possible.
            let heights: Vec<f32> = items.iter().map(height).collect();
            let mut full = list_height(&items);
            let inline = window.width < FLYOUT_MIN || full > room;
            let marks = has_marks(&items);
            let mut flyout = None;
            let mut rows = Vec::with_capacity(items.len());
            for (n, it) in items.into_iter().enumerate() {
                if it.msg.is_none() && it.sub.is_empty() {
                    rows.push(separator());
                    continue;
                }
                let is_shown = submenu == Some(n);
                if it.sub.is_empty() {
                    let msg = it.msg.expect("an entry has a message");
                    let row = entry(line(marks, it.checked, it.label, it.accel, it.enabled, false), it.enabled.then_some(msg), false);
                    // Pointing at another row closes a submenu beside the menu.
                    rows.push(if inline { row } else { mouse_area(row).on_enter(on_sub(None)).into() });
                } else if inline {
                    let arrow = if is_shown { "\u{2304}" } else { "\u{203a}" };
                    rows.push(entry(line(marks, None, it.label, arrow.into(), true, false), Some(on_sub((!is_shown).then_some(n))), is_shown));
                    if is_shown {
                        full += it.sub.iter().map(height).sum::<f32>();
                        let sub_marks = has_marks(&it.sub);
                        rows.extend(sub_rows(it.sub, sub_marks, true));
                    }
                } else {
                    let open_it = on_sub(Some(n));
                    let row = entry(line(marks, None, it.label, "\u{203a}".into(), true, false), Some(open_it.clone()), is_shown);
                    rows.push(mouse_area(row).on_enter(open_it).into());
                    if is_shown {
                        let sub_full = list_height(&it.sub);
                        let top = heights[..n].iter().sum::<f32>().min(room - sub_full).max(0.0);
                        let sub_marks = has_marks(&it.sub);
                        flyout = Some((top, panel(sub_rows(it.sub, sub_marks, false), sub_full, room)));
                    }
                }
            }
            let mut panels = row::with_capacity(2).align_y(cosmic::iced::Alignment::Start).push(panel(rows, full, room));
            if let Some((top, sub)) = flyout {
                panels = panels.push(column::with_capacity(2).push(widget::Space::new().height(top)).push(sub));
            }
            // Left edge under the title, so a submenu does not move the menu.
            let below = cosmic::iced::Point::new(0.0, TITLE_HEIGHT);
            popover(head).popup(panels).position(widget::popover::Position::Point(below)).on_close(on_open(None)).into()
        } else {
            head.into()
        };
        bar = bar.push(head);
    }
    // In a narrow window the titles continue on a second line.
    a11y::group("Menu bar", bar.wrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_fit_the_window() {
        assert_eq!(room(1080.0), MAX_HEIGHT);
        for h in [300.0, 480.0, 600.0, 720.0] {
            assert!(room(h) + ABOVE <= h && room(h) >= ENTRY_HEIGHT * 3.0, "{h}");
        }
    }

    #[test]
    fn the_mark_column_needs_a_tick() {
        assert!(!has_marks(&[MenuItem::new("a", "", 1), MenuItem::check("b", false, 2)]));
        assert!(has_marks(&[MenuItem::check("b", false, 1), MenuItem::check("c", true, 2)]));
    }

    #[test]
    fn disable_reaches_submenus_and_leaves_the_rest() {
        let mut m = vec![MenuItem::new("a", "", 1), MenuItem::separator(), MenuItem::submenu("s", vec![MenuItem::check("b", true, 1), MenuItem::check("c", true, 2)])];
        disable(&mut m, &|n| *n == 1);
        assert!(!m[0].enabled && m[1].enabled && m[2].enabled);
        assert!(!m[2].sub[0].enabled && m[2].sub[0].checked.is_none());
        assert!(m[2].sub[1].enabled && m[2].sub[1].checked == Some(true));
    }
}
