// SPDX-License-Identifier: GPL-3.0-only
//! Whisker: a text and code editor. Your files stay on this computer: the only
//! network request is the check for a new release (see `update.rs`).

mod about;
mod buffer;
mod diff;
mod hex;
mod keys;
mod outline;
mod prefs;
mod editor;
mod encoding;
mod lang;
mod lineops;
mod menu_bar;
mod print;
mod search;
mod settings;
mod style;
mod update;
mod view;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use cosmic::app::{Settings as AppSettings, Task};
use cosmic::iced::keyboard::{key::Named, Event as KeyEvent, Key, Modifiers};
use cosmic::iced::{Alignment, Length, Size, Subscription};
use cosmic::widget::{self, button, column, container, row, text};
use cosmic::{ApplicationExt, Core, Element};
use menu_bar::MenuItem;
use prefs::PrefPage;
use tracing_subscriber::EnvFilter;

use buffer::{Buffer, Pos};
use editor::{Cfg, Editor, Ev};
use encoding::{Enc, Eol};
use lang::Highlighter;
use lineops::{Case, Indent, SortKind};
use search::Query;
use settings::{SessTab, Session, Settings};
use view::{cell_of, Folds, Rows};

const MAX_BYTES: u64 = 64 * 1024 * 1024;

// ---------------------------------------------------------------- files

#[derive(Debug, Clone)]
struct Loaded {
    path: PathBuf,
    text: String,
    enc: Enc,
    eol: Eol,
    readonly: bool,
    mtime: Option<SystemTime>,
}

/// Local file paths in a `text/uri-list` body (one `file://` URI per line,
/// `#` lines are comments, `%XX` escapes decoded). Other schemes and folders
/// are left out.
fn uri_list_paths(list: &str) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    list.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("file://"))
        // Only local files: an empty host or "localhost". Any other
        // authority names a remote machine and is not a path here.
        .filter_map(|rest| {
            let slash = rest.find('/')?;
            let host = &rest[..slash];
            (host.is_empty() || host.eq_ignore_ascii_case("localhost")).then(|| &rest[slash..])
        })
        .map(|path| {
            let b = path.as_bytes();
            let mut out = Vec::with_capacity(b.len());
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'%' && i + 2 < b.len() {
                    let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                    if let Some(v) = hex {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                }
                out.push(b[i]);
                i += 1;
            }
            PathBuf::from(std::ffi::OsString::from_vec(out))
        })
        .filter(|p| p.is_file())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_go_round_at_both_ends() {
        assert_eq!(next_tab(0, 3, true), 1);
        assert_eq!(next_tab(2, 3, true), 0);
        assert_eq!(next_tab(0, 3, false), 2);
        assert_eq!(next_tab(0, 1, false), 0);
    }

    #[test]
    fn uri_list_decodes_paths_and_skips_the_rest() {
        let dir = std::env::temp_dir().join(format!("whisker-uri-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a b%c.txt");
        std::fs::write(&f, "x").unwrap();
        let enc = f.to_str().unwrap().replace('%', "%25").replace(' ', "%20");
        let list = format!("# comment\r\nfile://{enc}\r\nhttps://example.org/x\r\nfile://localhost{enc}\r\nfile://{}\r\n", dir.display());
        let got = uri_list_paths(&list);
        assert_eq!(got, vec![f.clone(), f.clone()]);
        std::fs::remove_dir_all(&dir).ok();
    }
}

fn read_file(path: &Path, force: Option<Enc>) -> Result<Loaded, String> {
    let name = path.display();
    let meta = std::fs::metadata(path).map_err(|e| format!("Could not open {name}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("{name} is not a regular file."));
    }
    if meta.len() > MAX_BYTES {
        return Err(format!("{name} is too big to open here (over 64 MB)."));
    }
    // Read at most one byte past the limit, so a file that grows after the
    // check above still cannot exhaust memory.
    let mut bytes = Vec::new();
    {
        use std::io::Read;
        let f = std::fs::File::open(path).map_err(|e| format!("Could not open {name}: {e}"))?;
        f.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|e| format!("Could not open {name}: {e}"))?;
    }
    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("{name} is too big to open here (over 64 MB)."));
    }
    if force.is_none() && encoding::looks_binary(&bytes) {
        return Err(format!("{name} does not look like a text file."));
    }
    let enc = force.unwrap_or_else(|| Enc::detect(&bytes));
    let text = enc.decode(&bytes);
    let eol = Eol::detect(&text);
    let readonly = std::fs::OpenOptions::new().write(true).open(path).is_err();
    Ok(Loaded { path: path.to_path_buf(), text, enc, eol, readonly, mtime: meta.modified().ok() })
}

#[derive(Debug, Clone)]
struct SaveFail {
    msg: String,
    denied: bool,
    bytes: Vec<u8>,
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<Option<SystemTime>, SaveFail> {
    use std::io::Write;
    let denied_fail = |e: &std::io::Error| SaveFail {
        msg: format!("Could not save {}: {e}", path.display()),
        denied: e.kind() == std::io::ErrorKind::PermissionDenied,
        bytes: if e.kind() == std::io::ErrorKind::PermissionDenied { bytes.to_vec() } else { Vec::new() },
    };
    // Write to a sibling file and rename it over the target, so a crash or a
    // full disk never leaves a half-written file. A symlink is followed so the
    // link itself stays, and the original permissions are kept.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let existing = std::fs::metadata(&target).ok();
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = target.with_file_name(format!(".{name}.whisker-{}.tmp", std::process::id()));
    let staged = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if let Some(m) = &existing {
            std::fs::set_permissions(&tmp, m.permissions())?;
        }
        std::fs::rename(&tmp, &target)
    })();
    match staged {
        Ok(()) => Ok(std::fs::metadata(&target).and_then(|m| m.modified()).ok()),
        Err(_) => {
            let _ = std::fs::remove_file(&tmp);
            // The folder may be read-only while the file itself is writable.
            match std::fs::write(&target, bytes) {
                Ok(()) => Ok(std::fs::metadata(&target).and_then(|m| m.modified()).ok()),
                Err(e) => Err(denied_fail(&e)),
            }
        }
    }
}

/// Writes through the system's administrator prompt (polkit). The text goes
/// through a private temporary file that is removed afterwards.
fn write_file_admin(path: &Path, bytes: &[u8]) -> Result<Option<SystemTime>, SaveFail> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let fail = |m: String| SaveFail { msg: m, denied: false, bytes: Vec::new() };
    let tmp = std::env::temp_dir().join(format!("whisker-{}.tmp", std::process::id()));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| fail(format!("Could not prepare the save: {e}")))?;
    f.write_all(bytes).map_err(|e| fail(format!("Could not prepare the save: {e}")))?;
    drop(f);
    let st = std::process::Command::new("pkexec")
        .args(["sh", "-c", "cat \"$1\" > \"$2\"", "sh"])
        .arg(&tmp)
        .arg(path)
        .status();
    let _ = std::fs::remove_file(&tmp);
    match st {
        Ok(s) if s.success() => Ok(std::fs::metadata(path).and_then(|m| m.modified()).ok()),
        Ok(_) => Err(fail("The administrator save was cancelled or refused.".into())),
        Err(e) => Err(fail(format!("Could not ask for administrator rights: {e}"))),
    }
}

fn eol_key(e: Eol) -> &'static str {
    match e {
        Eol::Lf => "lf",
        Eol::Crlf => "crlf",
        Eol::Cr => "cr",
    }
}

fn eol_from(k: &str) -> Eol {
    match k {
        "crlf" => Eol::Crlf,
        "cr" => Eol::Cr,
        _ => Eol::Lf,
    }
}

fn eol_short(e: Eol) -> &'static str {
    match e {
        Eol::Lf => "LF",
        Eol::Crlf => "CRLF",
        Eol::Cr => "CR",
    }
}

// ---------------------------------------------------------------- tabs

struct Tab {
    id: u64,
    buf: Buffer,
    path: Option<PathBuf>,
    enc: Enc,
    eol: Eol,
    lang: String,
    hl: RefCell<Highlighter>,
    folds: Folds,
    ranges: Vec<(usize, usize)>,
    ranges_rev: Option<u64>,
    foldable: Vec<usize>,
    rows: Rows,
    marks: Vec<(Pos, Pos)>,
    scroll_x: f32,
    scroll_y: f32,
    want: Option<usize>,
    col_anchor: Option<Pos>,
    /// Where the last column selection left the caret: the anchor above only
    /// counts while the caret is still there.
    col_end: Option<Pos>,
    readonly: bool,
    mtime: Option<SystemTime>,
    indent: Indent,
    untitled: usize,
    /// Extra carets as (anchor, caret); the primary one lives in `buf`.
    extra: Vec<(Pos, Pos)>,
    bookmarks: std::collections::BTreeSet<usize>,
    line_marks: std::collections::BTreeMap<usize, u8>,
}

impl Tab {
    fn new(id: u64, text: &str, path: Option<PathBuf>, enc: Enc, eol: Eol, fallback: Indent, untitled: usize) -> Tab {
        let buf = Buffer::new(text);
        let name = path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let l = lang::detect(&name, buf.line(0));
        let indent = lineops::detect_indent(&buf, fallback);
        let rows = Rows::build(&buf, &Folds::new(), None, indent.width);
        Tab {
            id,
            hl: RefCell::new(Highlighter::new(&l, cosmic::theme::is_dark())),
            buf,
            path,
            enc,
            eol,
            lang: l,
            folds: Folds::new(),
            ranges: Vec::new(),
            ranges_rev: None,
            foldable: Vec::new(),
            rows,
            marks: Vec::new(),
            scroll_x: 0.0,
            scroll_y: 0.0,
            want: None,
            col_anchor: None,
            col_end: None,
            readonly: false,
            mtime: None,
            indent,
            untitled,
            extra: Vec::new(),
            bookmarks: Default::default(),
            line_marks: Default::default(),
        }
    }

    fn name(&self) -> String {
        match &self.path {
            Some(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()),
            None => format!("Untitled {}", self.untitled),
        }
    }

    fn set_lang(&mut self, l: &str) {
        self.lang = l.to_string();
        *self.hl.borrow_mut() = Highlighter::new(l, cosmic::theme::is_dark());
    }

    fn bytes(&self) -> (Vec<u8>, bool) {
        let text = self.buf.text().replace('\n', self.eol.as_str());
        self.enc.encode(&text)
    }
}

// ---------------------------------------------------------------- messages

/// Entries of the right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CtxAction {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl cosmic::widget::menu::Action for CtxAction {
    type Message = Message;
    fn message(&self) -> Message {
        Message::Cmd(match self {
            CtxAction::Undo => Cmd::Undo,
            CtxAction::Redo => Cmd::Redo,
            CtxAction::Cut => Cmd::Cut,
            CtxAction::Copy => Cmd::Copy,
            CtxAction::Paste => Cmd::Paste,
            CtxAction::SelectAll => Cmd::SelectAll,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Cmd {
    New,
    NewWindow,
    Open,
    Save,
    SaveAs,
    Print,
    SavePdf,
    CloseTab,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Indent,
    Outdent,
    Comment,
    Upper,
    Lower,
    Title,
    Dup,
    DelLine,
    MoveUp,
    MoveDown,
    Join,
    SplitLong,
    Sort(u8),
    Dedup,
    RemoveEmpty,
    Trim,
    Find,
    Replace,
    Goto,
    Files,
    Outline,
    HexDump,
    HexText,
    Compare,
    ClearCompare,
    Complete,
    FindNext,
    FindPrev,
    Wrap,
    Whitespace,
    Eols,
    LineNumbers,
    HlLine,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FoldAll,
    UnfoldAll,
    SetEnc(Enc),
    ReopenEnc(Enc),
    ConvertEol(Eol),
    SetLang(String),
    Preferences,
    UseSpaces(bool),
    TabWidth(usize),
    AutoClose,
    AutoIndent,
    NextTab,
    PrevTab,
    MoveTabLeft,
    MoveTabRight,
    Reload,
    ToggleReadonly,
    OpenRecent(String),
    ClearRecent,
    About,
    Shortcuts,
    AddNext,
    CaretAbove,
    CaretBelow,
    ClearCarets,
    BmToggle,
    BmNext,
    BmPrev,
    BmClear,
    BmDelete,
    BmCopy,
    Minimap,
    CheckUpdates,
}

impl Cmd {
    /// The command works on the file in front, so it does nothing (and its
    /// menu entry is off) while the Preferences tab is in front.
    fn needs_file(&self) -> bool {
        use Cmd::*;
        !matches!(
            self,
            New | NewWindow | Open | OpenRecent(_) | ClearRecent | CloseTab | Exit | NextTab | PrevTab | Preferences | About | Shortcuts | CheckUpdates
                | Wrap | Whitespace | Eols | LineNumbers | HlLine | Minimap | ZoomIn | ZoomOut | ZoomReset
                | UseSpaces(_) | TabWidth(_) | AutoClose | AutoIndent
        )
    }
}

#[derive(Debug, Clone)]
enum Message {
    Key(Key, Modifiers, Option<String>),
    Ed(Ev),
    Menu(Option<usize>),
    SubMenu(Option<usize>),
    Cmd(Cmd),
    Surface(cosmic::surface::Action<Message>),
    SelectTab(usize),
    /// The wheel over the tabs moves them sideways.
    TabScroll(f32),
    /// The press (not the release) on a tab, which arms the drag to reorder.
    ArmDrag(usize),
    CloseTab(usize),
    Picked(Vec<PathBuf>),
    /// Files dropped on the window (a `text/uri-list` body).
    Dropped(Vec<u8>),
    /// The pointer moved onto tab `i` while a tab is being dragged.
    DragOver(usize),
    /// The mouse button went up: the tab drag is over.
    DragEnd,
    Opened(Vec<Result<Loaded, String>>, Option<usize>),
    Reloaded(u64, u64, Result<Loaded, String>),
    SavePicked(u64, Option<PathBuf>, bool),
    /// Printers from `lpstat`, and the default one.
    Printers(Vec<String>, Option<String>),
    PickPrinter(String),
    Copies(i32),
    PrintRun,
    PdfPicked(Option<PathBuf>, (String, String, usize)),
    /// Result of printing or writing a PDF; the string says what happened.
    PrintDone(Result<String, String>),
    Saved { id: u64, path: PathBuf, close: bool, lossy: bool, rev: u64, enc: Enc, eol: Eol, result: Result<Option<SystemTime>, SaveFail> },
    PromptLossySave,
    AskLossy(u64, PathBuf, bool),
    Pasted(Option<String>),
    Tick,
    FindText(String),
    ReplText(String),
    GotoText(String),
    SelectPrefs,
    PrefsPage(PrefPage),
    ClosePrefs,
    PickScheme(usize),
    PickFont(usize),
    LineHeight(String),
    StyleColor(&'static str, String),
    OpenPicker(&'static str),
    Picker(widget::color_picker::ColorPickerUpdate),
    KeyFilter(String),
    KeyRecord(&'static str),
    KeySave,
    KeyCancel,
    KeyRemove(&'static str),
    KeyReset(&'static str),
    KeyResetAll,
    CheckAtStart(bool),
    CheckUpdates,
    Updated(update::State),
    OpenReleases,
    ReleasesOpened(bool),
    CloseAbout,
    Noop,
    FilesFilter(String),
    ToggleCase,
    ToggleWord,
    ToggleRegex,
    FindNext,
    FindPrev,
    ReplaceOne,
    ReplaceAll,
    GotoSubmit,
    FilesRun,
    FilesHits(Vec<search::FileHit>),
    OpenHit(usize),
    OutlineJump(usize),
    CompletePick(String),
    ClosePanel,
    PromptSave,
    PromptDiscard,
    PromptCancel,
    PromptAdmin,
    CloseWindow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Panel {
    None,
    Find,
    Replace,
    Goto,
    Files,
    Outline,
    Complete,
    Print,
}

enum Prompt {
    CloseTab(u64),
    Quit,
    Reload(u64),
    Info(String, String),
    Admin { id: u64, path: PathBuf, bytes: Vec<u8>, close: bool, lossy: bool, rev: u64, enc: Enc, eol: Eol },
    /// The chosen encoding cannot store every character: ask before writing.
    Lossy { id: u64, path: PathBuf, close: bool },
}

/// Below this window width the panels put their fields above their buttons, and
/// the status bar shows less.
const NARROW: f32 = 700.0;
/// Below this window width the text needs the room of the minimap.
const MINIMAP_MIN: f32 = 480.0;
const START_SIZE: Size = Size::new(1000.0, 700.0);

struct App {
    core: Core,
    settings: Settings,
    tabs: Vec<Tab>,
    active: usize,
    /// Index of the tab being dragged along the strip, if any.
    drag_tab: Option<usize>,
    next_id: u64,
    next_untitled: usize,
    menu: Option<usize>,
    submenu: Option<usize>,
    /// The main window's size, for the layouts that depend on it.
    window: Size,
    tabs_id: widget::Id,
    /// The Preferences page, to show each page from its top.
    prefs_id: widget::Id,
    panel: Panel,
    q: Query,
    repl: String,
    goto: String,
    printers: Vec<String>,
    printer: Option<String>,
    copies: u32,
    files_filter: String,
    hits: Vec<search::FileHit>,
    status: String,
    prompt: Option<Prompt>,
    /// Paths with a save in flight, so two saves of one file never overlap.
    saving: std::cell::RefCell<std::collections::HashSet<PathBuf>>,
    overwrite: bool,
    vp: (usize, usize, f32),
    lock: Option<std::fs::File>,
    last_title: String,
    last_session: Vec<(u64, u64)>,
    find_id: widget::Id,
    goto_id: widget::Id,
    line_height_text: String,
    /// The page of the Preferences tab, while that tab is open. It is not in
    /// `tabs`, so the session and the save prompts only see files.
    prefs: Option<PrefPage>,
    /// The Preferences tab is in front, not the file in `active`.
    prefs_front: bool,
    /// The colour picker that is open in Preferences.
    picker: Option<prefs::Picker>,
    /// The shortcut the user is changing. It takes every key press.
    recording: Option<prefs::Recording>,
    key_filter: String,
    update: update::State,
    /// The About window is open.
    about: bool,
    files_id: widget::Id,
}

/// Start of the word before the caret, and that word.
fn complete_prefix(t: &Tab) -> (Pos, String) {
    let c = t.buf.caret;
    let line: Vec<char> = t.buf.line(c.line).chars().collect();
    let end = c.col.min(line.len());
    let mut a = end;
    while a > 0 && (line[a - 1].is_alphanumeric() || line[a - 1] == '_') {
        a -= 1;
    }
    (Pos::new(c.line, a), line[a..end].iter().collect())
}

/// The tab after or before `cur` of `count` tabs, going round at the ends.
fn next_tab(cur: usize, count: usize, forward: bool) -> usize {
    (cur + if forward { 1 } else { count - 1 }) % count
}

fn line_h(font: f32, factor: f32) -> f32 {
    (font * factor).round().max(font)
}

fn clip_write(s: String) -> Task<Message> {
    cosmic::iced::clipboard::write::<cosmic::Action<Message>>(s)
}

impl App {
    fn indent_default(&self) -> Indent {
        Indent { use_spaces: self.settings.use_spaces, width: self.settings.tab_width }
    }

    fn new_tab(&mut self, text: &str, path: Option<PathBuf>, enc: Enc, eol: Eol) -> usize {
        self.next_id += 1;
        let un = if path.is_none() {
            self.next_untitled += 1;
            self.next_untitled
        } else {
            0
        };
        let t = Tab::new(self.next_id, text, path, enc, eol, self.indent_default(), un);
        self.tabs.push(t);
        self.tabs.len() - 1
    }

    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn cfg(&self, t: &Tab) -> Cfg {
        Cfg {
            font_size: self.settings.font_size,
            tab: t.indent.width,
            show_ws: self.settings.show_ws,
            show_eol: self.settings.show_eol,
            wrap: self.settings.wrap,
            line_numbers: self.settings.line_numbers,
            hl_line: self.settings.hl_line,
            eol_text: eol_short(t.eol),
            scheme: self.settings.scheme.clone(),
            styles: self.settings.styles.clone(),
            font_family: self.settings.font_family.clone(),
            line_height: self.settings.line_height,
        }
    }

    /// Rebuilds what the active tab shows after anything changed.
    fn refresh(&mut self) {
        let wrap = self.settings.wrap;
        let cols = self.vp.0;
        let t = &mut self.tabs[self.active];
        let rev = t.buf.revision as u64;
        if t.ranges_rev != Some(rev) {
            t.ranges = lineops::fold_ranges(&t.buf);
            t.foldable = t.ranges.iter().map(|r| r.0).collect();
            t.ranges_rev = Some(rev);
            let ranges = &t.ranges;
            t.folds.retain(|s, e| ranges.contains(&(*s, *e)));
        }
        let wrap_cells = if wrap { Some(cols.max(10)) } else { None };
        t.rows = Rows::build(&t.buf, &t.folds, wrap_cells, t.indent.width);
        t.marks.clear();
        if matches!(self.panel, Panel::Find | Panel::Replace) && !self.q.text.is_empty() {
            if let Ok(Some(re)) = self.q.compile() {
                t.marks = search::all_matches(&t.buf, &re, 3000)
                    .into_iter()
                    .map(|m| (Pos::new(m.line, m.start), Pos::new(m.line, m.end)))
                    .collect();
            }
        }
    }

    fn max_scroll(&self, t: &Tab) -> f32 {
        let lh = line_h(self.settings.font_size, self.settings.line_height);
        (t.rows.len().saturating_sub(1)) as f32 * lh
    }

    fn ensure_visible(&mut self) {
        let lh = line_h(self.settings.font_size, self.settings.line_height);
        let (cols, vrows, cw) = self.vp;
        let wrap = self.settings.wrap;
        let t = &mut self.tabs[self.active];
        let row = t.rows.row_of(t.buf.caret, &t.buf);
        let top = (t.scroll_y / lh).floor() as usize;
        if row < top {
            t.scroll_y = row as f32 * lh;
        } else if vrows > 0 && row >= top + vrows {
            t.scroll_y = (row + 1 - vrows) as f32 * lh;
        }
        if wrap {
            t.scroll_x = 0.0;
        } else {
            let cell = cell_of(t.buf.line(t.buf.caret.line), t.buf.caret.col, t.indent.width) as f32;
            let left = t.scroll_x / cw.max(1.0);
            if cell < left {
                t.scroll_x = cell * cw;
            } else if cell + 1.0 > left + cols as f32 {
                t.scroll_x = (cell + 1.0 - cols as f32) * cw;
            }
        }
    }

    fn selection_line_span(&self) -> bool {
        let (a, b) = self.tabs[self.active].buf.selection();
        a.line != b.line
    }

    /// Runs an edit on the active tab unless it is read-only.
    fn edit(&mut self, f: impl FnOnce(&mut Tab, &Settings)) {
        self.tabs[self.active].extra.clear();
        self.edit_keep(f);
    }

    /// Like `edit`, but leaves the extra carets alone (the closure owns them).
    fn edit_keep(&mut self, f: impl FnOnce(&mut Tab, &Settings)) {
        let t = &mut self.tabs[self.active];
        if t.readonly {
            self.status = "This file is read-only. Use Edit, Read-only to unlock it.".into();
            return;
        }
        let first = t.extra.iter().flat_map(|e| [e.0.line, e.1.line]).chain([t.buf.selection().0.line]).min().unwrap_or(0);
        t.hl.borrow_mut().invalidate(first);
        t.want = None;
        t.buf.break_undo();
        let (lines0, start) = (t.buf.line_count(), first);
        f(t, &self.settings);
        t.buf.break_undo();
        let lines1 = t.buf.line_count();
        if lines1 != lines0 && !t.bookmarks.is_empty() {
            let d = lines1 as isize - lines0 as isize;
            t.bookmarks = t
                .bookmarks
                .iter()
                .filter_map(|&b| {
                    if b <= start {
                        Some(b)
                    } else if d < 0 && b as isize <= start as isize - d {
                        None
                    } else {
                        Some((b as isize + d).max(0) as usize)
                    }
                })
                .collect();
        }
    }

    fn edit_all(&mut self, f: impl FnOnce(&mut Tab, &Settings)) {
        self.edit(|t, s| {
            f(t, s);
            t.hl.borrow_mut().invalidate(0);
        });
    }

    fn type_text(&mut self, s: &str) {
        let auto = self.settings.auto_close;
        let over = self.overwrite;
        self.edit_multi(|t, _| {
            for ch in s.chars() {
                if auto && s.chars().count() == 1 && !t.buf.has_selection() {
                    if lineops::is_overtype(&t.buf, ch) {
                        t.buf.move_right(false);
                        continue;
                    }
                    if let Some(pair) = lineops::auto_close(&t.buf, ch) {
                        t.buf.insert(&pair);
                        t.buf.move_left(false);
                        continue;
                    }
                }
                if over && !t.buf.has_selection() {
                    let c = t.buf.caret;
                    if c.col < t.buf.line_len(c.line) {
                        t.buf.select_range(c, Pos::new(c.line, c.col + 1));
                    }
                }
                t.buf.insert(&ch.to_string());
            }
            t.buf.break_undo();
        });
    }

    fn enter(&mut self) {
        let ai = self.settings.auto_indent;
        self.edit_multi(|t, _| {
            if ai {
                let (txt, n) = lineops::newline_text(&t.buf, t.indent);
                let total = txt.chars().count();
                t.buf.insert(&txt);
                for _ in 0..total.saturating_sub(n) {
                    t.buf.move_left(false);
                }
            } else {
                t.buf.insert("\n");
            }
        });
    }

    fn tab_key(&mut self, back: bool) {
        let multi = self.selection_line_span() || !self.tabs[self.active].extra.is_empty() && back;
        // Lines already (out)dented by another caret in this pass.
        let mut done: Vec<(usize, usize)> = Vec::new();
        self.edit_multi(|t, _| {
            if multi || back {
                let r = lineops::selected_lines(&t.buf);
                if done.iter().any(|d| r.0 <= d.1 && d.0 <= r.1) {
                    return;
                }
                done.push(r);
                lineops::indent_lines(&mut t.buf, t.indent, back);
            } else if t.indent.use_spaces {
                let c = t.buf.caret;
                let x = cell_of(t.buf.line(c.line), c.col, t.indent.width);
                let n = t.indent.width - x % t.indent.width;
                t.buf.insert(&" ".repeat(n));
            } else {
                t.buf.insert("\t");
            }
        });
    }

    fn all_selected_text(t: &Tab) -> String {
        let mut v: Vec<(Pos, String)> = Vec::new();
        for &(a, c) in &t.extra {
            v.push((a.min(c), t.buf.slice(a.min(c), a.max(c))));
        }
        v.push((t.buf.selection().0, t.buf.selected_text()));
        v.sort_by_key(|x| x.0);
        let rows: Vec<String> = v.into_iter().map(|x| x.1).collect();
        // Empty carets keep their (empty) row, so rows stay in step with carets.
        if rows.iter().all(|r| r.is_empty()) {
            String::new()
        } else {
            rows.join("\n")
        }
    }

    fn nav(&mut self, key: Named, ctrl: bool, shift: bool) -> bool {
        let page = self.vp.1.max(2) as isize - 1;
        let t = &mut self.tabs[self.active];
        let is_nav = matches!(
            key,
            Named::ArrowUp | Named::ArrowDown | Named::PageUp | Named::PageDown | Named::ArrowLeft | Named::ArrowRight | Named::Home | Named::End
        );
        if !is_nav {
            return false;
        }
        if t.extra.is_empty() {
            return Self::nav_one(t, page, key, ctrl, shift);
        }
        let mut sels = t.extra.clone();
        sels.push((t.buf.anchor, t.buf.caret));
        let mut out = Vec::with_capacity(sels.len());
        for (a, c) in sels {
            t.buf.select_range(a, c);
            t.want = None;
            Self::nav_one(t, page, key, ctrl, shift);
            out.push((t.buf.anchor, t.buf.caret));
        }
        Self::set_selections(t, out);
        true
    }

    /// Merges overlapping or identical selections into their union. The last
    /// of `sels` is the primary caret; the result keeps the one that holds it last.
    fn merge_selections(sels: Vec<(Pos, Pos)>) -> Vec<(Pos, Pos)> {
        let n = sels.len();
        let mut items: Vec<(Pos, Pos, (Pos, Pos), bool)> =
            sels.into_iter().enumerate().map(|(i, s)| (s.0.min(s.1), s.0.max(s.1), s, i + 1 == n)).collect();
        items.sort_by_key(|x| (x.0, x.1));
        // lo, hi, original, holds the primary, was merged
        let mut out: Vec<(Pos, Pos, (Pos, Pos), bool, bool)> = Vec::new();
        for it in items {
            if let Some(l) = out.last_mut() {
                if it.0 < l.1 || it.0 == l.0 {
                    l.1 = l.1.max(it.1);
                    l.3 |= it.3;
                    l.4 = true;
                    continue;
                }
            }
            out.push((it.0, it.1, it.2, it.3, false));
        }
        let mut res = Vec::new();
        let mut prim = None;
        for o in out {
            let s = if o.4 { (o.0, o.1) } else { o.2 };
            if o.3 {
                prim = Some(s);
            } else {
                res.push(s);
            }
        }
        res.extend(prim);
        res
    }

    /// Makes `sels` the selections of the tab: the last one is the primary
    /// caret, overlapping or identical ones are merged into their union.
    fn set_selections(t: &mut Tab, sels: Vec<(Pos, Pos)>) {
        let mut m = Self::merge_selections(sels);
        let prim = m.pop().unwrap_or((t.buf.anchor, t.buf.caret));
        t.buf.select_range(prim.0, prim.1);
        t.extra = m;
    }

    /// Chars from `p` to the end of the document.
    fn dist_to_end(b: &Buffer, p: Pos) -> usize {
        let mut d = b.line_len(p.line) - p.col.min(b.line_len(p.line));
        for l in p.line + 1..b.line_count() {
            d += b.line_len(l) + 1;
        }
        d
    }

    /// The position `d` chars before the end of the document.
    fn pos_from_end(b: &Buffer, mut d: usize) -> Pos {
        let mut l = b.line_count() - 1;
        loop {
            let n = b.line_len(l);
            if d <= n {
                return Pos::new(l, n - d);
            }
            if l == 0 {
                return Pos::new(0, 0);
            }
            d -= n + 1;
            l -= 1;
        }
    }

    /// Selects the cells between `a` and `p` on every line in between.
    fn column_select(t: &mut Tab, a: Pos, p: Pos) {
        let tab = t.indent.width;
        let xa = cell_of(t.buf.line(a.line), a.col, tab);
        let xp = cell_of(t.buf.line(p.line), p.col, tab);
        let (lo, hi) = (xa.min(xp), xa.max(xp));
        let (l0, l1) = (a.line.min(p.line), a.line.max(p.line));
        let mut sels = Vec::new();
        for l in l0..=l1 {
            let line = t.buf.line(l);
            let c1 = view::col_at_cell(line, lo, tab);
            let c2 = view::col_at_cell(line, hi, tab);
            let (an, ca) = if xp >= xa { (c1, c2) } else { (c2, c1) };
            sels.push((l, Pos::new(l, an), Pos::new(l, ca)));
        }
        let prim_i = sels.iter().position(|s| s.0 == p.line).unwrap_or(0);
        let prim = sels.remove(prim_i);
        t.want = None;
        t.buf.select_range(prim.1, prim.2);
        t.extra = sels.into_iter().map(|s| (s.1, s.2)).collect();
        t.col_end = Some(t.buf.caret);
    }

    fn add_caret_vertical(&mut self, d: isize) {
        let t = &mut self.tabs[self.active];
        let c = t.buf.caret;
        let nl = c.line as isize + d;
        if nl < 0 || nl as usize >= t.buf.line_count() {
            return;
        }
        let tab = t.indent.width;
        let x = cell_of(t.buf.line(c.line), c.col, tab);
        let nl = nl as usize;
        let col = view::col_at_cell(t.buf.line(nl), x, tab);
        let prim = (t.buf.anchor, t.buf.caret);
        t.extra.push(prim);
        t.buf.set_caret(Pos::new(nl, col), false);
    }

    /// Ctrl+Alt+D: select the word, then add the next match as another caret.
    fn add_next_match(&mut self) {
        let t = &mut self.tabs[self.active];
        if !t.buf.has_selection() {
            let c = t.buf.caret;
            t.buf.select_word_at(c);
            return;
        }
        let needle = t.buf.selected_text();
        if needle.is_empty() || needle.contains('\n') {
            return;
        }
        let nlen = needle.chars().count();
        let (_, end) = t.buf.selection();
        // search from the end of the latest selection, then wrap
        let from = t.extra.iter().map(|e| e.0.max(e.1)).chain([end]).max().unwrap_or(end);
        let line_find = |t: &Tab, l: usize, from_col: usize| -> Option<usize> {
            let line = t.buf.line(l);
            let chars: Vec<char> = line.chars().collect();
            let n: Vec<char> = needle.chars().collect();
            if chars.len() < n.len() {
                return None;
            }
            (from_col..=chars.len() - n.len()).find(|&i| chars[i..i + n.len()] == n[..])
        };
        let total = t.buf.line_count();
        let mut hit = None;
        for k in 0..=total {
            let l = (from.line + k) % total;
            let mut start = if k == 0 { from.col } else { 0 };
            while let Some(c) = line_find(t, l, start) {
                let at = Pos::new(l, c);
                // skip matches that are already carets, and go on along the line
                let taken = t.extra.iter().chain([&(t.buf.anchor, t.buf.caret)]).any(|e| e.0.min(e.1) == at);
                if !taken {
                    hit = Some(at);
                    break;
                }
                start = c + 1;
            }
            if hit.is_some() {
                break;
            }
        }
        if let Some(at) = hit {
            let prim = (t.buf.anchor, t.buf.caret);
            t.extra.push(prim);
            t.buf.select_range(at, Pos::new(at.line, at.col + nlen));
        }
    }

    /// Runs an edit once per caret (bottom to top so earlier carets keep
    /// their place). With a single caret it is a plain edit.
    fn edit_multi(&mut self, mut f: impl FnMut(&mut Tab, &Settings)) {
        if self.tabs[self.active].extra.is_empty() {
            return self.edit(f);
        }
        self.edit_keep(|t, s| {
            let mut sels = t.extra.clone();
            sels.push((t.buf.anchor, t.buf.caret));
            // Overlapping or identical targets would be edited twice: merge them first.
            let sels = Self::merge_selections(sels);
            let mut order: Vec<usize> = (0..sels.len()).collect();
            order.sort_by_key(|&i| std::cmp::Reverse(sels[i].0.min(sels[i].1)));
            t.buf.begin_join();
            let mut out = vec![(0usize, 0usize); sels.len()];
            for i in order {
                let (a, c) = sels[i];
                t.buf.select_range(a, c);
                f(t, s);
                out[i] = (Self::dist_to_end(&t.buf, t.buf.anchor), Self::dist_to_end(&t.buf, t.buf.caret));
            }
            t.buf.end_join();
            let res: Vec<(Pos, Pos)> = out.iter().map(|&(a, c)| (Self::pos_from_end(&t.buf, a), Self::pos_from_end(&t.buf, c))).collect();
            Self::set_selections(t, res);
        });
    }

    fn nav_one(t: &mut Tab, page: isize, key: Named, ctrl: bool, shift: bool) -> bool {
        t.buf.break_undo();
        let vertical = |t: &mut Tab, d: isize| {
            let x = *t.want.get_or_insert_with(|| {
                let c = t.buf.caret;
                let r = t.rows.rows[t.rows.row_of(c, &t.buf)];
                let line = t.buf.line(c.line);
                cell_of(line, c.col, t.indent.width).saturating_sub(cell_of(line, r.from, t.indent.width))
            });
            if let Some(p) = t.rows.step(&t.buf, t.buf.caret, d, x, t.indent.width) {
                t.buf.set_caret(p, shift);
            } else if d < 0 {
                t.buf.move_doc_start(shift);
            } else {
                t.buf.move_doc_end(shift);
            }
        };
        match key {
            Named::ArrowUp => vertical(t, -1),
            Named::ArrowDown => vertical(t, 1),
            Named::PageUp => vertical(t, -page),
            Named::PageDown => vertical(t, page),
            Named::ArrowLeft => {
                t.want = None;
                if ctrl { t.buf.move_word(-1, shift) } else { t.buf.move_left(shift) }
            }
            Named::ArrowRight => {
                t.want = None;
                if ctrl { t.buf.move_word(1, shift) } else { t.buf.move_right(shift) }
            }
            Named::Home => {
                t.want = None;
                if ctrl { t.buf.move_doc_start(shift) } else { t.buf.move_home(shift) }
            }
            Named::End => {
                t.want = None;
                if ctrl { t.buf.move_doc_end(shift) } else { t.buf.move_end(shift) }
            }
            _ => return false,
        }
        true
    }

    // ------------------------------------------------------------ files

    fn open_dialog(&self) -> Task<Message> {
        Task::future(async move {
            let r = cosmic::dialog::file_chooser::open::Dialog::new().title("Open").open_files().await;
            let v: Vec<PathBuf> = match r {
                Ok(resp) => resp.urls().iter().filter_map(|u| u.to_file_path().ok()).collect(),
                Err(_) => Vec::new(),
            };
            cosmic::Action::App(Message::Picked(v))
        })
    }

    fn open_paths(&self, paths: Vec<PathBuf>, goto: Option<usize>) -> Task<Message> {
        Task::future(async move {
            let r = tokio::task::spawn_blocking(move || paths.iter().map(|p| read_file(p, None)).collect::<Vec<_>>())
                .await
                .unwrap_or_default();
            cosmic::Action::App(Message::Opened(r, goto))
        })
    }

    fn save_as_dialog(&self, id: u64, close: bool) -> Task<Message> {
        let name = self.tab_index(id).map(|i| self.tabs[i].name()).unwrap_or_default();
        Task::future(async move {
            let r = cosmic::dialog::file_chooser::save::Dialog::new().title("Save as".to_string()).file_name(name.to_string()).save_file().await;
            let p = r.ok().and_then(|r| r.url().and_then(|u| u.to_file_path().ok()));
            cosmic::Action::App(Message::SavePicked(id, p, close))
        })
    }

    fn pdf_dialog(&self) -> Task<Message> {
        // The text is taken now, so the file holds what was on screen when the
        // user chose Save as PDF, whatever happens to the tab while the dialog is open.
        let job = self.pdf_job();
        let stem = Path::new(&self.tabs[self.active].name()).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
        Task::future(async move {
            let r = cosmic::dialog::file_chooser::save::Dialog::new().title("Save as PDF".to_string()).file_name(format!("{stem}.pdf")).save_file().await;
            let p = r.ok().and_then(|r| r.url().and_then(|u| u.to_file_path().ok()));
            cosmic::Action::App(Message::PdfPicked(p, job))
        })
    }

    /// The current tab as PDF bytes plus its title, made off the UI thread.
    fn pdf_job(&self) -> (String, String, usize) {
        let t = &self.tabs[self.active];
        (t.buf.text(), t.name().to_string(), t.indent.width)
    }

    fn save_tab(&self, id: u64, close: bool) -> Task<Message> {
        let Some(i) = self.tab_index(id) else { return Task::none() };
        match &self.tabs[i].path {
            Some(p) => self.write_task(id, p.clone(), close),
            None => self.save_as_dialog(id, close),
        }
    }

    fn write_task(&self, id: u64, path: PathBuf, close: bool) -> Task<Message> {
        self.write_task_ex(id, path, close, false)
    }

    /// Writes the tab to `path`. A save that would replace characters the
    /// encoding cannot hold asks first, unless `allow_lossy` is set.
    fn write_task_ex(&self, id: u64, path: PathBuf, close: bool, allow_lossy: bool) -> Task<Message> {
        let Some(i) = self.tab_index(id) else { return Task::none() };
        let (bytes, lossy) = self.tabs[i].bytes();
        let (rev, enc, eol) = (self.tabs[i].buf.revision, self.tabs[i].enc, self.tabs[i].eol);
        if lossy && !allow_lossy {
            return Task::done(cosmic::Action::App(Message::AskLossy(id, path, close)));
        }
        // Two saves of one file at once could finish in either order.
        if !self.saving.borrow_mut().insert(path.clone()) {
            let result = Err(SaveFail { msg: format!("{} is still being saved. Try again in a moment.", path.display()), denied: false, bytes: Vec::new() });
            return Task::done(cosmic::Action::App(Message::Saved { id, path, close, lossy: false, rev, enc, eol, result }));
        }
        Task::future(async move {
            let p = path.clone();
            let result = tokio::task::spawn_blocking(move || write_file(&p, &bytes))
                .await
                .unwrap_or_else(|e| Err(SaveFail { msg: e.to_string(), denied: false, bytes: Vec::new() }));
            cosmic::Action::App(Message::Saved { id, path, close, lossy, rev, enc, eol, result })
        })
    }

    fn close_tab_id(&mut self, id: u64) {
        let Some(i) = self.tab_index(id) else { return };
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.new_tab("", None, Enc::Utf8, Eol::Lf);
        }
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        } else if i < self.active {
            self.active -= 1;
        }
    }

    /// Go to the next or previous tab. Preferences is the last one.
    fn step_tab(&mut self, forward: bool) {
        let files = self.tabs.len();
        let cur = if self.prefs_front { files } else { self.active };
        let to = next_tab(cur, files + usize::from(self.prefs.is_some()), forward);
        self.prefs_front = to == files;
        if to < files {
            self.active = to;
        }
    }

    fn request_close(&mut self, i: usize) {
        let t = &self.tabs[i];
        if t.buf.is_modified() {
            self.prompt = Some(Prompt::CloseTab(t.id));
        } else {
            let id = t.id;
            self.close_tab_id(id);
        }
    }

    fn session(&self) -> Session {
        Session {
            tabs: self
                .tabs
                .iter()
                .map(|t| SessTab {
                    path: t.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
                    text: if t.buf.is_modified() || t.path.is_none() { Some(t.buf.text()) } else { None },
                    enc: settings::enc_key(t.enc),
                    eol: eol_key(t.eol).into(),
                    lang: t.lang.clone(),
                    line: t.buf.caret.line,
                    col: t.buf.caret.col,
                    scroll_y: t.scroll_y,
                })
                .collect(),
            active: self.active,
        }
    }

    fn save_session_if_changed(&mut self, force: bool) -> bool {
        if self.lock.is_none() {
            return true;
        }
        let key: Vec<(u64, u64)> = self.tabs.iter().map(|t| (t.id, t.buf.revision as u64)).chain([(0, self.active as u64)]).collect();
        if force || key != self.last_session {
            match settings::save_session(&self.session()) {
                Ok(()) => self.last_session = key,
                Err(e) => {
                    self.status = format!("Could not save the session: {e}");
                    return false;
                }
            }
        }
        true
    }

    fn restore(&mut self, sess: Session) {
        for st in sess.tabs {
            let enc = settings::enc_from_key(&st.enc);
            let eol = eol_from(&st.eol);
            let idx = match &st.path {
                Some(p) => {
                    let path = PathBuf::from(p);
                    match read_file(&path, None) {
                        Ok(l) => {
                            let i = self.new_tab(&l.text, Some(path), l.enc, l.eol);
                            self.tabs[i].readonly = l.readonly;
                            self.tabs[i].mtime = l.mtime;
                            if let Some(txt) = &st.text {
                                self.tabs[i].buf.replace_all(txt);
                            }
                            Some(i)
                        }
                        Err(_) => st.text.as_ref().map(|txt| {
                            let i = self.new_tab("", Some(path), enc, eol);
                            self.tabs[i].buf.replace_all(txt);
                            i
                        }),
                    }
                }
                None => Some(self.new_tab(st.text.as_deref().unwrap_or(""), None, enc, eol)),
            };
            if let Some(i) = idx {
                let t = &mut self.tabs[i];
                t.enc = if st.path.is_some() && st.text.is_none() { t.enc } else { enc };
                if !st.lang.is_empty() {
                    t.set_lang(&st.lang);
                }
                let p = t.buf.clamp(Pos::new(st.line, st.col));
                t.buf.set_caret(p, false);
                t.scroll_y = st.scroll_y.max(0.0);
            }
        }
        self.active = sess.active.min(self.tabs.len().saturating_sub(1));
    }

    // ------------------------------------------------------------ search

    fn compile(&mut self) -> Option<regex::Regex> {
        match self.q.compile() {
            Ok(Some(re)) => Some(re),
            Ok(None) => None,
            Err(e) => {
                self.status = e;
                None
            }
        }
    }

    fn find(&mut self, forward: bool, incremental: bool) {
        let Some(re) = self.compile() else { return };
        let t = &mut self.tabs[self.active];
        let (a, b) = t.buf.selection();
        let from = if forward && !incremental { b } else { a };
        match search::find(&t.buf, &re, from, forward) {
            Some(m) => {
                t.buf.select_range(Pos::new(m.line, m.start), Pos::new(m.line, m.end));
                self.status = format!("{} matches", search::count_all(&t.buf, &re));
            }
            None => self.status = "No matches".into(),
        }
    }

    fn replace_one(&mut self) {
        let Some(re) = self.compile() else { return };
        if self.tabs[self.active].readonly {
            self.status = "This file is read-only.".into();
            return;
        }
        let with = self.repl.clone();
        let regex = self.q.regex;
        let t = &mut self.tabs[self.active];
        let (a, b) = t.buf.selection();
        if let Some(m) = search::find(&t.buf, &re, a, true) {
            if Pos::new(m.line, m.start) == a && Pos::new(m.line, m.end) == b {
                let r = search::replacement_for(&re, t.buf.line(m.line), m, &with, regex);
                t.hl.borrow_mut().invalidate(a.line);
                t.buf.break_undo();
                t.buf.replace_selection(&r);
                t.buf.break_undo();
            }
        }
        self.find(true, false);
    }

    fn replace_all(&mut self) {
        let Some(re) = self.compile() else { return };
        if self.tabs[self.active].readonly {
            self.status = "This file is read-only.".into();
            return;
        }
        let with = self.repl.clone();
        let regex = self.q.regex;
        let t = &mut self.tabs[self.active];
        t.buf.break_undo();
        let n = search::replace_all(&mut t.buf, &re, &with, regex);
        t.buf.break_undo();
        t.hl.borrow_mut().invalidate(0);
        self.status = format!("Replaced {n}");
    }

    fn open_panel(&mut self, p: Panel) -> Task<Message> {
        self.panel = p;
        let id = match p {
            Panel::Find | Panel::Replace => self.find_id.clone(),
            Panel::Goto => self.goto_id.clone(),
            Panel::Files => self.files_id.clone(),
            Panel::Print | Panel::None | Panel::Outline | Panel::Complete => return Task::none(),
        };
        let sel = self.tabs[self.active].buf.selected_text();
        if matches!(p, Panel::Find | Panel::Replace) && !sel.is_empty() && !sel.contains('\n') {
            self.q.text = sel;
        }
        widget::text_input::focus::<cosmic::Action<Message>>(id)
    }

    // ------------------------------------------------------------ commands

    fn cmd(&mut self, c: Cmd) -> Task<Message> {
        self.menu = None;
        if self.prefs_front && c.needs_file() {
            return Task::none();
        }
        let mut tasks: Vec<Task<Message>> = Vec::new();
        match c {
            Cmd::HexDump => {
                let (b, _) = self.tabs[self.active].bytes();
                if b.len() > hex::MAX_BYTES {
                    self.status = "File is too large for a hex dump".into();
                } else {
                    self.active = self.new_tab(&hex::dump(&b), None, Enc::Utf8, Eol::Lf);
                    self.status = "Hex dump in a new tab".into();
                }
            }
            Cmd::HexText => {
                let b = hex::parse(&self.tabs[self.active].buf.text());
                let text = String::from_utf8_lossy(&b).into_owned();
                self.active = self.new_tab(&text, None, Enc::Utf8, Eol::Lf);
                self.status = format!("{} bytes read back as text", b.len());
            }
            Cmd::Compare => {
                if self.tabs.len() < 2 {
                    self.status = "Open a second tab to compare with".into();
                } else {
                    let other = (self.active + 1) % self.tabs.len();
                    let (ta, tb) = (self.tabs[self.active].buf.text(), self.tabs[other].buf.text());
                    let (la, lb): (Vec<&str>, Vec<&str>) = (ta.split('\n').collect(), tb.split('\n').collect());
                    match diff::diff(&la, &lb) {
                        Some((l, r)) => {
                            let n = l.len() + r.len();
                            self.tabs[self.active].line_marks = l.into_iter().map(|(i, m)| (i, m.code())).collect();
                            self.tabs[other].line_marks = r.into_iter().map(|(i, m)| (i, m.code())).collect();
                            self.status = if n == 0 { "The two tabs are the same".into() } else { format!("Compared with the next tab: {n} differences marked") };
                        }
                        None => self.status = "Too large to compare".into(),
                    }
                }
            }
            Cmd::ClearCompare => {
                for t in &mut self.tabs {
                    t.line_marks.clear();
                }
            }
            Cmd::New => {
                self.prefs_front = false;
                self.active = self.new_tab("", None, Enc::Utf8, Eol::Lf);
            }
            Cmd::NewWindow => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).spawn();
                }
            }
            Cmd::Open => tasks.push(self.open_dialog()),
            Cmd::Save => tasks.push(self.save_tab(self.tabs[self.active].id, false)),
            Cmd::SaveAs => tasks.push(self.save_as_dialog(self.tabs[self.active].id, false)),
            Cmd::Print => {
                self.panel = Panel::Print;
                tasks.push(Task::future(async {
                    let (l, d) = tokio::task::spawn_blocking(print::printers).await.unwrap_or_default();
                    cosmic::Action::App(Message::Printers(l, d))
                }));
            }
            Cmd::SavePdf => tasks.push(self.pdf_dialog()),
            Cmd::CloseTab if self.prefs_front => self.close_prefs(),
            Cmd::CloseTab => self.request_close(self.active),
            Cmd::Exit => tasks.push(Task::done(cosmic::Action::App(Message::CloseWindow))),
            Cmd::Undo => self.edit_all(|t, _| t.buf.undo()),
            Cmd::Redo => self.edit_all(|t, _| t.buf.redo()),
            Cmd::Cut => {
                let s = Self::all_selected_text(&self.tabs[self.active]);
                if !s.is_empty() {
                    tasks.push(clip_write(s));
                    self.edit_multi(|t, _| t.buf.replace_selection(""));
                }
            }
            Cmd::Copy => {
                let s = Self::all_selected_text(&self.tabs[self.active]);
                if !s.is_empty() {
                    tasks.push(clip_write(s));
                }
            }
            Cmd::AddNext => self.add_next_match(),
            Cmd::CaretAbove => self.add_caret_vertical(-1),
            Cmd::CaretBelow => self.add_caret_vertical(1),
            Cmd::ClearCarets => self.tabs[self.active].extra.clear(),
            Cmd::BmToggle => {
                let t = &mut self.tabs[self.active];
                let l = t.buf.caret.line;
                if !t.bookmarks.remove(&l) {
                    t.bookmarks.insert(l);
                }
            }
            Cmd::BmNext | Cmd::BmPrev => {
                let fwd = matches!(c, Cmd::BmNext);
                let t = &mut self.tabs[self.active];
                let l = t.buf.caret.line;
                let hit = if fwd {
                    t.bookmarks.range(l + 1..).next().or_else(|| t.bookmarks.iter().next())
                } else {
                    t.bookmarks.range(..l).next_back().or_else(|| t.bookmarks.iter().next_back())
                };
                if let Some(&h) = hit {
                    t.extra.clear();
                    t.buf.set_caret(Pos::new(h, 0), false);
                } else {
                    let key = keys::accel(&self.settings.keys, &Cmd::BmToggle);
                    self.status = if key.is_empty() { "No bookmarks in this file.".into() } else { format!("No bookmarks. {key} adds one on this line.") };
                }
            }
            Cmd::BmClear => self.tabs[self.active].bookmarks.clear(),
            Cmd::BmCopy => {
                let t = &self.tabs[self.active];
                let s: Vec<&str> = t.bookmarks.iter().filter(|&&l| l < t.buf.line_count()).map(|&l| t.buf.line(l)).collect();
                if !s.is_empty() {
                    tasks.push(clip_write(s.join("\n")));
                }
            }
            Cmd::BmDelete => {
                let marked: Vec<usize> = self.tabs[self.active].bookmarks.iter().rev().copied().collect();
                if !marked.is_empty() {
                    self.edit_all(|t, _| {
                        t.buf.begin_join();
                        for l in marked {
                            if l < t.buf.line_count() {
                                lineops::delete_line_at(&mut t.buf, l);
                            }
                        }
                        t.buf.end_join();
                        t.bookmarks.clear();
                    });
                }
            }
            Cmd::Minimap => {
                self.settings.minimap = !self.settings.minimap;
                if self.settings.minimap && self.window.width < MINIMAP_MIN {
                    self.status = "Make the window wider to see the minimap.".into();
                }
                self.ensure_visible();
            }
            Cmd::Paste => tasks.push(cosmic::iced::clipboard::read().map(|t| cosmic::Action::App(Message::Pasted(t)))),
            Cmd::SelectAll => self.tabs[self.active].buf.select_all(),
            Cmd::Indent => self.tab_key(false),
            Cmd::Outdent => self.tab_key(true),
            Cmd::Comment => {
                let mut known = true;
                self.edit(|t, _| {
                    let l = t.lang.clone();
                    known = lineops::toggle_comment(&mut t.buf, &l);
                });
                if !known {
                    self.status = format!("{} has no comments to toggle.", self.tabs[self.active].lang);
                }
            }
            Cmd::Upper => self.edit(|t, _| lineops::change_case(&mut t.buf, Case::Upper)),
            Cmd::Lower => self.edit(|t, _| lineops::change_case(&mut t.buf, Case::Lower)),
            Cmd::Title => self.edit(|t, _| lineops::change_case(&mut t.buf, Case::Title)),
            Cmd::Dup => self.edit(|t, _| lineops::duplicate(&mut t.buf)),
            Cmd::DelLine => self.edit(|t, _| lineops::delete_lines(&mut t.buf)),
            Cmd::MoveUp => self.edit(|t, _| {
                lineops::move_lines(&mut t.buf, -1);
            }),
            Cmd::MoveDown => self.edit(|t, _| {
                lineops::move_lines(&mut t.buf, 1);
            }),
            Cmd::Join => self.edit(|t, _| lineops::join(&mut t.buf)),
            Cmd::SplitLong => self.edit_all(|t, _| lineops::split_long(&mut t.buf, 80)),
            Cmd::Sort(k) => {
                let kind = match k {
                    0 => SortKind::Ascending,
                    1 => SortKind::Descending,
                    2 => SortKind::IgnoreCase,
                    3 => SortKind::Numeric,
                    4 => SortKind::ByLength,
                    _ => SortKind::Reverse,
                };
                self.edit_all(|t, _| lineops::sort(&mut t.buf, kind));
            }
            Cmd::Dedup => self.edit_all(|t, _| {
                lineops::remove_duplicates(&mut t.buf);
            }),
            Cmd::RemoveEmpty => self.edit_all(|t, _| {
                lineops::remove_empty_lines(&mut t.buf);
            }),
            Cmd::Trim => self.edit_all(|t, _| {
                lineops::trim_trailing(&mut t.buf);
            }),
            Cmd::Find => tasks.push(self.open_panel(Panel::Find)),
            Cmd::Replace => tasks.push(self.open_panel(Panel::Replace)),
            Cmd::Preferences => {
                let page = self.prefs.unwrap_or(PrefPage::Appearance);
                self.open_prefs(page);
            }
            Cmd::Goto => tasks.push(self.open_panel(Panel::Goto)),
            Cmd::Files => tasks.push(self.open_panel(Panel::Files)),
            Cmd::Outline => tasks.push(self.open_panel(Panel::Outline)),
            Cmd::Complete => tasks.push(self.open_panel(Panel::Complete)),
            Cmd::FindNext => self.find(true, false),
            Cmd::FindPrev => self.find(false, false),
            Cmd::Wrap => self.settings.wrap = !self.settings.wrap,
            Cmd::Whitespace => self.settings.show_ws = !self.settings.show_ws,
            Cmd::Eols => self.settings.show_eol = !self.settings.show_eol,
            Cmd::LineNumbers => self.settings.line_numbers = !self.settings.line_numbers,
            Cmd::HlLine => self.settings.hl_line = !self.settings.hl_line,
            Cmd::ZoomIn => self.settings.font_size += 1.0,
            Cmd::ZoomOut => self.settings.font_size -= 1.0,
            Cmd::ZoomReset => self.settings.font_size = Settings::default().font_size,
            Cmd::FoldAll => {
                let t = &mut self.tabs[self.active];
                t.folds = t.ranges.iter().copied().collect();
            }
            Cmd::UnfoldAll => self.tabs[self.active].folds.clear(),
            Cmd::SetEnc(e) => self.tabs[self.active].enc = e,
            Cmd::ReopenEnc(enc) => {
                let t = &self.tabs[self.active];
                if t.buf.is_modified() {
                    self.prompt = Some(Prompt::Info("Unsaved changes".into(), "Reopening with another encoding would discard your changes. Save or undo them first.".into()));
                } else if let Some(p) = t.path.clone() {
                    let id = t.id;
                    let rev = t.buf.revision as u64;
                    tasks.push(Task::future(async move {
                        let r = tokio::task::spawn_blocking(move || read_file(&p, Some(enc)))
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()));
                        cosmic::Action::App(Message::Reloaded(id, rev, r))
                    }));
                } else {
                    self.status = "This tab has no file on disk yet.".into();
                }
            }
            Cmd::ConvertEol(e) => self.tabs[self.active].eol = e,
            Cmd::SetLang(l) => self.tabs[self.active].set_lang(&l),
            Cmd::UseSpaces(on) => {
                self.settings.use_spaces = on;
                self.tabs[self.active].indent.use_spaces = on;
            }
            Cmd::TabWidth(w) => {
                self.settings.tab_width = w;
                self.tabs[self.active].indent.width = w;
            }
            Cmd::AutoClose => self.settings.auto_close = !self.settings.auto_close,
            Cmd::AutoIndent => self.settings.auto_indent = !self.settings.auto_indent,
            Cmd::NextTab => self.step_tab(true),
            Cmd::PrevTab => self.step_tab(false),
            Cmd::MoveTabLeft => {
                if self.active > 0 {
                    self.tabs.swap(self.active, self.active - 1);
                    self.active -= 1;
                }
            }
            Cmd::MoveTabRight => {
                if self.active + 1 < self.tabs.len() {
                    self.tabs.swap(self.active, self.active + 1);
                    self.active += 1;
                }
            }
            Cmd::Reload => {
                let t = &self.tabs[self.active];
                if let Some(p) = t.path.clone() {
                    if t.buf.is_modified() {
                        self.prompt = Some(Prompt::Reload(t.id));
                    } else {
                        let id = t.id;
                        let rev = t.buf.revision as u64;
                        tasks.push(Task::future(async move {
                            let r = tokio::task::spawn_blocking(move || read_file(&p, None))
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()));
                            cosmic::Action::App(Message::Reloaded(id, rev, r))
                        }));
                    }
                } else {
                    self.status = "This tab has no file on disk yet.".into();
                }
            }
            Cmd::ToggleReadonly => {
                let t = &mut self.tabs[self.active];
                t.readonly = !t.readonly;
            }
            Cmd::OpenRecent(p) => tasks.push(self.open_paths(vec![PathBuf::from(p)], None)),
            Cmd::ClearRecent => {
                self.settings.recent.clear();
            }
            Cmd::About => self.about = true,
            Cmd::Shortcuts => self.open_prefs(PrefPage::Shortcuts),
            Cmd::CheckUpdates => {
                self.open_prefs(PrefPage::Updates);
                tasks.push(self.check_updates());
            }
        }
        if self.settings.font_size != self.settings.font_size.clamp(8.0, 48.0) {
            self.settings.clamp();
        }
        settings::save_settings(&self.settings);
        Task::batch(tasks)
    }

    fn key(&mut self, key: Key, mods: Modifiers, text: Option<String>) -> Task<Message> {
        let ctrl = mods.control();
        let shift = mods.shift();
        let alt = mods.alt();
        if self.recording.is_some() {
            return self.record_key(&key, mods);
        }
        if self.about {
            if key == Key::Named(Named::Escape) {
                self.about = false;
            }
            return Task::none();
        }
        if let Some(cmd) = keys::Chord::from_event(&key, mods).and_then(|c| keys::command(&self.settings.keys, &c)) {
            return self.cmd(cmd);
        }
        if let Key::Named(n) = &key {
            match n {
                // The keys below work on the file, which Preferences covers.
                _ if self.prefs_front && *n != Named::Escape => return Task::none(),
                Named::ArrowUp | Named::ArrowDown | Named::ArrowLeft | Named::ArrowRight if alt && shift && !ctrl => {
                    let t = &mut self.tabs[self.active];
                    let c = t.buf.caret;
                    let a = if t.col_end == Some(c) { t.col_anchor.unwrap_or(c) } else { c };
                    let tab = t.indent.width;
                    let x = cell_of(t.buf.line(c.line), c.col, tab);
                    let p = match n {
                        Named::ArrowLeft => Pos::new(c.line, c.col.saturating_sub(1)),
                        Named::ArrowRight => Pos::new(c.line, (c.col + 1).min(t.buf.line_len(c.line))),
                        Named::ArrowUp if c.line > 0 => Pos::new(c.line - 1, view::col_at_cell(t.buf.line(c.line - 1), x, tab)),
                        Named::ArrowDown if c.line + 1 < t.buf.line_count() => Pos::new(c.line + 1, view::col_at_cell(t.buf.line(c.line + 1), x, tab)),
                        _ => c,
                    };
                    t.col_anchor = Some(a);
                    Self::column_select(t, a, p);
                    return Task::none();
                }
                Named::Escape => {
                    self.menu = None;
                    if self.prefs_front {
                        // Esc in the colour picker does the same as its Cancel button.
                        return self.picker_event(widget::color_picker::ColorPickerUpdate::Cancel);
                    }
                    let t = &mut self.tabs[self.active];
                    if !t.extra.is_empty() && self.panel == Panel::None {
                        t.extra.clear();
                    }
                    self.panel = Panel::None;
                    return Task::none();
                }
                Named::Insert => {
                    self.overwrite = !self.overwrite;
                    return Task::none();
                }
                Named::Enter => {
                    self.enter();
                    return Task::none();
                }
                Named::Tab => {
                    self.tab_key(shift);
                    return Task::none();
                }
                Named::Backspace => {
                    let w = ctrl;
                    self.edit_multi(|t, _| if w { t.buf.delete_word(-1) } else { t.buf.backspace() });
                    return Task::none();
                }
                Named::Delete => {
                    let w = ctrl;
                    self.edit_multi(|t, _| if w { t.buf.delete_word(1) } else { t.buf.delete() });
                    return Task::none();
                }
                _ => {
                    if self.nav(*n, ctrl, shift) {
                        return Task::none();
                    }
                }
            }
        }
        if self.prefs_front {
            return Task::none();
        }
        if let Some(t) = text {
            let typed = (!ctrl || alt) && !t.is_empty() && t.chars().all(|c| !c.is_control());
            if typed {
                self.type_text(&t);
            }
        }
        Task::none()
    }

    fn title(&self) -> String {
        if self.prefs_front {
            return "Preferences - Whisker".into();
        }
        let t = &self.tabs[self.active];
        format!("{}{} - Whisker", if t.buf.is_modified() { "* " } else { "" }, t.name())
    }
}

// ---------------------------------------------------------------- app

impl cosmic::Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = Vec<PathBuf>;
    type Message = Message;
    const APP_ID: &'static str = settings::APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: Self::Flags) -> (Self, Task<Message>) {
        let id = core.main_window_id();
        let lock = settings::lock_session();
        let mut app = App {
            core,
            settings: settings::load_settings(),
            tabs: Vec::new(),
            active: 0,
            next_id: 0,
            next_untitled: 0,
            menu: None,
            submenu: None,
            window: START_SIZE,
            tabs_id: widget::Id::unique(),
            prefs_id: widget::Id::unique(),
            drag_tab: None,
            panel: Panel::None,
            q: Query::default(),
            repl: String::new(),
            goto: String::new(),
            printers: Vec::new(),
            printer: None,
            copies: 1,
            files_filter: String::new(),
            hits: Vec::new(),
            status: String::new(),
            prompt: None,
            saving: Default::default(),
            overwrite: false,
            vp: (80, 30, 8.0),
            lock,
            last_title: String::new(),
            last_session: Vec::new(),
            find_id: widget::Id::unique(),
            goto_id: widget::Id::unique(),
            line_height_text: String::new(),
            prefs: None,
            prefs_front: false,
            picker: None,
            recording: None,
            key_filter: String::new(),
            update: update::State::default(),
            about: false,
            files_id: widget::Id::unique(),
        };
        // Whisker has no side pane. While libcosmic thinks that one is open, it
        // leaves out the left margin, but only in a wide window.
        app.core.nav_bar_set_toggled(false);
        if app.lock.is_some() {
            let s = settings::load_session();
            app.restore(s);
        }
        for p in flags {
            // A file the session already restored (with any recovered edits)
            // is selected, not opened a second time from disk.
            let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
            if let Some(i) = app.tabs.iter().position(|t| t.path.as_ref().is_some_and(|tp| *tp == p || *tp == canon)) {
                app.active = i;
                continue;
            }
            match read_file(&p, None) {
                Ok(l) => {
                    let i = app.new_tab(&l.text, Some(l.path.clone()), l.enc, l.eol);
                    app.tabs[i].readonly = l.readonly;
                    app.tabs[i].mtime = l.mtime;
                    app.active = i;
                }
                Err(e) => app.prompt = Some(Prompt::Info("Could not open".into(), e)),
            }
        }
        if app.tabs.is_empty() {
            app.new_tab("", None, Enc::Utf8, Eol::Lf);
        }
        app.refresh();
        let title = app.title();
        app.last_title = title.clone();
        let t = match id {
            Some(id) => app.set_window_title(title, id),
            None => Task::none(),
        };
        if app.settings.check_updates {
            let check = app.check_updates();
            return (app, Task::batch([t, check]));
        }
        (app, t)
    }

    fn header_start(&self) -> Vec<Element<'_, Message>> {
        vec![lapin_ux_ui::title_bar("dev.lapinux.Whisker", "Whisker")]
    }

    fn on_close_requested(&self, _id: cosmic::iced::window::Id) -> Option<Message> {
        Some(Message::CloseWindow)
    }

    fn on_window_resize(&mut self, id: cosmic::iced::window::Id, width: f32, height: f32) {
        if self.core.main_window_id() == Some(id) {
            self.window = Size::new(width, height);
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = cosmic::iced::event::listen_with(|event, status, _| {
            // The end of a tab drag counts even when a widget took the event.
            if let cosmic::iced::Event::Mouse(cosmic::iced::mouse::Event::ButtonReleased(cosmic::iced::mouse::Button::Left)) = event {
                return Some(Message::DragEnd);
            }
            if status != cosmic::iced::event::Status::Ignored {
                return None;
            }
            match event {
                cosmic::iced::Event::Keyboard(KeyEvent::KeyPressed { key, modifiers, text, .. }) => {
                    Some(Message::Key(key, modifiers, text.map(|t| t.to_string())))
                }
                _ => None,
            }
        });
        let tick = cosmic::iced::time::every(Duration::from_secs(2)).map(|_| Message::Tick);
        Subscription::batch([keys, tick])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let mut tasks: Vec<Task<Message>> = Vec::new();
        let mut follow = false;
        let mut redraw = true;
        // A tab that the user pressed is already in view, so the strip stays still.
        let pressed = self.menu.is_none()
            && matches!(message, Message::SelectTab(_) | Message::ArmDrag(_) | Message::DragOver(_) | Message::CloseTab(_) | Message::SelectPrefs | Message::ClosePrefs);
        let front = self.front_tab();
        match message {
            Message::Key(k, m, t) => {
                tasks.push(self.key(k, m, t));
                follow = true;
            }
            Message::Cmd(c) => {
                tasks.push(self.cmd(c));
                follow = true;
            }
            Message::Surface(a) => return cosmic::task::message(cosmic::Action::Surface(a)),
            Message::Menu(m) => {
                self.menu = m;
                self.submenu = None;
            }
            Message::SubMenu(n) => self.submenu = n,
            Message::Ed(ev) => {
                self.menu = None;
                match ev {
                    Ev::Press { pos, clicks, extend, alt, ctrl } => {
                        let t = &mut self.tabs[self.active];
                        t.want = None;
                        t.buf.break_undo();
                        if ctrl && clicks == 1 && !alt {
                            // Ctrl+click adds a caret (or removes the one clicked).
                            let prim = (t.buf.anchor, t.buf.caret);
                            if let Some(i) = t.extra.iter().position(|e| e.1 == pos) {
                                t.extra.remove(i);
                            } else {
                                t.extra.push(prim);
                                t.buf.set_caret(pos, false);
                            }
                            t.col_anchor = None;
                        } else {
                            t.extra.clear();
                            t.col_anchor = Some(pos);
                            t.col_end = None;
                            match clicks {
                                1 => t.buf.set_caret(pos, extend),
                                2 => t.buf.select_word_at(pos),
                                _ => t.buf.select_line_at(pos.line),
                            }
                        }
                    }
                    Ev::Drag(p, alt) => {
                        let t = &mut self.tabs[self.active];
                        if alt {
                            let a = t.col_anchor.unwrap_or(t.buf.anchor);
                            Self::column_select(t, a, p);
                        } else if t.extra.is_empty() || t.col_anchor.is_none() {
                            t.buf.set_caret(p, true);
                        } else {
                            let a = t.col_anchor.unwrap_or(t.buf.anchor);
                            Self::column_select(t, a, p);
                        }
                    }
                    Ev::Bookmark(line) => {
                        let t = &mut self.tabs[self.active];
                        if !t.bookmarks.remove(&line) {
                            t.bookmarks.insert(line);
                        }
                    }
                    Ev::Minimap(row) => {
                        let lh = line_h(self.settings.font_size, self.settings.line_height);
                        let vrows = self.vp.1;
                        let max = self.max_scroll(&self.tabs[self.active]);
                        let t = &mut self.tabs[self.active];
                        let top = row.saturating_sub(vrows / 2);
                        t.scroll_y = (top as f32 * lh).clamp(0.0, max);
                    }
                    Ev::Release => {}
                    Ev::Scroll(dy) => {
                        let max = self.max_scroll(&self.tabs[self.active]);
                        let t = &mut self.tabs[self.active];
                        t.scroll_y = (t.scroll_y + dy).clamp(0.0, max);
                    }
                    Ev::Viewport { cols, rows, cell_w } => {
                        if self.vp != (cols, rows, cell_w) {
                            self.vp = (cols, rows, cell_w);
                            follow = true;
                        }
                    }
                    Ev::Fold(line) => {
                        let t = &mut self.tabs[self.active];
                        if t.folds.remove(&line).is_none() {
                            if let Some(r) = t.ranges.iter().find(|r| r.0 == line) {
                                t.folds.insert(r.0, r.1);
                            }
                        }
                    }
                }
            }
            Message::SelectTab(i) => {
                if i < self.tabs.len() {
                    self.active = i;
                    self.prefs_front = false;
                }
            }
            Message::TabScroll(x) => {
                let by = cosmic::iced::widget::scrollable::AbsoluteOffset { x, y: 0.0 };
                return cosmic::iced::widget::scrollable::scroll_by(self.tabs_id.clone(), by);
            }
            Message::ArmDrag(i) => {
                // The title takes the press, so its button never fires: select here.
                if i < self.tabs.len() {
                    self.drag_tab = Some(i);
                    self.active = i;
                    self.prefs_front = false;
                }
            }
            Message::DragOver(j) => {
                if let Some(i) = self.drag_tab {
                    if i != j && j < self.tabs.len() && i < self.tabs.len() {
                        let t = self.tabs.remove(i);
                        self.tabs.insert(j, t);
                        self.active = j;
                        self.prefs_front = false;
                        self.drag_tab = Some(j);
                    }
                }
            }
            Message::DragEnd => self.drag_tab = None,
            Message::CloseTab(i) => {
                if i < self.tabs.len() {
                    self.request_close(i);
                }
            }
            Message::Picked(v) => {
                if !v.is_empty() {
                    tasks.push(self.open_paths(v, None));
                }
            }
            Message::Dropped(data) => {
                let v = uri_list_paths(&String::from_utf8_lossy(&data));
                if !v.is_empty() {
                    tasks.push(self.open_paths(v, None));
                }
            }
            Message::Opened(results, goto) => {
                for r in results {
                    match r {
                        Ok(l) => {
                            self.prefs_front = false;
                            if let Some(i) = self.tabs.iter().position(|t| t.path.as_ref() == Some(&l.path)) {
                                self.active = i;
                            } else {
                                let cur = &self.tabs[self.active];
                                if cur.path.is_none() && !cur.buf.is_modified() && cur.buf.is_empty() {
                                    self.tabs.remove(self.active);
                                    let i = self.new_tab(&l.text, Some(l.path.clone()), l.enc, l.eol);
                                    let last = self.tabs.len() - 1;
                                    self.tabs.swap(i, self.active.min(last));
                                    self.active = self.active.min(last);
                                } else {
                                    self.active = self.new_tab(&l.text, Some(l.path.clone()), l.enc, l.eol);
                                }
                                let t = &mut self.tabs[self.active];
                                t.readonly = l.readonly;
                                t.mtime = l.mtime;
                            }
                            self.settings.add_recent(&l.path);
                            if let Some(line) = goto {
                                let t = &mut self.tabs[self.active];
                                let p = t.buf.clamp(Pos::new(line.saturating_sub(1), 0));
                                t.buf.set_caret(p, false);
                                follow = true;
                            }
                        }
                        Err(e) => self.prompt = Some(Prompt::Info("Could not open".into(), e)),
                    }
                }
                settings::save_settings(&self.settings);
            }
            Message::Reloaded(id, rev, r) => {
                // A tab edited while the file was being read keeps its edits:
                // the late result is dropped rather than written over them.
                if let Some(i) = self.tab_index(id).filter(|&i| self.tabs[i].buf.revision as u64 == rev) {
                    match r {
                        Ok(l) => {
                            let t = &mut self.tabs[i];
                            t.buf.replace_all(&l.text);
                            t.buf.mark_saved();
                            t.enc = l.enc;
                            t.eol = l.eol;
                            t.readonly = l.readonly;
                            t.mtime = l.mtime;
                            t.hl.borrow_mut().invalidate(0);
                            let c = t.buf.clamp(t.buf.caret);
                            t.buf.set_caret(c, false);
                        }
                        Err(e) => self.prompt = Some(Prompt::Info("Could not reload".into(), e)),
                    }
                }
            }
            Message::Printers(l, d) => {
                if self.printer.as_ref().is_none_or(|p| !l.contains(p)) {
                    self.printer = d.or_else(|| l.first().cloned());
                }
                self.printers = l;
            }
            Message::PickPrinter(p) => self.printer = Some(p),
            Message::Copies(d) => self.copies = (self.copies as i32 + d).clamp(1, 99) as u32,
            Message::PrintRun => {
                if let Some(printer) = self.printer.clone() {
                    let (text, title, tab) = self.pdf_job();
                    let copies = self.copies;
                    self.panel = Panel::None;
                    self.status = format!("Printing {title}...");
                    tasks.push(Task::future(async move {
                        let r = tokio::task::spawn_blocking(move || {
                            print::send(&print::pdf(&text, &title, tab), &printer, copies, &title).map(|_| format!("Sent {title} to {printer}"))
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                        cosmic::Action::App(Message::PrintDone(r))
                    }));
                }
            }
            Message::PdfPicked(p, (text, title, tab)) => {
                if let Some(path) = p {
                    self.panel = Panel::None;
                    tasks.push(Task::future(async move {
                        let r = tokio::task::spawn_blocking(move || {
                            std::fs::write(&path, print::pdf(&text, &title, tab))
                                .map(|_| format!("Saved {}", path.display()))
                                .map_err(|e| format!("{}: {e}", path.display()))
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                        cosmic::Action::App(Message::PrintDone(r))
                    }));
                }
            }
            Message::PrintDone(r) => match r {
                Ok(s) => self.status = s,
                Err(e) => {
                    self.status.clear();
                    self.prompt = Some(Prompt::Info("Could not print".into(), e));
                }
            },
            Message::SavePicked(id, p, close) => {
                if let Some(p) = p {
                    tasks.push(self.write_task(id, p, close));
                }
            }
            Message::AskLossy(id, path, close) => self.prompt = Some(Prompt::Lossy { id, path, close }),
            Message::PromptLossySave => {
                if let Some(Prompt::Lossy { id, path, close }) = self.prompt.take() {
                    tasks.push(self.write_task_ex(id, path, close, true));
                }
            }
            Message::Saved { id, path, close, lossy, rev, enc, eol, result } => {
                self.saving.borrow_mut().remove(&path);
                match result {
                Ok(mtime) => {
                    // The file on disk holds the text as it was when the save
                    // began. Only a tab still at that revision is clean, and
                    // only then may it close.
                    let unchanged = self.tab_index(id).is_some_and(|i| self.tabs[i].buf.revision == rev && self.tabs[i].enc == enc && self.tabs[i].eol == eol);
                    if let Some(i) = self.tab_index(id) {
                        let t = &mut self.tabs[i];
                        let first_path = t.path.is_none();
                        if unchanged {
                            t.buf.mark_saved();
                        }
                        t.mtime = mtime;
                        t.readonly = false;
                        t.path = Some(path.clone());
                        if first_path && t.lang == lang::PLAIN {
                            let l = lang::detect(&t.name(), t.buf.line(0));
                            t.set_lang(&l);
                        }
                        self.status = format!("Saved {}", t.name());
                    }
                    self.settings.add_recent(&path);
                    settings::save_settings(&self.settings);
                    if lossy {
                        self.prompt = Some(Prompt::Info(
                            "Some characters were replaced".into(),
                            "The chosen encoding cannot store every character in this file, so those were replaced. Choose UTF-8 in the Encoding menu and save again to keep them.".into(),
                        ));
                    }
                    if close && unchanged {
                        self.close_tab_id(id);
                    }
                }
                Err(f) => {
                    if f.denied {
                        self.prompt = Some(Prompt::Admin { id, path, bytes: f.bytes, close, lossy, rev, enc, eol });
                    } else {
                        self.prompt = Some(Prompt::Info("Could not save".into(), f.msg));
                    }
                }
                }
            }
            Message::Pasted(t) => {
                if let Some(t) = t {
                    let t = t.replace("\r\n", "\n").replace('\r', "\n");
                    let n = self.tabs[self.active].extra.len() + 1;
                    let parts: Vec<String> = t.split('\n').map(String::from).collect();
                    if n > 1 && parts.len() == n {
                        let mut k = n;
                        self.edit_multi(|tab, _| {
                            k -= 1;
                            tab.buf.insert(&parts[k]);
                        });
                    } else {
                        self.edit_multi(|tab, _| tab.buf.insert(&t));
                    }
                    follow = true;
                }
            }
            Message::Tick => {
                redraw = false;
                self.save_session_if_changed(false);
                let t = &mut self.tabs[self.active];
                if let Some(p) = t.path.clone() {
                    let m = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
                    if m.is_some() && m != t.mtime {
                        t.mtime = m;
                        if t.buf.is_modified() {
                            self.prompt = Some(Prompt::Reload(t.id));
                        } else {
                            let id = t.id;
                            let rev = t.buf.revision as u64;
                            tasks.push(Task::future(async move {
                                let r = tokio::task::spawn_blocking(move || read_file(&p, None))
                                    .await
                                    .unwrap_or_else(|e| Err(e.to_string()));
                                cosmic::Action::App(Message::Reloaded(id, rev, r))
                            }));
                        }
                    }
                }
            }
            Message::FindText(s) => {
                self.q.text = s;
                self.find(true, true);
                follow = true;
            }
            Message::ReplText(s) => self.repl = s,
            Message::GotoText(s) => self.goto = s,
            Message::SelectPrefs => self.prefs_front = self.prefs.is_some(),
            Message::PrefsPage(p) => {
                self.open_prefs(p);
                let top = cosmic::iced::widget::scrollable::RelativeOffset { x: None, y: Some(0.0) };
                tasks.push(cosmic::iced::widget::scrollable::snap_to(self.prefs_id.clone(), top));
            }
            Message::ClosePrefs => self.close_prefs(),
            Message::PickScheme(i) => self.pick_scheme(i),
            Message::PickFont(i) => self.pick_font(i),
            Message::LineHeight(s) => {
                if let Ok(v) = s.trim().parse::<f32>() {
                    self.settings.line_height = v;
                    self.settings.clamp();
                    settings::save_settings(&self.settings);
                }
                self.line_height_text = s;
            }
            Message::StyleColor(k, v) => {
                // The open picker would still show the old colour.
                self.picker = None;
                self.set_style(k, &v);
                settings::save_settings(&self.settings);
            }
            Message::OpenPicker(k) => self.toggle_picker(k),
            Message::Picker(ev) => tasks.push(self.picker_event(ev)),
            Message::KeyFilter(s) => self.key_filter = s,
            Message::KeyRecord(id) => self.recording = Some(prefs::Recording { id, chord: None }),
            Message::KeySave => self.save_recording(),
            Message::KeyCancel => self.recording = None,
            Message::KeyRemove(id) => {
                self.recording = None;
                keys::assign(&mut self.settings.keys, id, None);
                settings::save_settings(&self.settings);
            }
            Message::KeyReset(id) => {
                self.recording = None;
                keys::reset(&mut self.settings.keys, id);
                settings::save_settings(&self.settings);
            }
            Message::KeyResetAll => {
                self.recording = None;
                self.settings.keys.clear();
                settings::save_settings(&self.settings);
            }
            Message::CheckAtStart(on) => {
                self.settings.check_updates = on;
                settings::save_settings(&self.settings);
            }
            Message::CheckUpdates => tasks.push(self.check_updates()),
            Message::Updated(state) => self.update = state,
            Message::OpenReleases => tasks.push(self.open_release_page()),
            Message::ReleasesOpened(ok) => {
                if !ok {
                    self.update = update::State::Failed("the release page did not open in your browser.".into());
                }
            }
            Message::CloseAbout => self.about = false,
            Message::Noop => {}
            Message::FilesFilter(s) => self.files_filter = s,
            Message::ToggleCase => {
                self.q.match_case = !self.q.match_case;
                self.find(true, true);
            }
            Message::ToggleWord => {
                self.q.whole_word = !self.q.whole_word;
                self.find(true, true);
            }
            Message::ToggleRegex => {
                self.q.regex = !self.q.regex;
                self.find(true, true);
            }
            Message::FindNext => {
                self.find(true, false);
                follow = true;
            }
            Message::FindPrev => {
                self.find(false, false);
                follow = true;
            }
            Message::ReplaceOne => {
                self.replace_one();
                follow = true;
            }
            Message::ReplaceAll => self.replace_all(),
            Message::GotoSubmit => {
                let mut it = self.goto.trim().split(':');
                let line: usize = it.next().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
                let col: usize = it.next().and_then(|s| s.trim().parse().ok()).unwrap_or(1);
                let t = &mut self.tabs[self.active];
                let p = t.buf.clamp(Pos::new(line.saturating_sub(1), col.saturating_sub(1)));
                t.buf.set_caret(p, false);
                self.panel = Panel::None;
                follow = true;
            }
            Message::FilesRun => {
                let dir = self.tabs[self.active]
                    .path
                    .as_ref()
                    .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                    .or_else(dirs::home_dir)
                    .unwrap_or_default();
                if let Some(re) = self.compile() {
                    let filter = self.files_filter.clone();
                    self.status = "Searching...".into();
                    tasks.push(Task::future(async move {
                        let hits = tokio::task::spawn_blocking(move || search::find_in_files(&dir, &re, &filter, 500))
                            .await
                            .unwrap_or_default();
                        cosmic::Action::App(Message::FilesHits(hits))
                    }));
                }
            }
            Message::FilesHits(h) => {
                self.status = format!("{} results", h.len());
                self.hits = h;
            }
            Message::CompletePick(w) => {
                let t = &mut self.tabs[self.active];
                if t.readonly {
                    self.status = "This file is read-only".into();
                } else {
                    let (a, _) = complete_prefix(t);
                    let c = t.buf.caret;
                    t.hl.borrow_mut().invalidate(a.line);
                    t.buf.replace_range(a, c, &w);
                }
                self.panel = Panel::None;
                follow = true;
            }
            Message::OutlineJump(line) => {
                let t = &mut self.tabs[self.active];
                let p = t.buf.clamp(Pos::new(line, 0));
                t.buf.set_caret(p, false);
                follow = true;
            }
            Message::OpenHit(i) => {
                if let Some(h) = self.hits.get(i) {
                    tasks.push(self.open_paths(vec![h.path.clone()], Some(h.line + 1)));
                }
            }
            Message::ClosePanel => self.panel = Panel::None,
            Message::PromptSave => {
                if let Some(Prompt::CloseTab(id)) = self.prompt.take() {
                    tasks.push(self.save_tab(id, true));
                }
            }
            Message::PromptDiscard => match self.prompt.take() {
                Some(Prompt::CloseTab(id)) => self.close_tab_id(id),
                Some(Prompt::Quit) => std::process::exit(0),
                Some(Prompt::Reload(id)) => {
                    if let Some(i) = self.tab_index(id) {
                        if let Some(p) = self.tabs[i].path.clone() {
                            let rev = self.tabs[i].buf.revision as u64;
                            tasks.push(Task::future(async move {
                                let r = tokio::task::spawn_blocking(move || read_file(&p, None))
                                    .await
                                    .unwrap_or_else(|e| Err(e.to_string()));
                                cosmic::Action::App(Message::Reloaded(id, rev, r))
                            }));
                        }
                    }
                }
                _ => {}
            },
            Message::PromptCancel => self.prompt = None,
            Message::PromptAdmin => {
                if let Some(Prompt::Admin { id, path, bytes, close, lossy, rev, enc, eol }) = self.prompt.take() {
                    if !self.saving.borrow_mut().insert(path.clone()) {
                        return Task::none();
                    }
                    tasks.push(Task::future(async move {
                        let p = path.clone();
                        let result = tokio::task::spawn_blocking(move || write_file_admin(&p, &bytes))
                            .await
                            .unwrap_or_else(|e| Err(SaveFail { msg: e.to_string(), denied: false, bytes: Vec::new() }));
                        cosmic::Action::App(Message::Saved { id, path, close, lossy, rev, enc, eol, result })
                    }));
                }
            }
            Message::CloseWindow => {
                if self.lock.is_some() {
                    if self.save_session_if_changed(true) {
                        std::process::exit(0);
                    }
                    self.prompt = Some(Prompt::Info("Could not save your session".into(), self.status.clone()));
                    return Task::batch(tasks);
                }
                if self.tabs.iter().any(|t| t.buf.is_modified()) {
                    self.prompt = Some(Prompt::Quit);
                } else {
                    std::process::exit(0);
                }
            }
        }
        if redraw {
            self.refresh();
            if follow {
                self.ensure_visible();
            }
            let title = self.title();
            if title != self.last_title {
                self.last_title = title.clone();
                let id = self.core.main_window_id();
                if let Some(id) = id {
                    tasks.push(self.set_window_title(title, id));
                }
            }
        }
        if !pressed && self.front_tab() != front {
            let (i, n) = self.front_tab();
            let x = Some(i as f32 / (n.max(2) - 1) as f32);
            tasks.push(cosmic::iced::widget::scrollable::snap_to(self.tabs_id.clone(), cosmic::iced::widget::scrollable::RelativeOffset { x, y: None }));
        }
        Task::batch(tasks)
    }

    fn dialog(&self) -> Option<Element<'_, Message>> {
        let p = self.prompt.as_ref()?;
        let name_of = |id: u64| self.tab_index(id).map(|i| self.tabs[i].name()).unwrap_or_default();
        let d = widget::dialog();
        Some(match p {
            Prompt::CloseTab(id) => d
                .title(format!("Save changes to {}?", name_of(*id)))
                .body("Your changes are lost if you don't save them.")
                .primary_action(button::suggested("Save").on_press(Message::PromptSave))
                .secondary_action(button::destructive("Don't save").on_press(Message::PromptDiscard))
                .tertiary_action(button::standard("Cancel").on_press(Message::PromptCancel))
                .into(),
            Prompt::Quit => d
                .title("Close without saving?")
                .body("Some tabs have changes that are not saved.")
                .primary_action(button::destructive("Close anyway").on_press(Message::PromptDiscard))
                .secondary_action(button::standard("Cancel").on_press(Message::PromptCancel))
                .into(),
            Prompt::Reload(id) => d
                .title(format!("{} changed on disk", name_of(*id)))
                .body("Reload it and lose the changes made here, or keep what you have?")
                .primary_action(button::standard("Keep mine").on_press(Message::PromptCancel))
                .secondary_action(button::destructive("Reload").on_press(Message::PromptDiscard))
                .into(),
            Prompt::Info(t, b) => d
                .title(t.clone())
                .body(b.clone())
                .primary_action(button::suggested("OK").on_press(Message::PromptCancel))
                .into(),
            Prompt::Lossy { id, .. } => d
                .title(format!("Some characters in {} cannot be saved", name_of(*id)))
                .body("The chosen encoding cannot store every character in this file, so those would be replaced. Choose UTF-8 in the Encoding menu to keep them, or save anyway.")
                .primary_action(button::standard("Cancel").on_press(Message::PromptCancel))
                .secondary_action(button::destructive("Save anyway").on_press(Message::PromptLossySave))
                .into(),
            Prompt::Admin { path, .. } => d
                .title("Save as administrator?")
                .body(format!("You do not have permission to write {}. Save it with administrator rights instead?", path.display()))
                .primary_action(button::suggested("Save as administrator").on_press(Message::PromptAdmin))
                .secondary_action(button::standard("Cancel").on_press(Message::PromptCancel))
                .into(),
        })
    }

    fn view(&self) -> Element<'_, Message> {
        let page = self.page();
        if self.about { about::over(page) } else { page }
    }
}

impl App {
    /// The main window: Preferences or the file in front.
    fn page(&self) -> Element<'_, Message> {
        if let (true, Some(page)) = (self.prefs_front, self.prefs) {
            let col = column::with_capacity(3).push(self.menu_bar()).push(self.tab_strip()).push(self.prefs_view(page));
            return self.drop_area(col.into());
        }
        let t = &self.tabs[self.active];
        let bracket = lineops::matching_bracket(&t.buf, 20000);
        let ed: Element<Message> = Editor {
            buf: &t.buf,
            rows: &t.rows,
            folds: &t.folds,
            foldable: &t.foldable,
            hl: &t.hl,
            cfg: self.cfg(t),
            scroll_y: t.scroll_y,
            scroll_x: t.scroll_x,
            bracket,
            marks: &t.marks,
            extra: &t.extra,
            bookmarks: &t.bookmarks,
            line_marks: &t.line_marks,
            minimap: self.settings.minimap && self.window.width >= MINIMAP_MIN,
            on: Box::new(Message::Ed),
        }
        .into();
        let mut col = column::with_capacity(6);
        col = col.push(self.menu_bar());
        col = col.push(self.tab_strip());
        if let Some(p) = self.panel_view() {
            col = col.push(p);
        }
        let ctx = {
            use cosmic::widget::menu::{items, Item};
            Some(items(
                &std::collections::HashMap::new(),
                vec![
                    Item::Button("Undo", None, CtxAction::Undo),
                    Item::Button("Redo", None, CtxAction::Redo),
                    Item::Divider,
                    Item::Button("Cut", None, CtxAction::Cut),
                    Item::Button("Copy", None, CtxAction::Copy),
                    Item::Button("Paste", None, CtxAction::Paste),
                    Item::Divider,
                    Item::Button("Select all", None, CtxAction::SelectAll),
                ],
            ))
        };
        let ed = widget::context_menu(ed, ctx).on_surface_action(Message::Surface);
        col = col.push(lapin_ux_ui::a11y::group("Text editor", ed));
        col = col.push(self.status_bar());
        self.drop_area(col.into())
    }
}

// ---------------------------------------------------------------- view parts

impl App {
    fn menu_bar(&self) -> Element<'_, Message> {
        use Cmd::*;
        let it = |l: &str, c: Cmd| MenuItem::new(l, keys::accel(&self.settings.keys, &c), Message::Cmd(c));
        let ck = |l: &str, on: bool, c: Cmd| {
            let mut i = MenuItem::check(l, on, Message::Cmd(c.clone()));
            i.accel = keys::accel(&self.settings.keys, &c);
            i
        };
        let sep = MenuItem::separator;
        let more = MenuItem::submenu;
        let t = &self.tabs[self.active];
        let s = &self.settings;
        let indent = t.indent;

        let mut file = vec![
            it("New", New),
            it("New window", NewWindow),
            it("Open...", Open),
        ];
        if !s.recent.is_empty() {
            let mut recent: Vec<_> = s
                .recent
                .iter()
                .take(8)
                .map(|p| {
                    let name = Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.clone());
                    it(&name, OpenRecent(p.clone()))
                })
                .collect();
            recent.push(sep());
            recent.push(it("Clear recent files", ClearRecent));
            file.push(more("Open recent", recent));
        }
        file.extend([
            sep(),
            it("Save", Save),
            it("Save as...", SaveAs),
            it("Reload from disk", Reload),
            sep(),
            it("Print...", Print),
            it("Save as PDF...", SavePdf),
            sep(),
            it("Close tab", CloseTab),
            it("Exit", Exit),
        ]);

        let edit = vec![
            it("Undo", Undo),
            it("Redo", Redo),
            sep(),
            it("Cut", Cut),
            it("Copy", Copy),
            it("Paste", Paste),
            it("Select all", SelectAll),
            more("Multiple carets", vec![
                it("Add next match to selection", AddNext),
                it("Add caret above", CaretAbove),
                it("Add caret below", CaretBelow),
                it("Single caret", ClearCarets),
            ]),
            sep(),
            it("Indent", Indent),
            it("Outdent", Outdent),
            it("Toggle comment", Comment),
            it("Complete word", Complete),
            more("Change case", vec![
                it("Upper case", Upper),
                it("Lower case", Lower),
                it("Title case", Title),
            ]),
            sep(),
            more("Lines", vec![
                it("Duplicate line", Dup),
                it("Delete line", DelLine),
                it("Move line up", MoveUp),
                it("Move line down", MoveDown),
                it("Join lines", Join),
                it("Split long lines at 80", SplitLong),
                sep(),
                it("Remove duplicate lines", Dedup),
                it("Remove empty lines", RemoveEmpty),
                it("Trim trailing spaces", Trim),
            ]),
            more("Sort lines", vec![
                it("Ascending", Sort(0)),
                it("Descending", Sort(1)),
                it("Ignoring case", Sort(2)),
                it("Numerically", Sort(3)),
                it("By length", Sort(4)),
                it("Reverse order", Sort(5)),
            ]),
            more("Line endings", vec![
                ck("Windows (CRLF)", t.eol == Eol::Crlf, ConvertEol(Eol::Crlf)),
                ck("Unix (LF)", t.eol == Eol::Lf, ConvertEol(Eol::Lf)),
                ck("Old Mac (CR)", t.eol == Eol::Cr, ConvertEol(Eol::Cr)),
            ]),
            sep(),
            ck("Read-only", t.readonly, ToggleReadonly),
        ];
        let search = vec![
            it("Find...", Find),
            it("Find next", FindNext),
            it("Find previous", FindPrev),
            it("Replace...", Replace),
            it("Find in files...", Files),
            sep(),
            it("Go to line...", Goto),
            it("Function list...", Outline),
            sep(),
            more("Bookmarks", vec![
                it("Toggle bookmark", BmToggle),
                it("Next bookmark", BmNext),
                it("Previous bookmark", BmPrev),
                it("Clear bookmarks", BmClear),
                sep(),
                it("Copy bookmarked lines", BmCopy),
                it("Delete bookmarked lines", BmDelete),
            ]),
        ];
        let view = vec![
            ck("Word wrap", s.wrap, Wrap),
            more("Show", vec![
                ck("Spaces and tabs", s.show_ws, Whitespace),
                ck("Line endings", s.show_eol, Eols),
                ck("Line numbers", s.line_numbers, LineNumbers),
                ck("Current line highlight", s.hl_line, HlLine),
                ck("Minimap", s.minimap, Minimap),
            ]),
            more("Zoom", vec![
                it("Zoom in", ZoomIn),
                it("Zoom out", ZoomOut),
                it("Reset zoom", ZoomReset),
            ]),
            more("Indentation", vec![
                ck("Indent with spaces", indent.use_spaces, UseSpaces(true)),
                ck("Indent with tabs", !indent.use_spaces, UseSpaces(false)),
                sep(),
                ck("Tab width 2", indent.width == 2, TabWidth(2)),
                ck("Tab width 4", indent.width == 4, TabWidth(4)),
                ck("Tab width 8", indent.width == 8, TabWidth(8)),
            ]),
            sep(),
            it("Fold all", FoldAll),
            it("Unfold all", UnfoldAll),
        ];
        let legacy = encoding::legacy_choices();
        let others = legacy.iter().map(|&(name, e)| ck(name, t.enc == Enc::Legacy(e), SetEnc(Enc::Legacy(e)))).collect();
        // Reopen the file from disk, reading it with another encoding (for a
        // file that shows the wrong letters).
        let reopen = [("UTF-8", Enc::Utf8), ("UTF-16 LE", Enc::Utf16Le), ("UTF-16 BE", Enc::Utf16Be)]
            .into_iter()
            .chain(legacy.iter().map(|&(name, e)| (name, Enc::Legacy(e))))
            .map(|(name, e)| it(name, ReopenEnc(e)))
            .collect();
        let enc = vec![
            ck("UTF-8", t.enc == Enc::Utf8, SetEnc(Enc::Utf8)),
            ck("UTF-8 with BOM", t.enc == Enc::Utf8Bom, SetEnc(Enc::Utf8Bom)),
            ck("UTF-16 LE", t.enc == Enc::Utf16Le, SetEnc(Enc::Utf16Le)),
            ck("UTF-16 BE", t.enc == Enc::Utf16Be, SetEnc(Enc::Utf16Be)),
            more("Other encodings", others),
            sep(),
            more("Reopen with encoding", reopen),
        ];

        let langs: Vec<MenuItem<Message>> = lang::names()
            .into_iter()
            .map(|n| {
                let on = t.lang == n;
                ck(&n, on, SetLang(n.clone()))
            })
            .collect();

        let settings_menu = vec![
            it("Preferences...", Preferences),
            it("Keyboard shortcuts...", Shortcuts),
        ];
        let tools = vec![
            it("Compare with next tab", Compare),
            it("Clear comparison", ClearCompare),
            sep(),
            it("Hex dump in new tab", HexDump),
            it("Hex dump back to text", HexText),
        ];
        let mut window = vec![
            it("Next tab", NextTab),
            it("Previous tab", PrevTab),
            it("Move tab left", MoveTabLeft),
            it("Move tab right", MoveTabRight),
            sep(),
        ];
        for (i, tab) in self.tabs.iter().enumerate() {
            window.push(MenuItem::check(tab.name(), i == self.active && !self.prefs_front, Message::SelectTab(i)));
        }
        if self.prefs.is_some() {
            window.push(MenuItem::check("Preferences", self.prefs_front, Message::SelectPrefs));
        }
        let help = vec![it("Check for updates...", CheckUpdates), sep(), it("About Whisker", About)];

        let mut menus = vec![
            ("File".into(), file),
            ("Edit".into(), edit),
            ("Search".into(), search),
            ("View".into(), view),
            ("Encoding".into(), enc),
            ("Language".into(), langs),
            ("Tools".into(), tools),
            ("Settings".into(), settings_menu),
            ("Window".into(), window),
            ("Help".into(), help),
        ];
        if self.prefs_front {
            for (_, items) in &mut menus {
                menu_bar::disable(items, &|m| matches!(m, Message::Cmd(c) if c.needs_file()));
            }
        }
        menu_bar::menu_bar(
            menus,
            self.menu,
            Message::Menu,
            self.submenu,
            Message::SubMenu,
            self.window,
        )
    }

    /// Files dragged in from the file manager open in new tabs.
    fn drop_area<'a>(&self, content: Element<'a, Message>) -> Element<'a, Message> {
        let body = container(content).width(Length::Fill).height(Length::Fill);
        widget::dnd_destination(body, vec!["text/uri-list".into()])
            .on_finish(|_mime, data, _action, _x, _y| Message::Dropped(data))
            .into()
    }

    /// The place of the front tab in the strip, and the number of tabs.
    fn front_tab(&self) -> (usize, usize) {
        let n = self.tabs.len() + usize::from(self.prefs.is_some());
        (if self.prefs_front { n.saturating_sub(1) } else { self.active }, n)
    }

    fn tab_strip(&self) -> Element<'_, Message> {
        let mut r = row::with_capacity(self.tabs.len() + 1).spacing(2).align_y(Alignment::Center).padding([2, 0]);
        for (i, t) in self.tabs.iter().enumerate() {
            let dot = if t.buf.is_modified() { "\u{25CF} " } else { "" };
            // The title takes the press, to select the tab and start a drag. The
            // button covers the padding around it, and the keyboard.
            let title = widget::mouse_area(text::body(format!("{dot}{}", short_name(&t.name()))).wrapping(cosmic::iced::core::text::Wrapping::None)).on_press(Message::ArmDrag(i));
            let label = row::with_capacity(2)
                .spacing(6)
                .align_y(Alignment::Center)
                .push(title)
                .push(
                    button::icon(widget::icon::from_name("window-close-symbolic").size(12))
                        .name("Close tab")
                        .padding(2)
                        .on_press(Message::CloseTab(i)),
                );
            let b = button::custom(label).padding([4, 8]).class(lapin_ux_ui::nav_item(i == self.active && !self.prefs_front)).on_press(Message::SelectTab(i));
            let mut area = widget::mouse_area(b).on_middle_press(Message::CloseTab(i));
            if self.drag_tab.is_some() {
                area = area.on_enter(Message::DragOver(i));
            }
            r = r.push(area);
        }
        if self.prefs.is_some() {
            let label = row::with_capacity(2).spacing(6).align_y(Alignment::Center).push(text::body("Preferences")).push(
                button::icon(widget::icon::from_name("window-close-symbolic").size(12))
                    .name("Close Preferences")
                    .padding(2)
                    .on_press(Message::ClosePrefs),
            );
            let b = button::custom(label).padding([4, 8]).class(lapin_ux_ui::nav_item(self.prefs_front)).on_press(Message::SelectPrefs);
            r = r.push(widget::mouse_area(b).on_middle_press(Message::ClosePrefs));
        }
        // More tabs than fit: they scroll, and "New tab" stays in view.
        let bar = cosmic::iced::widget::scrollable::Scrollbar::new().width(3).scroller_width(3);
        let tabs = widget::scrollable(r).id(self.tabs_id.clone()).direction(cosmic::iced::widget::scrollable::Direction::Horizontal(bar)).width(Length::Shrink);
        let tabs = widget::mouse_area(tabs).on_scroll(|d| {
            use cosmic::iced::mouse::ScrollDelta::{Lines, Pixels};
            Message::TabScroll(match d {
                Lines { x, y } => -(x + y) * 60.0,
                Pixels { x, y } => -(x + y),
            })
        });
        let new = button::icon(widget::icon::from_name("list-add-symbolic").size(14)).name("New tab").padding(4).on_press(Message::Cmd(Cmd::New));
        // The window margins (8 + 8), the padding of the strip and the button.
        let tabs = container(tabs).max_width((self.window.width - 66.0).max(60.0));
        let strip = row::with_capacity(2).spacing(4).padding([0, 8]).align_y(Alignment::Center).push(tabs).push(new);
        lapin_ux_ui::a11y::group("Open tabs", strip)
    }

    /// A row of a panel: the fields, the buttons and "Close". In a narrow window
    /// the buttons go below the fields and wrap.
    fn bar<'a>(&self, fields: Vec<Element<'a, Message>>, buttons: Vec<Element<'a, Message>>, close: Option<&'static str>) -> Element<'a, Message> {
        let line = |v| row::with_children(v).spacing(4).align_y(Alignment::Center);
        let close = close.map(|name| button::icon(widget::icon::from_name("window-close-symbolic").size(14)).name(name).on_press(Message::ClosePanel));
        if fields.is_empty() {
            return line(vec![container(line(buttons).wrap()).width(Length::Fill).into()]).push_maybe(close).into();
        }
        if self.window.width < NARROW {
            let top = line(fields).push_maybe(close);
            return column::with_capacity(2).spacing(4).push(top).push(line(buttons).wrap()).into();
        }
        line(fields.into_iter().chain(buttons).collect()).push_maybe(close).into()
    }

    /// The height of a list in a panel, so that the text keeps most of the window.
    fn list_height(&self, most: f32) -> Length {
        Length::Fixed((self.window.height * 0.3).min(most))
    }

    fn toggle(label: &'static str, name: &'static str, on: bool, m: Message) -> Element<'static, Message> {
        button::custom(text::body(label)).name(name).padding([4, 8]).class(lapin_ux_ui::nav_item(on)).on_press(m).into()
    }

    fn panel_view(&self) -> Option<Element<'_, Message>> {
        let mut c = column::with_capacity(3).spacing(4).padding([4, 8]);
        match self.panel {
            Panel::None => return None,
            Panel::Print => {}
            Panel::Find | Panel::Replace => {
                let find = widget::text_input("Find", &self.q.text)
                    .id(self.find_id.clone())
                    .on_input(Message::FindText)
                    .on_submit(|_| Message::FindNext)
                    .width(Length::Fill);
                c = c.push(self.bar(
                    vec![find.into()],
                    vec![
                        button::standard("Previous").on_press(Message::FindPrev).into(),
                        button::standard("Next").on_press(Message::FindNext).into(),
                        Self::toggle("Aa", "Match case", self.q.match_case, Message::ToggleCase),
                        Self::toggle("W", "Whole word", self.q.whole_word, Message::ToggleWord),
                        Self::toggle(".*", "Regular expression", self.q.regex, Message::ToggleRegex),
                    ],
                    Some("Close search"),
                ));
                if self.panel == Panel::Replace {
                    let with = widget::text_input("Replace with", &self.repl).on_input(Message::ReplText).on_submit(|_| Message::ReplaceOne).width(Length::Fill);
                    c = c.push(self.bar(
                        vec![with.into()],
                        vec![
                            button::standard("Replace").on_press(Message::ReplaceOne).into(),
                            button::standard("Replace all").on_press(Message::ReplaceAll).into(),
                        ],
                        None,
                    ));
                }
            }
            Panel::Goto => {
                c = c.push(
                    row::with_capacity(3)
                        .spacing(4)
                        .align_y(Alignment::Center)
                        .push(
                            widget::text_input("Line or line:column", &self.goto)
                                .id(self.goto_id.clone())
                                .on_input(Message::GotoText)
                                .on_submit(|_| Message::GotoSubmit)
                                .width(Length::Fill),
                        )
                        .push(button::suggested("Go").on_press(Message::GotoSubmit))
                        .push(button::icon(widget::icon::from_name("window-close-symbolic").size(14)).name("Close").on_press(Message::ClosePanel)),
                );
            }
            Panel::Files => {
                let what = widget::text_input("Find in the folder of this file", &self.q.text)
                    .id(self.files_id.clone())
                    .on_input(Message::FindText)
                    .on_submit(|_| Message::FilesRun)
                    .width(Length::Fill);
                let width = if self.window.width < NARROW { 110.0 } else { 160.0 };
                let which = widget::text_input("Files, e.g. *.rs", &self.files_filter).on_input(Message::FilesFilter).on_submit(|_| Message::FilesRun).width(width);
                c = c.push(self.bar(
                    vec![what.into(), which.into()],
                    vec![
                        Self::toggle("Aa", "Match case", self.q.match_case, Message::ToggleCase),
                        Self::toggle(".*", "Regular expression", self.q.regex, Message::ToggleRegex),
                        button::suggested("Search").on_press(Message::FilesRun).into(),
                    ],
                    Some("Close"),
                ));
                if !self.hits.is_empty() {
                    let mut list = column::with_capacity(self.hits.len()).spacing(1);
                    for (i, h) in self.hits.iter().enumerate().take(200) {
                        let name = h.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        list = list.push(
                            button::custom(text::body(format!("{name}:{}  {}", h.line + 1, h.text.trim())))
                                .width(Length::Fill)
                                .padding([2, 8])
                                .class(lapin_ux_ui::nav_item(false))
                                .on_press(Message::OpenHit(i)),
                        );
                    }
                    c = c.push(widget::scrollable(list).height(self.list_height(160.0)));
                }
            }
            Panel::Complete => {
                let t = &self.tabs[self.active];
                let (_, prefix) = complete_prefix(t);
                let words = outline::completions(&t.buf.text(), &prefix, &t.lang, 12);
                let mut r: Vec<Element<'_, Message>> = Vec::with_capacity(words.len());
                if words.is_empty() {
                    r.push(text::body("No suggestions. Type a few letters first.").into());
                }
                for w in words {
                    r.push(button::standard(w.clone()).on_press(Message::CompletePick(w)).into());
                }
                c = c.push(self.bar(Vec::new(), r, Some("Close")));
            }
            Panel::Outline => {
                let t = &self.tabs[self.active];
                let syms = outline::symbols(&t.buf.text(), &t.lang);
                c = c.push(
                    row::with_capacity(2)
                        .spacing(4)
                        .align_y(Alignment::Center)
                        .push(text::heading(format!("Function list ({})", syms.len())).width(Length::Fill))
                        .push(button::icon(widget::icon::from_name("window-close-symbolic").size(14)).name("Close").on_press(Message::ClosePanel)),
                );
                if syms.is_empty() {
                    c = c.push(text::body("Nothing to list in this file."));
                } else {
                    let mut list = column::with_capacity(syms.len()).spacing(1);
                    for s in syms.iter().take(2000) {
                        let pad = "    ".repeat(s.depth.min(8));
                        list = list.push(
                            button::custom(text::body(format!("{pad}{}  {}   :{}", s.kind, s.name, s.line + 1)))
                                .width(Length::Fill)
                                .padding([2, 8])
                                .class(lapin_ux_ui::nav_item(false))
                                .on_press(Message::OutlineJump(s.line)),
                        );
                    }
                    c = c.push(widget::scrollable(list).height(self.list_height(200.0)));
                }
            }
        }
        if self.panel == Panel::Print {
            let mut r: Vec<Element<'_, Message>> = Vec::with_capacity(self.printers.len() + 6);
            if self.printers.is_empty() {
                r.push(text::body("No printer found. You can still save a PDF.").into());
            } else {
                r.push(text::body("Printer").into());
                for p in &self.printers {
                    let on = self.printer.as_deref() == Some(p.as_str());
                    r.push(button::custom(text::body(p.clone())).padding([4, 8]).class(lapin_ux_ui::nav_item(on)).on_press(Message::PickPrinter(p.clone())).into());
                }
                r.push(text::body("Copies").into());
                r.push(button::standard("-").name("Fewer copies").on_press(Message::Copies(-1)).into());
                r.push(text::body(self.copies.to_string()).into());
                r.push(button::standard("+").name("More copies").on_press(Message::Copies(1)).into());
                r.push(button::suggested("Print").on_press(Message::PrintRun).into());
            }
            r.push(button::standard("Save as PDF...").on_press(Message::Cmd(Cmd::SavePdf)).into());
            c = c.push(self.bar(Vec::new(), r, Some("Close")));
        }
        Some(lapin_ux_ui::a11y::group("Search", c))
    }

    fn status_bar(&self) -> Element<'_, Message> {
        let t = &self.tabs[self.active];
        let c = t.buf.caret;
        let mut left = format!("Ln {}, Col {}", c.line + 1, c.col + 1);
        if t.buf.has_selection() {
            left.push_str(&format!("   Sel {}", t.buf.selected_chars()));
        }
        let narrow = self.window.width < NARROW;
        if !narrow {
            left.push_str(&format!("   {} chars, {} lines", t.buf.len_chars(), t.buf.line_count()));
        }
        let mut right = format!("{}   {}   {}   {}", eol_short(t.eol), t.enc.label(), t.lang, if self.overwrite { "OVR" } else { "INS" });
        if narrow {
            right = format!("{}   {}", t.enc.label(), t.lang);
        }
        if t.readonly {
            right = format!("Read-only   {right}");
        }
        let mut r = row::with_capacity(4)
            .spacing(16)
            .padding([3, 10])
            .align_y(Alignment::Center)
            .push(text::caption(left))
            .push(container(text::caption(self.status.clone())).width(Length::Fill))
            .push(text::caption(right));
        if let update::State::Newer(v, _) = &self.update {
            r = r.push(button::custom(text::caption(if narrow { "Update".to_string() } else { format!("Whisker {v} is available") })).padding([0, 6]).class(lapin_ux_ui::nav_item(true)).on_press(Message::PrefsPage(PrefPage::Updates)));
        }
        lapin_ux_ui::a11y::group("Status bar", r)
    }
}

/// A file name for a tab. A long one loses its middle, so the type stays.
fn short_name(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    if c.len() <= 30 {
        return name.to_string();
    }
    let (start, end): (String, String) = (c[..18].iter().collect(), c[c.len() - 10..].iter().collect());
    format!("{start}\u{2026}{end}")
}

fn main() -> cosmic::iced::Result {
    lapin_ux_core::crash::install("whisker");
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()))
        .log_internal_errors(false)
        .init();
    let files: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let settings = AppSettings::default()
        .size(START_SIZE)
        .size_limits(cosmic::iced::Limits::NONE.min_width(360.0).min_height(300.0));
    cosmic::app::run::<App>(settings, files)
}
