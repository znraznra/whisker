//! Keyboard shortcuts: which command each key combination runs.
//!
//! `actions()` lists every command that can have a shortcut, with its default.
//! The settings file holds only what the user changed. Typing, moving the caret
//! and the other basic editing keys are not in the list: they stay as they are.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use cosmic::iced::keyboard::{Key, Modifiers, key::Named};

use crate::Cmd;

/// The user's changes: action id to its shortcuts. An empty list means the
/// user removed the shortcut.
pub type Overrides = BTreeMap<String, Vec<String>>;

/// One key combination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The key as shown: "S", "F3", "Up", "+".
    pub key: String,
}

impl Chord {
    /// The combination a key press makes. None for a lone modifier, a key with
    /// no name here, or a press with the Super key (the desktop's own).
    pub fn from_event(key: &Key, mods: Modifiers) -> Option<Self> {
        if mods.logo() {
            return None;
        }
        let key = match key {
            Key::Character(c) => {
                let mut it = c.chars();
                let (Some(ch), None) = (it.next(), it.next()) else { return None };
                match ch {
                    ' ' => "Space".to_owned(),
                    // One physical key on most layouts.
                    '=' => "+".to_owned(),
                    c => c.to_uppercase().collect(),
                }
            }
            Key::Named(n) => named(*n)?,
            Key::Unidentified => return None,
        };
        Some(Self::new(mods.control(), mods.alt(), mods.shift(), key))
    }

    fn new(ctrl: bool, alt: bool, shift: bool, key: String) -> Self {
        // Shift is how many layouts reach a symbol, so it says nothing there.
        let mut chars = key.chars();
        let symbol = matches!((chars.next(), chars.next()), (Some(c), None) if !c.is_alphanumeric());
        Self { ctrl, alt, shift: shift && !symbol, key }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut rest = text.trim();
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        loop {
            if let Some(r) = rest.strip_prefix("Ctrl+") {
                ctrl = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("Alt+") {
                alt = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("Shift+") {
                shift = true;
                rest = r;
            } else {
                break;
            }
        }
        (!rest.is_empty()).then(|| Self::new(ctrl, alt, shift, rest.to_owned()))
    }

    fn is_function_key(&self) -> bool {
        self.key.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok())
    }

    /// Why this combination can't be a shortcut, or None when it can.
    pub fn refusal(&self) -> Option<&'static str> {
        if self.key == "F11" {
            return Some("F11 makes the window full screen.");
        }
        if self.is_function_key() {
            return None;
        }
        if matches!(self.key.as_str(), "Escape" | "Backspace" | "Delete" | "Insert") {
            return Some("This key is part of basic editing. Choose another one.");
        }
        if !self.ctrl && !self.alt {
            return Some("Use Ctrl or Alt with a key, or a function key.");
        }
        let caret = match self.key.as_str() {
            "Left" | "Right" | "Up" | "Down" => {
                (self.ctrl && !self.alt && !(self.shift && matches!(self.key.as_str(), "Up" | "Down"))) || (self.alt && self.shift && !self.ctrl)
            }
            "Home" | "End" => !self.alt,
            _ => false,
        };
        caret.then_some("This combination moves the caret or selects text. Choose another one.")
    }
}

impl std::fmt::Display for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                f.write_str(name)?;
            }
        }
        f.write_str(&self.key)
    }
}

fn named(n: Named) -> Option<String> {
    let name = match n {
        Named::ArrowUp => "Up",
        Named::ArrowDown => "Down",
        Named::ArrowLeft => "Left",
        Named::ArrowRight => "Right",
        Named::PageUp => "PageUp",
        Named::PageDown => "PageDown",
        Named::Home => "Home",
        Named::End => "End",
        Named::Tab => "Tab",
        Named::Enter => "Enter",
        Named::Escape => "Escape",
        Named::Backspace => "Backspace",
        Named::Delete => "Delete",
        Named::Insert => "Insert",
        Named::F1 => "F1",
        Named::F2 => "F2",
        Named::F3 => "F3",
        Named::F4 => "F4",
        Named::F5 => "F5",
        Named::F6 => "F6",
        Named::F7 => "F7",
        Named::F8 => "F8",
        Named::F9 => "F9",
        Named::F10 => "F10",
        Named::F11 => "F11",
        Named::F12 => "F12",
        _ => return None,
    };
    Some(name.to_owned())
}

/// A command that can have a shortcut.
pub struct Action {
    /// The name in the settings file. Never change one that has shipped.
    pub id: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub defaults: &'static [&'static str],
    pub cmd: Cmd,
}

static ACTIONS: LazyLock<Vec<Action>> = LazyLock::new(|| {
    use Cmd::*;
    let a = |group, id, label, defaults, cmd| Action { id, group, label, defaults, cmd };
    vec![
        a("File", "new", "New", &["Ctrl+N"], New),
        a("File", "new-window", "New window", &["Ctrl+Shift+N"], NewWindow),
        a("File", "open", "Open", &["Ctrl+O"], Open),
        a("File", "save", "Save", &["Ctrl+S"], Save),
        a("File", "save-as", "Save as", &["Ctrl+Shift+S"], SaveAs),
        a("File", "reload", "Reload from disk", &[], Reload),
        a("File", "print", "Print", &["Ctrl+P"], Print),
        a("File", "save-pdf", "Save as PDF", &[], SavePdf),
        a("File", "close-tab", "Close tab", &["Ctrl+W"], CloseTab),
        a("File", "exit", "Exit", &[], Exit),
        a("Edit", "undo", "Undo", &["Ctrl+Z"], Undo),
        a("Edit", "redo", "Redo", &["Ctrl+Y", "Ctrl+Shift+Z"], Redo),
        a("Edit", "cut", "Cut", &["Ctrl+X"], Cut),
        a("Edit", "copy", "Copy", &["Ctrl+C"], Copy),
        a("Edit", "paste", "Paste", &["Ctrl+V"], Paste),
        a("Edit", "select-all", "Select all", &["Ctrl+A"], SelectAll),
        a("Edit", "add-next", "Add next match to selection", &["Ctrl+Alt+D"], AddNext),
        a("Edit", "caret-above", "Add caret above", &["Ctrl+Alt+Up"], CaretAbove),
        a("Edit", "caret-below", "Add caret below", &["Ctrl+Alt+Down"], CaretBelow),
        a("Edit", "comment", "Toggle comment", &["Ctrl+Q"], Comment),
        a("Edit", "complete", "Complete word", &["Ctrl+Space"], Complete),
        a("Edit", "upper", "Upper case", &["Ctrl+Shift+U"], Upper),
        a("Edit", "lower", "Lower case", &["Ctrl+U"], Lower),
        a("Edit", "title-case", "Title case", &[], Title),
        a("Edit", "duplicate-line", "Duplicate line", &["Ctrl+D"], Dup),
        a("Edit", "delete-line", "Delete line", &["Ctrl+L"], DelLine),
        a("Edit", "move-up", "Move line up", &["Alt+Up", "Ctrl+Shift+Up"], MoveUp),
        a("Edit", "move-down", "Move line down", &["Alt+Down", "Ctrl+Shift+Down"], MoveDown),
        a("Edit", "join", "Join lines", &["Ctrl+J"], Join),
        a("Edit", "split", "Split long lines", &[], SplitLong),
        a("Edit", "remove-empty", "Remove empty lines", &[], RemoveEmpty),
        a("Edit", "remove-duplicates", "Remove duplicate lines", &[], Dedup),
        a("Edit", "trim", "Trim trailing spaces", &[], Trim),
        a("Edit", "read-only", "Read-only", &[], ToggleReadonly),
        a("Search", "find", "Find", &["Ctrl+F"], Find),
        a("Search", "find-next", "Find next", &["F3"], FindNext),
        a("Search", "find-previous", "Find previous", &["Shift+F3"], FindPrev),
        a("Search", "replace", "Replace", &["Ctrl+H"], Replace),
        a("Search", "find-in-files", "Find in files", &["Ctrl+Shift+F"], Files),
        a("Search", "go-to-line", "Go to line", &["Ctrl+G"], Goto),
        a("Search", "function-list", "Function list", &["Ctrl+Alt+L"], Outline),
        a("Search", "bookmark", "Toggle bookmark", &["Ctrl+F2"], BmToggle),
        a("Search", "next-bookmark", "Next bookmark", &["F2"], BmNext),
        a("Search", "previous-bookmark", "Previous bookmark", &["Shift+F2"], BmPrev),
        a("Search", "clear-bookmarks", "Clear bookmarks", &[], BmClear),
        a("View", "word-wrap", "Word wrap", &[], Wrap),
        a("View", "show-spaces", "Show spaces and tabs", &[], Whitespace),
        a("View", "show-line-endings", "Show line endings", &[], Eols),
        a("View", "line-numbers", "Line numbers", &[], LineNumbers),
        a("View", "current-line", "Current line highlight", &[], HlLine),
        a("View", "minimap", "Minimap", &[], Minimap),
        a("View", "zoom-in", "Zoom in", &["Ctrl++"], ZoomIn),
        a("View", "zoom-out", "Zoom out", &["Ctrl+-"], ZoomOut),
        a("View", "zoom-reset", "Reset zoom", &["Ctrl+0"], ZoomReset),
        a("View", "fold-all", "Fold all", &[], FoldAll),
        a("View", "unfold-all", "Unfold all", &[], UnfoldAll),
        a("Tools", "compare", "Compare with next tab", &[], Compare),
        a("Tools", "clear-comparison", "Clear comparison", &[], ClearCompare),
        a("Tools", "hex-dump", "Hex dump in new tab", &[], HexDump),
        a("Tools", "hex-text", "Hex dump back to text", &[], HexText),
        a("Settings", "preferences", "Preferences", &["Ctrl+,"], Preferences),
        a("Settings", "shortcuts", "Keyboard shortcuts", &[], Shortcuts),
        a("Window", "next-tab", "Next tab", &["Ctrl+Tab", "Ctrl+PageDown"], NextTab),
        a("Window", "previous-tab", "Previous tab", &["Ctrl+Shift+Tab", "Ctrl+PageUp"], PrevTab),
        a("Window", "tab-left", "Move tab left", &[], MoveTabLeft),
        a("Window", "tab-right", "Move tab right", &[], MoveTabRight),
        a("Help", "check-updates", "Check for updates", &[], CheckUpdates),
        a("Help", "about", "About Whisker", &[], About),
    ]
});

pub fn actions() -> &'static [Action] {
    &ACTIONS
}

pub fn action(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// The shortcuts an action has now.
pub fn chords(user: &Overrides, a: &Action) -> Vec<Chord> {
    match user.get(a.id) {
        Some(list) => list.iter().filter_map(|t| Chord::parse(t)).filter(|c| c.refusal().is_none()).collect(),
        None => a.defaults.iter().filter_map(|t| Chord::parse(t)).collect(),
    }
}

/// The command a key combination runs.
pub fn command(user: &Overrides, chord: &Chord) -> Option<Cmd> {
    owner(user, chord).map(|a| a.cmd.clone())
}

/// The action that has this combination.
pub fn owner(user: &Overrides, chord: &Chord) -> Option<&'static Action> {
    // What the user chose wins over a default, for example after an update
    // gives a new command a default the user already took.
    let has = |a: &&Action| chords(user, a).contains(chord);
    ACTIONS.iter().filter(|a| user.contains_key(a.id)).find(has).or_else(|| ACTIONS.iter().find(has))
}

/// The text a menu shows beside a command: its first shortcut, or nothing.
pub fn accel(user: &Overrides, cmd: &Cmd) -> String {
    // These keys do more than one thing, so they are not in the list.
    match cmd {
        Cmd::Indent => return "Tab".into(),
        Cmd::Outdent => return "Shift+Tab".into(),
        Cmd::ClearCarets => return "Esc".into(),
        _ => {}
    }
    ACTIONS.iter().find(|a| a.cmd == *cmd).and_then(|a| chords(user, a).first().map(ToString::to_string)).unwrap_or_default()
}

/// Give `id` this one shortcut, or none, and take it from any other action.
pub fn assign(user: &mut Overrides, id: &str, chord: Option<&Chord>) {
    if let Some(chord) = chord {
        for other in ACTIONS.iter().filter(|a| a.id != id) {
            let mut list = chords(user, other);
            let before = list.len();
            list.retain(|c| c != chord);
            if list.len() != before {
                store(user, other, list);
            }
        }
    }
    if let Some(a) = action(id) {
        store(user, a, chord.cloned().into_iter().collect());
    }
}

/// Put an action back to its default. A default that another action took in the
/// meantime comes back from there.
pub fn reset(user: &mut Overrides, id: &str) {
    let Some(a) = action(id) else { return };
    let defaults: Vec<Chord> = a.defaults.iter().filter_map(|t| Chord::parse(t)).collect();
    for other in ACTIONS.iter().filter(|o| o.id != id) {
        let mut list = chords(user, other);
        let before = list.len();
        list.retain(|c| !defaults.contains(c));
        if list.len() != before {
            store(user, other, list);
        }
    }
    user.remove(id);
}

/// Keep only real changes, so a later default still reaches everyone else.
fn store(user: &mut Overrides, a: &Action, list: Vec<Chord>) {
    let list: Vec<String> = list.iter().map(ToString::to_string).collect();
    if list == a.defaults {
        user.remove(a.id);
    } else {
        user.insert(a.id.to_owned(), list);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(t: &str) -> Chord {
        Chord::parse(t).unwrap()
    }

    #[test]
    fn defaults_are_unique_allowed_and_read_back() {
        let mut seen: Vec<Chord> = Vec::new();
        for a in actions() {
            for t in a.defaults {
                let c = chord(t);
                assert_eq!(c.to_string(), *t);
                assert_eq!(c.refusal(), None, "{t}");
                assert!(!seen.contains(&c), "{t} is used twice");
                seen.push(c);
            }
        }
        for (i, a) in actions().iter().enumerate() {
            assert!(!actions()[..i].iter().any(|b| b.id == a.id || b.cmd == a.cmd), "{} twice", a.id);
        }
    }

    #[test]
    fn events_become_chords() {
        let ev = |k: &str, m| Chord::from_event(&Key::Character(k.into()), m).unwrap().to_string();
        assert_eq!(ev("s", Modifiers::CTRL), "Ctrl+S");
        assert_eq!(ev("S", Modifiers::CTRL | Modifiers::SHIFT), "Ctrl+Shift+S");
        assert_eq!(ev("=", Modifiers::CTRL), "Ctrl++");
        assert_eq!(ev("+", Modifiers::CTRL | Modifiers::SHIFT), "Ctrl++");
        assert_eq!(ev(" ", Modifiers::CTRL), "Ctrl+Space");
        assert_eq!(Chord::from_event(&Key::Named(Named::F3), Modifiers::SHIFT).unwrap().to_string(), "Shift+F3");
        assert!(Chord::from_event(&Key::Named(Named::Control), Modifiers::CTRL).is_none());
        assert!(Chord::from_event(&Key::Character("s".into()), Modifiers::LOGO).is_none());
    }

    #[test]
    fn editing_keys_cannot_be_taken() {
        for t in ["A", "Shift+A", "Enter", "Tab", "Ctrl+Left", "Ctrl+Shift+Right", "Alt+Shift+Up", "Ctrl+Home", "Ctrl+Backspace", "Escape", "F11"] {
            assert!(chord(t).refusal().is_some(), "{t}");
        }
        for t in ["Alt+A", "F5", "Ctrl+Shift+K", "Ctrl+Alt+Left", "Ctrl+Enter"] {
            assert_eq!(chord(t).refusal(), None, "{t}");
        }
    }

    #[test]
    fn assigning_moves_a_shortcut_and_reset_brings_it_back() {
        let mut u = Overrides::new();
        assign(&mut u, "duplicate-line", Some(&chord("Ctrl+S")));
        assert_eq!(command(&u, &chord("Ctrl+S")), Some(Cmd::Dup));
        assert_eq!(command(&u, &chord("Ctrl+D")), None);
        assert_eq!(accel(&u, &Cmd::Save), "");
        assert_eq!(accel(&u, &Cmd::Dup), "Ctrl+S");

        reset(&mut u, "save");
        assert_eq!(command(&u, &chord("Ctrl+S")), Some(Cmd::Save));
        assert_eq!(accel(&u, &Cmd::Dup), "");
        reset(&mut u, "duplicate-line");
        assert!(u.is_empty());
    }

    #[test]
    fn taking_one_of_two_shortcuts_leaves_the_other() {
        let mut u = Overrides::new();
        assign(&mut u, "minimap", Some(&chord("Ctrl+Y")));
        assert_eq!(accel(&u, &Cmd::Redo), "Ctrl+Shift+Z");
        // Setting the default again is no change.
        assign(&mut u, "save", Some(&chord("Ctrl+S")));
        assert!(!u.contains_key("save"));
        // Removing one leaves the action without a shortcut.
        assign(&mut u, "save", None);
        assert_eq!(command(&u, &chord("Ctrl+S")), None);
    }

    #[test]
    fn a_bad_settings_entry_is_ignored() {
        let u = Overrides::from([("save".to_owned(), vec!["A".to_owned(), String::new()]), ("gone".to_owned(), vec!["Ctrl+B".to_owned()])]);
        assert_eq!(command(&u, &chord("A")), None);
        assert_eq!(command(&u, &chord("Ctrl+B")), None);
    }
}
