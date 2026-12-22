//! Buffers: content addressed by id, edited by char offset.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use ropey::Rope;
use serde::Deserialize;

use crate::settings::Indent;
use crate::settings::{FaceName, LineNumbers};
use crate::syntax::indent::Indentation;
use crate::syntax::{self, Parse, Syntax};
use crate::terminal::{ShellCommand, Terminal};
use crate::workspace::WorkspaceId;
use crate::{AgentId, TerminalId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BufferId(u64);

impl BufferId {
    /// The id's number, unique within one process.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// A position in one buffer that follows edits; ids are not reused within a buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(u64);

/// What a marker does when text is inserted exactly at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertionType {
    /// Stays before the inserted text.
    Stay,
    /// Moves past the inserted text.
    Advance,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NoSuchBuffer(BufferId),
    OutOfRange,
    ReadOnly,
    /// The edit touches text before the prompt boundary.
    TextReadOnly,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::NoSuchBuffer(id) => write!(f, "no buffer {}", id.0),
            Error::OutOfRange => f.write_str("position out of range"),
            Error::ReadOnly => f.write_str("Buffer is read-only"),
            Error::TextReadOnly => f.write_str("Text is read-only"),
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for String {
    fn from(err: Error) -> Self {
        err.to_string()
    }
}

impl From<ropey::Error> for Error {
    fn from(_: ropey::Error) -> Self {
        Error::OutOfRange
    }
}

/// `base`, or `base<2>`, `base<3>`, ... while `taken` says the name is in use.
pub(crate) fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_string();
    for n in 2.. {
        if !taken(&name) {
            break;
        }
        name = format!("{base}<{n}>");
    }
    name
}

/// The name of the `*scratch*` of the workspace named `workspace`.
pub(crate) fn scratch_name(workspace: &str) -> String {
    format!("*scratch*<{workspace}>")
}

/// The last component of `path`, or the whole path when it has none, such as `/`.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Every buffer in the core. Ids only increase, so a stale id never finds a newer buffer.
#[derive(Default)]
pub struct Buffers {
    next: u64,
    map: BTreeMap<BufferId, Buffer>,
    /// Every buffer, most recently shown first; new buffers go last, as in Emacs's `buffer-list`.
    recent: Vec<BufferId>,
    /// The current workspace, which owns every buffer made from now on; `None` in the lobby.
    pub(crate) workspace: Option<WorkspaceId>,
    /// A buffer visiting a file was made or killed since the watch set last looked.
    pub(crate) files_changed: bool,
}

impl Buffers {
    pub fn create(&mut self, name: &str) -> BufferId {
        self.add(Buffer {
            name: name.to_string(),
            workspace: self.workspace,
            view: None,
            text: Rope::new(),
            kind: Kind::Text,
            file: None,
            read_only: false,
            truncate_lines: false,
            like: None,
            line_numbers: None,
            unkillable: false,
            modified: false,
            tick: 0,
            markers: BTreeMap::from([(MarkerId(0), (0, InsertionType::Stay))]),
            next_marker: 1,
            props: Vec::new(),
            by_start: Vec::new(),
            reach: Vec::new(),
            folds: 0,
            in_order: true,
            history: History::default(),
            major_mode: "fundamental-mode",
            minor_modes: Vec::new(),
            point: MarkerId(0),
            syntax: None,
        })
    }

    /// A new unkillable `*scratch*<workspace>`.
    pub(crate) fn create_scratch(&mut self, workspace: &str) -> BufferId {
        let id = self.create(&scratch_name(workspace));
        self.map.get_mut(&id).expect("just created").unkillable = true;
        id
    }

    /// A new read-only buffer named `name`, made unique, holding terminal `id`'s grid.
    pub fn create_terminal(&mut self, name: &str, id: TerminalId, terminal: Terminal) -> BufferId {
        let buffer_id = self.create(&unique(name, |n| self.find(n).is_some()));
        let buffer = self.map.get_mut(&buffer_id).expect("just created");
        buffer.kind = Kind::Terminal {
            id,
            terminal: Box::new(terminal),
            copy: None,
            commands: Vec::new(),
        };
        buffer.read_only = true;
        buffer.major_mode = "vterm-mode";
        buffer_id
    }

    /// Renames buffer `id` to `name`, appending `<2>`, `<3>`, ... while another buffer has it.
    pub(crate) fn rename(&mut self, id: BufferId, name: &str) {
        let taken = |n: &str| (self.map.iter()).any(|(&b, buffer)| b != id && buffer.name == n);
        let name = unique(name, taken);
        if let Some(buffer) = self.map.get_mut(&id) {
            buffer.name = name;
        }
    }

    /// A buffer visiting `path`, holding `text` already read from it.
    pub fn create_for_file(&mut self, path: &Path, text: &str) -> BufferId {
        self.create_for_prepared_file(path, Rope::from_str(text))
    }

    pub(crate) fn create_for_prepared_file(&mut self, path: &Path, text: Rope) -> BufferId {
        let id = self.create(&file_name(path));
        let buffer = self.map.get_mut(&id).expect("just created");
        buffer.syntax = Syntax::for_file(path, &text);
        buffer.text = text;
        buffer.file = Some(FileState {
            path: path.to_path_buf(),
            ..FileState::default()
        });
        self.files_changed = true;
        id
    }

    /// Adds `buffer`, appending `<2>`, `<3>`, ... to its name while another buffer has it.
    fn add(&mut self, mut buffer: Buffer) -> BufferId {
        buffer.name = unique(&buffer.name, |name| {
            self.map.values().any(|b| b.name == name)
        });
        let id = BufferId(self.next);
        self.next += 1;
        self.map.insert(id, buffer);
        self.recent.push(id);
        id
    }

    /// Every buffer, most recently shown first.
    pub(crate) fn recent(&self) -> impl Iterator<Item = (BufferId, &Buffer)> {
        self.recent.iter().map(|&id| (id, &self.map[&id]))
    }

    /// Makes buffer `id` the most recently shown.
    pub(crate) fn raise(&mut self, id: BufferId) {
        self.recent.retain(|&b| b != id);
        self.recent.insert(0, id);
    }

    /// The buffer named `name`.
    pub fn find(&self, name: &str) -> Option<BufferId> {
        self.map
            .iter()
            .find(|(_, b)| b.name == name)
            .map(|(&id, _)| id)
    }

    /// The buffer named `name` that the current workspace owns, or `*Messages*`.
    pub(crate) fn find_here(&self, name: &str) -> Option<BufferId> {
        self.find(name).filter(|&id| self.is_here(id))
    }

    /// Buffer `id` belongs to the current workspace or to none, and to no view.
    pub(crate) fn is_here(&self, id: BufferId) -> bool {
        let buffer = &self.map[&id];
        buffer.view.is_none() && buffer.workspace.is_none_or(|w| Some(w) == self.workspace)
    }

    /// The current workspace's buffer visiting `path`.
    pub fn visiting(&self, path: &Path) -> Option<BufferId> {
        self.visiting_in(path, self.workspace)
    }

    /// Workspace `workspace`'s buffer visiting `path`.
    pub(crate) fn visiting_in(
        &self,
        path: &Path,
        workspace: Option<WorkspaceId>,
    ) -> Option<BufferId> {
        self.map
            .iter()
            .find(|(_, b)| b.workspace == workspace && b.path() == Some(path))
            .map(|(&id, _)| id)
    }

    pub fn get(&self, id: BufferId) -> Option<&Buffer> {
        self.map.get(&id)
    }

    pub fn get_mut(&mut self, id: BufferId) -> Option<&mut Buffer> {
        self.map.get_mut(&id)
    }

    /// Every buffer, in any workspace.
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = (BufferId, &mut Buffer)> {
        self.map.iter_mut().map(|(&id, b)| (id, b))
    }

    pub fn kill(&mut self, id: BufferId) -> Result<Buffer, Error> {
        self.recent.retain(|&b| b != id);
        let buffer = self.map.remove(&id).ok_or(Error::NoSuchBuffer(id))?;
        // A terminal's repository is in the watch set too.
        self.files_changed |= buffer.file.is_some() || matches!(buffer.kind, Kind::Terminal { .. });
        Ok(buffer)
    }
}

/// What kind of buffer it is, with what only that kind holds.
pub(crate) enum Kind {
    Text,
    /// A terminal's grid, copy mode's text built from its scrollback while in copy mode, and in
    /// copy mode each command's marks in the text, sorted by start. Its `text` stays empty.
    Terminal {
        id: TerminalId,
        terminal: Box<Terminal>,
        copy: Option<Rope>,
        commands: Vec<ShellCommand>,
    },
    /// Agent session `agent`'s transcript, with a `Stay` marker at its prompt area: the text
    /// before it is read-only.
    Session {
        agent: AgentId,
        prompt: MarkerId,
    },
    /// `*Workspaces*`: what it lists, and each row's line.
    WorkspaceList {
        snapshot: crate::workspace_list::Snapshot,
        rows: Vec<(usize, crate::workspace_list::Row)>,
    },
    /// `*Sessions*`.
    SessionList(crate::sessions::SessionList),
    /// The diff view's changed-file list.
    DiffList(crate::diff::DiffList),
}

static EMPTY: LazyLock<Rope> = LazyLock::new(Rope::new);

/// A visited file and what the buffer knows of it.
#[derive(Default)]
pub struct FileState {
    pub path: PathBuf,
    /// The file's line breaks are CRLF, written back on save.
    pub crlf: bool,
    /// The file starts with a UTF-8 byte-order mark, written back on save.
    pub bom: bool,
    /// The hash of the file's bytes as last loaded or saved; `None` when there was no file.
    pub disk: Option<u64>,
    /// The file was found deleted on disk; a save writes it back.
    pub deleted: bool,
    /// The hash of the disk version its unsaved edits conflict with, until resolved.
    pub conflict: Option<u64>,
    /// Focusing it already asked about `conflict`; a save still asks.
    pub conflict_asked: bool,
    /// The repository of the visited file, if it is in one.
    pub head: Option<crate::Head>,
    /// `head` was asked for since it last may have changed.
    pub head_asked: bool,
    pub(crate) language_version: Option<String>,
    pub(crate) version_asked: bool,
    pub(crate) version_request: u64,
    /// What its `.editorconfig` files set.
    pub(crate) editor_config: crate::settings::Language,
    /// The `FileOp::EditorConfig` that last asked for it; 0 to ask.
    pub(crate) editor_config_request: u64,
}

pub struct Buffer {
    pub name: String,
    /// The workspace that owns it; `None` only for the global `*Messages*`.
    pub workspace: Option<WorkspaceId>,
    /// The temporary view that made it and kills it on exit; `None` for the workspace's own.
    pub(crate) view: Option<crate::view::ViewId>,
    text: Rope,
    pub(crate) kind: Kind,
    /// The file it visits.
    pub file: Option<FileState>,
    pub read_only: bool,
    /// Long lines are cut at the window edge instead of wrapping, as Emacs's `truncate-lines`.
    pub truncate_lines: bool,
    /// The file whose grammar it took, for a fileless buffer showing a file's text.
    like: Option<PathBuf>,
    /// `display-line-numbers-mode`'s choice for this buffer; `None` follows the setting.
    pub line_numbers: Option<bool>,
    /// `kill-buffer` refuses it; killing its workspace still kills it.
    pub unkillable: bool,
    modified: bool,
    /// Counts text changes, like Emacs's `buffer-modified-tick`.
    tick: u64,
    // shortcut: every edit walks all markers, two per property, so a long session transcript holds thousands; index them when typing in one lags.
    markers: BTreeMap<MarkerId, (usize, InsertionType)>,
    next_marker: u64,
    /// Text properties as (start, end) marker pairs, in their layering order (see `in_order`).
    props: Vec<(MarkerId, MarkerId, Prop)>,
    /// Indices into `props` sorted by start, which edits keep: every start advances and every
    /// end stays, so neither starts nor ends ever pass each other. Empty while `in_order`,
    /// where `props` is sorted by start itself.
    by_start: Vec<u32>,
    /// At each slot of `by_start`, the property with the largest end up to it, so
    /// `properties_near` can bisect for the first one reaching a position.
    reach: Vec<u32>,
    /// How many properties hide text, empty ones included.
    folds: usize,
    /// While starts and ends each ascend from one property to the next, a new one goes to its
    /// sorted place; once one breaks that, new ones go last. This sets only the stored order,
    /// which layers them.
    in_order: bool,
    history: History,
    /// Names the major mode's keymap in `Core`.
    pub major_mode: &'static str,
    /// Names the minor modes' keymaps in `Core`, highest priority first.
    pub minor_modes: Vec<&'static str>,
    /// The point of the last window that stopped showing this buffer, where the next one starts.
    pub point: MarkerId,
    /// The parse of a file in a language aiditor highlights.
    syntax: Option<Syntax>,
}

/// One recorded edit: where, and the text inserted or deleted there.
#[derive(Clone, Debug)]
enum Change {
    Insert(usize, String),
    Delete(usize, String),
}

/// The edits of one command, and point before and after it.
struct Group {
    changes: Vec<Change>,
    before: usize,
    after: usize,
}

// shortcut: history grows without bound; cap it when long sessions show memory growth.
#[derive(Default)]
struct History {
    undo: Vec<Group>,
    redo: Vec<Group>,
    /// The last undo group still takes edits.
    open: bool,
    /// Point at the last boundary, for the next group.
    before: Option<usize>,
}

/// Colors as 0xRRGGBB, `None` keeping whatever is under it, and font attributes, added to those
/// under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Face {
    pub fg: Option<u32>,
    pub bg: Option<u32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// The colour of a 1px rounded box around the run, which adds no width.
    #[serde(rename = "box")]
    pub boxed: Option<u32>,
}

impl Face {
    /// This face drawn over `under`.
    pub fn over(self, under: Face) -> Face {
        Face {
            fg: self.fg.or(under.fg),
            bg: self.bg.or(under.bg),
            bold: self.bold || under.bold,
            italic: self.italic || under.italic,
            underline: self.underline || under.underline,
            strike: self.strike || under.strike,
            boxed: self.boxed.or(under.boxed),
        }
    }
}

/// One layer of a stored face, named so a theme change needs no rewrite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceRef {
    Face(FaceName),
    /// A syntax capture's face.
    Syntax(&'static str),
    /// An ANSI colour's index, as text colour or background.
    Fg(u8),
    Bg(u8),
    Bold,
    Italic,
    Underline,
    Strike,
    /// A face already resolved, like a syntax highlight of text no buffer shows.
    Is(Face),
}

/// Something drawn across a whole line, in a face's `bg` or, for a rule, its `fg`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decoration {
    Background(FaceName),
    /// A rule beside the line, like the one beside tool calls.
    Rule(FaceName),
    /// A bar in the left margin, wider than a rule, like the one beside the message at point.
    Bar(FaceName),
    /// The line's text, and its background, start this many columns in, which it wraps short of.
    Indent(usize),
    /// A 1 px line across the window at the line's top, or else its bottom.
    Border {
        top: bool,
        face: FaceName,
    },
    /// A 1 px line through the middle of the line, where it has no text.
    HRule(FaceName),
    /// The line's text in a smaller font at the top of its row, as a session's timings under
    /// their block. The row keeps its height and its cells their width.
    Small,
    /// A drawn table's line: `separator` rules at the char columns `edges`, along its bottom when
    /// it is its row's `last` and its top when it is the table's `first`. The line is cut at the
    /// window's edge, never wrapped.
    Table {
        edges: Vec<isize>,
        first: bool,
        last: bool,
    },
}

/// An icon from the set bundled with the frontend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Book,
    Magnifier,
    Pencil,
    Terminal,
    Globe,
    Wrench,
}

/// A text property on a char range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prop {
    Face(Face),
    /// Layers resolved against the theme at each redisplay, later ones on top.
    Named(Vec<FaceRef>),
    /// Hidden text, shown as this placeholder (empty for none).
    Invisible(String),
    /// Applies to every line the range touches.
    Line(Decoration),
    /// A space drawn wide enough to end the rest of its line in the window's last column, or as
    /// one space when the line doesn't fit, as Emacs's `(space :align-to right)`.
    AlignRight,
    /// An icon painted over the range's two spaces, which stay plain text.
    Icon(Icon),
    /// Text drawn in place of the range, a piece per face, as Emacs's `display` string.
    Display(Vec<(String, Vec<FaceRef>)>),
    /// The destination of the link shown in the range, whose markup isn't in the text.
    Url(String),
}

impl Prop {
    /// Whether it hides the text of its range.
    fn folds(&self) -> bool {
        matches!(self, Prop::Invisible(_) | Prop::Display(_))
    }
}

impl Buffer {
    /// The chars a visual row holds in a window `cols` wide and whether rows break at words, or
    /// `None` when long lines are cut instead; the last column is left for the `\` marker.
    pub(crate) fn wrap(&self, cols: usize) -> Option<(usize, bool)> {
        let prose = (self
            .path()
            .or(self.like.as_deref())
            .and_then(Path::extension))
        .is_some_and(|e| ["md", "markdown", "txt"].iter().any(|p| e == *p));
        let word = prose || self.major_mode == crate::agents::MODE;
        // The minibuffer and fitted list rows each occupy one visual row.
        let truncate = self.truncate_lines
            || self.workspace_list().is_some()
            || self.diff_list().is_some()
            || self.major_mode == "minibuffer-mode";
        (!truncate && cols >= 2).then(|| (cols - 1, word))
    }

    /// Whether it can show line numbers: a file, `*scratch*` or `*Messages*`, the only unkillable
    /// buffers; the design draws no gutter in sessions, terminals or grep.
    pub(crate) fn numbered(&self) -> bool {
        self.file.is_some() || self.unkillable
    }

    /// How this buffer's lines are numbered under the `line_numbers` setting.
    pub(crate) fn line_numbers(&self, setting: LineNumbers) -> LineNumbers {
        match (self.numbered(), self.line_numbers, setting) {
            (false, _, _) | (_, Some(false), _) => LineNumbers::Off,
            (_, Some(true), LineNumbers::Off) => LineNumbers::Absolute,
            _ => setting,
        }
    }

    /// The path of the file it visits.
    pub fn path(&self) -> Option<&Path> {
        self.file.as_ref().map(|f| f.path.as_path())
    }

    pub fn text(&self) -> &Rope {
        match &self.kind {
            Kind::Terminal { copy, .. } => copy.as_ref().unwrap_or(&EMPTY),
            _ => &self.text,
        }
    }

    /// Whether this terminal buffer is in copy mode.
    pub(crate) fn copy_mode(&self) -> bool {
        matches!(self.kind, Kind::Terminal { copy: Some(_), .. })
    }

    /// Sets a terminal buffer's copy-mode text, `None` to leave copy mode, past read-only and
    /// without undo, dropping the old text's properties; markers past its end move to it.
    pub(crate) fn set_copy_text(&mut self, text: Option<Rope>) {
        let Kind::Terminal { copy, commands, .. } = &mut self.kind else {
            return;
        };
        *copy = text;
        commands.clear();
        for (start, end, _) in std::mem::take(&mut self.props) {
            self.markers.remove(&start);
            self.markers.remove(&end);
        }
        self.by_start.clear();
        self.reach.clear();
        (self.folds, self.in_order) = (0, true);
        self.minor_modes.retain(|&m| m != "vterm-copy-mode");
        if self.copy_mode() {
            self.minor_modes.push("vterm-copy-mode");
        }
        let len = self.len_chars();
        for (pos, _) in self.markers.values_mut() {
            *pos = (*pos).min(len);
        }
        self.tick += 1;
    }

    /// In copy mode, each command's marks in the text, sorted by start.
    pub(crate) fn commands(&self) -> &[ShellCommand] {
        match &self.kind {
            Kind::Terminal { commands, .. } => commands,
            _ => &[],
        }
    }

    pub fn terminal(&self) -> Option<&Terminal> {
        match &self.kind {
            Kind::Terminal { terminal, .. } => Some(terminal),
            _ => None,
        }
    }

    pub(crate) fn terminal_mut(&mut self) -> Option<&mut Terminal> {
        match &mut self.kind {
            Kind::Terminal { terminal, .. } => Some(terminal),
            _ => None,
        }
    }

    pub fn insert(&mut self, char_idx: usize, text: &str) -> Result<(), Error> {
        self.raw_insert(char_idx, text)?;
        self.record(Change::Insert(char_idx, text.to_string()));
        Ok(())
    }

    pub fn delete(&mut self, range: Range<usize>) -> Result<(), Error> {
        let deleted = self.text().get_slice(range.clone()).map(String::from);
        self.raw_delete(range.clone())?;
        self.record(Change::Delete(range.start, deleted.unwrap_or_default()));
        Ok(())
    }

    /// Appends `text` at the end, past read-only and without undo, as Emacs logs to `*Messages*`.
    /// The tick stays, so a command's own echo does not count as its edit and deactivate the mark.
    pub fn append(&mut self, text: &str) {
        let (read_only, tick) = (std::mem::take(&mut self.read_only), self.tick);
        let end = self.len_chars();
        self.raw_insert(end, text).expect("the end is in range");
        (self.read_only, self.tick) = (read_only, tick);
    }

    /// Removes the first lines past the last `keep` newline-ended ones, as `append` writes.
    pub(crate) fn keep_last_lines(&mut self, keep: usize) {
        let text = self.text();
        // The empty line after the last newline isn't one.
        let lines = text.len_lines() - 1;
        if lines <= keep {
            return;
        }
        let end = text.line_to_char(lines - keep);
        let (read_only, tick) = (std::mem::take(&mut self.read_only), self.tick);
        self.raw_delete(0..end).expect("the start is in range");
        (self.read_only, self.tick) = (read_only, tick);
    }

    /// Inserts `text` at `at`, before the prompt boundary, past read-only and without undo,
    /// moving the undo history's positions from `at` on along with the text.
    pub(crate) fn insert_output(&mut self, at: usize, text: &str) {
        self.replace_output(at..at, text);
    }

    /// Replaces `range` with `text` as `insert_output` inserts, the undo history's positions
    /// from the range's end on moving by the change in length.
    pub(crate) fn replace_output(&mut self, range: Range<usize>, text: &str) {
        let read_only = std::mem::take(&mut self.read_only);
        // Output goes before a session's prompt, whose guard is only for typing.
        let session = matches!(self.kind, Kind::Session { .. })
            .then(|| std::mem::replace(&mut self.kind, Kind::Text));
        (self.raw_delete(range.clone()))
            .and_then(|()| self.raw_insert(range.start, text))
            .expect("output goes inside the text");
        self.read_only = read_only;
        if let Some(kind) = session {
            self.kind = kind;
        }
        let (at, n) = (range.end, text.chars().count());
        let shift = |pos: &mut usize| {
            if *pos >= at {
                *pos = *pos - range.len() + n;
            }
        };
        let h = &mut self.history;
        h.before.as_mut().map(shift);
        for group in h.undo.iter_mut().chain(&mut h.redo) {
            shift(&mut group.before);
            shift(&mut group.after);
            for change in &mut group.changes {
                match change {
                    Change::Insert(pos, _) | Change::Delete(pos, _) => shift(pos),
                }
            }
        }
    }

    /// Forgets every undo and redo group.
    pub(crate) fn clear_undo(&mut self) {
        self.history = History::default();
    }

    /// Where the prompt boundary is, 0 without one.
    pub(crate) fn prompt_start(&self) -> usize {
        self.prompt().and_then(|m| self.marker(m)).unwrap_or(0)
    }

    /// A session buffer's prompt marker.
    pub(crate) fn prompt(&self) -> Option<MarkerId> {
        match self.kind {
            Kind::Session { prompt, .. } => Some(prompt),
            _ => None,
        }
    }

    /// What a workspace list lists.
    pub(crate) fn workspace_list(&self) -> Option<&crate::workspace_list::Snapshot> {
        match &self.kind {
            Kind::WorkspaceList { snapshot, .. } => Some(snapshot),
            _ => None,
        }
    }

    /// A workspace list's rows, each with its line.
    pub(crate) fn workspace_rows(&self) -> &[(usize, crate::workspace_list::Row)] {
        match &self.kind {
            Kind::WorkspaceList { rows, .. } => rows,
            _ => &[],
        }
    }

    pub(crate) fn session_list(&self) -> Option<&crate::sessions::SessionList> {
        match &self.kind {
            Kind::SessionList(list) => Some(list),
            _ => None,
        }
    }

    pub(crate) fn session_list_mut(&mut self) -> Option<&mut crate::sessions::SessionList> {
        match &mut self.kind {
            Kind::SessionList(list) => Some(list),
            _ => None,
        }
    }

    pub(crate) fn diff_list(&self) -> Option<&crate::diff::DiffList> {
        match &self.kind {
            Kind::DiffList(list) => Some(list),
            _ => None,
        }
    }

    pub(crate) fn diff_list_mut(&mut self) -> Option<&mut crate::diff::DiffList> {
        match &mut self.kind {
            Kind::DiffList(list) => Some(list),
            _ => None,
        }
    }

    /// The agent whose session buffer it is.
    pub(crate) fn agent(&self) -> Option<AgentId> {
        match self.kind {
            Kind::Session { agent, .. } => Some(agent),
            _ => None,
        }
    }

    /// Ends the open undo group with point at `point`; the next edit starts a group with point there.
    pub fn undo_boundary(&mut self, point: usize) {
        let h = &mut self.history;
        if std::mem::take(&mut h.open) {
            h.undo.last_mut().expect("open group exists").after = point;
        }
        h.before = Some(point);
    }

    /// Reverts the last undo group; returns point before it, or `None` with nothing to undo.
    pub fn undo(&mut self) -> Option<usize> {
        self.history.open = false;
        let group = self.history.undo.pop()?;
        for change in group.changes.iter().rev() {
            self.apply(change, true);
        }
        let point = group.before;
        self.history.redo.push(group);
        Some(point)
    }

    /// Re-applies the last undone group; returns point after it, or `None` with nothing to redo.
    pub(crate) fn redo(&mut self) -> Option<usize> {
        let group = self.history.redo.pop()?;
        for change in &group.changes {
            self.apply(change, false);
        }
        let point = group.after;
        self.history.undo.push(group);
        Some(point)
    }

    /// Applies `change`, or its inverse, without recording it.
    fn apply(&mut self, change: &Change, inverse: bool) {
        let result = match (change, inverse) {
            (Change::Insert(at, text), false) | (Change::Delete(at, text), true) => {
                self.raw_insert(*at, text)
            }
            (Change::Insert(at, text), true) | (Change::Delete(at, text), false) => {
                self.raw_delete(*at..*at + text.chars().count())
            }
        };
        result.expect("history replays onto the text it was recorded on");
    }

    fn record(&mut self, change: Change) {
        let (at, text) = match &change {
            Change::Insert(at, text) | Change::Delete(at, text) => (*at, text),
        };
        if text.is_empty() {
            return;
        }
        let h = &mut self.history;
        h.redo.clear();
        if !h.open {
            h.open = true;
            h.undo.push(Group {
                changes: Vec::new(),
                before: h.before.take().unwrap_or(at),
                after: at,
            });
        }
        let group = h.undo.last_mut().expect("open group exists");
        // Until a boundary says where point went, assume just after the edit.
        group.after = match change {
            Change::Insert(..) => at + text.chars().count(),
            Change::Delete(..) => at,
        };
        group.changes.push(change);
    }

    fn raw_insert(&mut self, char_idx: usize, text: &str) -> Result<(), Error> {
        if self.read_only && !text.is_empty() {
            return Err(Error::ReadOnly);
        }
        if char_idx < self.prompt_start() && !text.is_empty() {
            return Err(Error::TextReadOnly);
        }
        let start = (self.syntax.is_some() && char_idx <= self.len_chars())
            .then(|| syntax::position(self.text(), char_idx));
        match self.kind {
            // Not even the paths past read-only edit a grid.
            Kind::Terminal { .. } if !text.is_empty() => return Err(Error::ReadOnly),
            Kind::Terminal { .. } => {}
            _ => self.text.try_insert(char_idx, text)?,
        }
        let n = text.chars().count();
        if let Some(start) = start {
            let new_end = syntax::position(self.text(), char_idx + n);
            if let Some(syntax) = &mut self.syntax {
                syntax.edit(start, start, new_end);
            }
        }
        for (pos, kind) in self.markers.values_mut() {
            if *pos > char_idx || (*pos == char_idx && *kind == InsertionType::Advance) {
                *pos += n;
            }
        }
        self.modified |= !text.is_empty();
        self.tick += u64::from(!text.is_empty());
        Ok(())
    }

    fn raw_delete(&mut self, range: Range<usize>) -> Result<(), Error> {
        let changed = !range.is_empty();
        if self.read_only && changed {
            return Err(Error::ReadOnly);
        }
        if range.start < self.prompt_start() && changed {
            return Err(Error::TextReadOnly);
        }
        let ends =
            (self.syntax.is_some() && range.start <= range.end && range.end <= self.len_chars())
                .then(|| {
                    (
                        syntax::position(self.text(), range.start),
                        syntax::position(self.text(), range.end),
                    )
                });
        match self.kind {
            Kind::Terminal { .. } if changed => return Err(Error::ReadOnly),
            Kind::Terminal { .. } => {}
            _ => self.text.try_remove(range.clone())?,
        }
        if let (Some(syntax), Some((start, old_end))) = (&mut self.syntax, ends) {
            syntax.edit(start, old_end, start);
        }
        for (pos, _) in self.markers.values_mut() {
            if *pos > range.start {
                *pos = range.start.max(pos.saturating_sub(range.len()));
            }
        }
        self.modified |= changed;
        self.tick += u64::from(changed);
        Ok(())
    }

    pub(crate) fn add_marker(
        &mut self,
        char_idx: usize,
        kind: InsertionType,
    ) -> Result<MarkerId, Error> {
        if char_idx > self.len_chars() {
            return Err(Error::OutOfRange);
        }
        let id = MarkerId(self.next_marker);
        self.next_marker += 1;
        self.markers.insert(id, (char_idx, kind));
        Ok(id)
    }

    /// The marker's offset, or `None` once it is removed.
    pub fn marker(&self, id: MarkerId) -> Option<usize> {
        self.markers.get(&id).map(|&(pos, _)| pos)
    }

    /// Moves a live marker to `char_idx`; a removed one is not brought back.
    pub(crate) fn set_marker(&mut self, id: MarkerId, char_idx: usize) -> Result<(), Error> {
        if char_idx > self.len_chars() {
            return Err(Error::OutOfRange);
        }
        if let Some((pos, _)) = self.markers.get_mut(&id) {
            *pos = char_idx;
        }
        Ok(())
    }

    /// Puts `prop` on `range`; text inserted inside it extends it, at its edges does not.
    pub(crate) fn add_property(&mut self, range: Range<usize>, prop: Prop) -> Result<(), Error> {
        if range.start > range.end || range.end > self.len_chars() {
            return Err(Error::OutOfRange);
        }
        let at = |id| self.markers[&id].0;
        let mut i = self.props.len();
        let was_in_order = self.in_order;
        if self.in_order {
            // Its sorted place, which keeps the order if the ends around it still ascend.
            i = (self.props)
                .partition_point(|&(s, e, _)| (at(s), at(e)) <= (range.start, range.end));
            let before = i.checked_sub(1).map(|j| at(self.props[j].1));
            let after = self.props.get(i).map(|p| at(p.1));
            if before > Some(range.end) || after.is_some_and(|e| e < range.end) {
                (self.in_order, i) = (false, self.props.len());
            }
        }
        if was_in_order && !self.in_order {
            self.by_start = (0..self.props.len() as u32).collect();
        }
        let start = self.add_marker(range.start, InsertionType::Advance)?;
        let end = self.add_marker(range.end, InsertionType::Stay)?;
        self.folds += usize::from(prop.folds());
        self.props.insert(i, (start, end, prop));
        let slot = match self.in_order {
            true => {
                // Those after it moved up one; the slots before reach only properties before it.
                for r in &mut self.reach[i..] {
                    *r += u32::from(*r >= i as u32);
                }
                i
            }
            // Out of order, it went last, so no index moved.
            false => {
                let (start_of, _) = prop_ends(&self.props, &self.markers);
                let slot = (self.by_start).partition_point(|&j| start_of(j) <= range.start);
                self.by_start.insert(slot, i as u32);
                slot
            }
        };
        let i = i as u32;
        let (_, end_of) = prop_ends(&self.props, &self.markers);
        self.reach.insert(slot, i);
        for k in slot..self.reach.len() {
            let here = at_slot(&self.by_start, self.in_order, k);
            let best = match k.checked_sub(1).map(|k| self.reach[k]) {
                Some(before) if end_of(before) >= end_of(here) => before,
                _ => here,
            };
            // Past the new one, an unchanged slot leaves the rest as they were.
            if k > slot && self.reach[k] == best {
                break;
            }
            self.reach[k] = best;
        }
        Ok(())
    }

    /// The first stored invisible property ending at `end`: its index and its start.
    pub(crate) fn fold_ending_at(&self, end: usize) -> Option<(u32, usize)> {
        (self.stored_near(end..end))
            .filter(|(_, r, p)| r.end == end && matches!(p, Prop::Invisible(_)))
            .min_by_key(|&(i, ..)| i)
            .map(|(i, r, _)| (i, r.start))
    }

    /// Moves the end of invisible property `i` from `fold_ending_at` on to `to` and gives it
    /// `placeholder`, keeping its place in the stored order.
    pub(crate) fn extend_fold(&mut self, i: u32, to: usize, placeholder: String) {
        let len = self.len_chars();
        let (_, end, prop) = &mut self.props[i as usize];
        *prop = Prop::Invisible(placeholder);
        let at = &mut self
            .markers
            .get_mut(end)
            .expect("a property's markers live")
            .0;
        assert!(to >= *at && to <= len, "a fold only grows");
        *at = to;
        let (start_of, end_of) = prop_ends(&self.props, &self.markers);
        // Its end raises the reach from its slot until a property reaching further.
        let slot = match self.in_order {
            true => i as usize,
            false => {
                let slot = (self.by_start).partition_point(|&j| start_of(j) < start_of(i));
                let rest = self.by_start[slot..].iter().position(|&j| j == i);
                slot + rest.expect("indexed")
            }
        };
        for k in slot..self.reach.len() {
            let r = self.reach[k];
            if r != i && end_of(r) >= to {
                break;
            }
            self.reach[k] = i;
        }
    }

    /// Recomputes `reach` from `by_start`.
    fn index_reach(&mut self) {
        let (_, end_of) = prop_ends(&self.props, &self.markers);
        let mut best = None;
        self.reach = (0..self.props.len())
            .map(|k| at_slot(&self.by_start, self.in_order, k))
            .map(|i| {
                let b = best.filter(|&b| end_of(b) >= end_of(i)).unwrap_or(i);
                best = Some(b);
                b
            })
            .collect();
    }

    /// Removes every property whose range lies within `range`.
    pub(crate) fn remove_properties(&mut self, range: Range<usize>) {
        let markers = &mut self.markers;
        // Each property's new index, `u32::MAX` once removed.
        let mut kept = 0;
        let mut moved = Vec::with_capacity(self.props.len());
        let folds = &mut self.folds;
        self.props.retain(|(start, end, prop)| {
            let at = |id| markers.get(id).map(|&(pos, _)| pos);
            let inside = at(start) >= Some(range.start) && at(end) <= Some(range.end);
            if inside {
                markers.remove(start);
                markers.remove(end);
                *folds -= usize::from(prop.folds());
                moved.push(u32::MAX);
            } else {
                moved.push(kept);
                kept += 1;
            }
            !inside
        });
        if kept as usize != moved.len() {
            // In order, `by_start` stays empty, as removing keeps the order.
            (self.by_start).retain_mut(|i| {
                *i = moved[*i as usize];
                *i != u32::MAX
            });
            self.index_reach();
        }
    }

    /// The non-empty property ranges touching `range`, from at its start to at its end, in
    /// stored order, then the prompt area's continuation indent.
    pub(crate) fn properties_near(&self, range: Range<usize>) -> Vec<(Range<usize>, &Prop)> {
        let touches = |r: &Range<usize>| r.end >= range.start && r.start <= range.end;
        debug_assert!(
            self.index_holds(),
            "the property index matches the properties"
        );
        let mut near: Vec<_> = self.stored_near(range.clone()).collect();
        near.sort_unstable_by_key(|&(i, ..)| i);
        let mut near: Vec<_> = near.into_iter().map(|(_, r, p)| (r, p)).collect();
        static CONTINUATION: Prop = Prop::Line(Decoration::Indent(2));
        if let Some(continuation) = self.continuation().filter(touches) {
            near.push((continuation, &CONTINUATION));
        }
        near
    }

    /// The prompt's lines after its first, which start under its text, past `> `, as Claude
    /// Code's do; past the end, so an empty last line is inside it too.
    fn continuation(&self) -> Option<Range<usize>> {
        let line = self.text().char_to_line(self.prompt_start()) + 1;
        (self.prompt().is_some() && line < self.text().len_lines())
            .then(|| self.text().line_to_char(line)..self.len_chars() + 1)
    }

    /// The non-empty stored properties touching `range`, each with its index in stored order,
    /// in no set order.
    fn stored_near(
        &self,
        range: Range<usize>,
    ) -> impl Iterator<Item = (u32, Range<usize>, &Prop)> + '_ {
        let (start_of, end_of) = prop_ends(&self.props, &self.markers);
        let index = |k| at_slot(&self.by_start, self.in_order, k);
        let to = partition(self.props.len(), |k| start_of(index(k)) <= range.end);
        let from = self.reach[..to].partition_point(|&i| end_of(i) < range.start);
        (from..to).map(index).filter_map(move |i| {
            let r = start_of(i)..end_of(i);
            let touches = r.end >= range.start && r.start <= range.end;
            (!r.is_empty() && touches).then(|| (i, r, &self.props[i as usize].2))
        })
    }

    /// Whether `by_start` holds every property sorted by start and `reach` its largest ends.
    fn index_holds(&self) -> bool {
        let (start_of, end_of) = prop_ends(&self.props, &self.markers);
        let slots: Vec<_> = (0..self.props.len())
            .map(|k| at_slot(&self.by_start, self.in_order, k))
            .collect();
        let mut all = slots.clone();
        all.sort_unstable();
        let sorted = slots.is_sorted_by_key(|&i| start_of(i));
        let mut max = 0;
        let reach = (slots.iter().zip(&self.reach)).all(|(&i, &r)| {
            max = max.max(end_of(i));
            end_of(r) == max
        });
        all.into_iter().eq(0..self.props.len() as u32) && sorted && reach
    }

    /// `line`, or when it starts inside invisible text, the line after that fold (`down`) or the
    /// fold's first line, as Emacs's `line-move-ignore-invisible`. A line whose start begins a
    /// fold past its newline, like a tool body's hidden fence, shows on the row of the line the
    /// fold ends in: down goes to that line, up past it.
    pub(crate) fn unfolded_line(&self, line: usize, down: bool) -> usize {
        if !self.has_folds() {
            return line;
        }
        let (text, pos) = (self.text(), self.text().line_to_char(line));
        // The first stored one; the kind first, as a range can end past the text.
        let fold = (self.stored_near(pos..pos))
            .filter(|(_, r, p)| {
                p.folds() && (r.start < pos || text.char_to_line(r.end) > line) && pos < r.end
            })
            .min_by_key(|&(i, ..)| i)
            .map(|(_, r, p)| (r, p));
        match fold {
            Some((r, _)) if r.start == pos && down => text.char_to_line(r.end),
            Some((r, _)) if r.start == pos => match line {
                0 => 0,
                _ => self.unfolded_line(line - 1, false),
            },
            Some((r, _)) if down => text.char_to_line(r.end) + 1,
            Some((r, _)) => text.char_to_line(r.start),
            None => line,
        }
    }

    /// The columns an `Indent` decoration puts `line` in.
    /// Whether `line` is a drawn table's, which is cut at the window's edge, never wrapped.
    pub(crate) fn table_line(&self, line: usize) -> bool {
        let start = self.text().line_to_char(line);
        (self.stored_near(start..start))
            .any(|(_, r, p)| r.start == start && matches!(p, Prop::Line(Decoration::Table { .. })))
    }

    pub(crate) fn line_indent(&self, line: usize) -> usize {
        let start = self.text().line_to_char(line);
        let end = self
            .char_idx(line, usize::MAX)
            .unwrap_or(start)
            .max(start + 1);
        // The first stored one, else the prompt's continuation's.
        let stored = (self.stored_near(start..end))
            .filter_map(|(i, r, p)| match p {
                Prop::Line(Decoration::Indent(n)) if r.start < end && r.end > start => {
                    Some((i, *n))
                }
                _ => None,
            })
            .min_by_key(|&(i, _)| i);
        let continued = (self.continuation()).is_some_and(|r| r.start < end && r.end > start);
        stored.map_or(if continued { 2 } else { 0 }, |(_, n)| n)
    }

    /// Whether any property hides text.
    pub(crate) fn has_folds(&self) -> bool {
        self.folds > 0
    }

    /// The non-empty property ranges, in stored order.
    pub fn properties(&self) -> impl Iterator<Item = (Range<usize>, &Prop)> {
        self.props.iter().filter_map(|(s, e, prop)| {
            let range = self.marker(*s)?..self.marker(*e)?;
            (!range.is_empty()).then_some((range, prop))
        })
    }

    /// Brings the syntax tree up to date with the text's edits, saying whether it parsed. Text
    /// over the cut is left to a `Parse`, its edited tree drawn meanwhile.
    pub(crate) fn reparse(&mut self) -> bool {
        match (&mut self.syntax, &self.kind) {
            (Some(syntax), Kind::Text) if self.text.len_bytes() <= syntax::PARSE_CUT => {
                syntax.reparse(&self.text)
            }
            _ => false,
        }
    }

    /// A parse for a service, if its text is over the cut, edited since and none is outstanding.
    pub fn ask_parse(&mut self) -> Option<Parse> {
        match (&mut self.syntax, &self.kind) {
            (Some(syntax), Kind::Text) => syntax.ask(&self.text),
            _ => None,
        }
    }

    /// Takes its outstanding parse's result.
    pub fn parsed(&mut self, parse: Parse) {
        if let Some(syntax) = &mut self.syntax {
            syntax.parsed(parse);
        }
    }

    /// How many markers it holds, properties' included.
    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    /// The indentation its language's rules give a line starting with what follows `at`.
    pub(crate) fn indentation(&mut self, at: usize, indent: &Indent) -> Indentation {
        self.reparse();
        (self.syntax.as_ref()).map_or(Indentation::Unruled, |s| {
            s.indentation(&self.text, at, indent)
        })
    }

    /// The name of the language its file is in, for the mode line.
    pub(crate) fn language(&self) -> &'static str {
        self.syntax.as_ref().map_or("Fundamental", |s| s.name)
    }

    /// Whether it has a syntax tree to colour its text with.
    pub(crate) fn highlighted(&self) -> bool {
        self.syntax.is_some()
    }

    /// Highlights its text in the grammar of `path`'s language, if aiditor has it.
    pub(crate) fn set_grammar(&mut self, path: &Path) {
        self.syntax = Syntax::for_file(path, &self.text);
        self.like = Some(path.to_path_buf());
    }

    pub(crate) fn syntax_snapshot(&mut self) -> Option<Syntax> {
        self.reparse();
        self.syntax.as_ref().map(Syntax::snapshot)
    }

    /// The syntax faces `palette` gives the chars of sorted, disjoint `ranges`, as sorted,
    /// disjoint char ranges.
    pub(crate) fn highlights(
        &self,
        ranges: &[Range<usize>],
        palette: &BTreeMap<String, Face>,
    ) -> Vec<(Range<usize>, Face)> {
        (self.syntax.as_ref()).map_or(Vec::new(), |s| s.highlights(self.text(), ranges, palette))
    }

    pub(crate) fn remove_marker(&mut self, id: MarkerId) {
        self.markers.remove(&id);
    }

    pub fn len_chars(&self) -> usize {
        self.text().len_chars()
    }

    pub fn len_lines(&self) -> usize {
        self.text().len_lines()
    }

    /// Zero-based (line, column), the column in chars from the line's start.
    pub(crate) fn line_col(&self, char_idx: usize) -> Result<(usize, usize), Error> {
        let rope = self.text();
        let line = rope.try_char_to_line(char_idx)?;
        Ok((line, char_idx - rope.line_to_char(line)))
    }

    /// The offset of `line`, `col`; a column past the line's end clamps to it, before its LF.
    pub(crate) fn char_idx(&self, line: usize, col: usize) -> Result<usize, Error> {
        let rope = self.text();
        if line >= rope.len_lines() {
            return Err(Error::OutOfRange);
        }
        let start = rope.line_to_char(line);
        let slice = rope.line(line);
        let len = slice.len_chars();
        let len = len - usize::from(len > 0 && slice.char(len - 1) == '\n');
        Ok(start + col.min(len))
    }

    pub fn modified(&self) -> bool {
        self.modified
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub(crate) fn set_saved(&mut self) {
        self.modified = false;
    }

    /// Replaces the whole text and its properties with `lines`, each piece carrying its property.
    pub(crate) fn set_lines(&mut self, lines: Vec<Vec<(String, Option<Prop>)>>) {
        let text: Vec<String> = (lines.iter())
            .map(|line| line.iter().map(|(text, _)| text.as_str()).collect())
            .collect();
        self.remove_properties(0..self.len_chars());
        self.set_text(&text.join("\n"));
        let mut at = 0;
        for line in lines {
            for (text, prop) in line {
                let end = at + text.chars().count();
                if let Some(prop) = prop.filter(|_| end > at) {
                    (self.add_property(at..end, prop)).expect("in the text");
                }
                at = end;
            }
            at += 1;
        }
    }

    /// Replaces the whole text with `text`, past read-only and without undo, as `append` writes.
    pub(crate) fn set_text(&mut self, text: &str) {
        let (read_only, modified) = (std::mem::take(&mut self.read_only), self.modified);
        self.raw_delete(0..self.len_chars())
            .expect("the whole text is in range");
        self.raw_insert(0, text).expect("the start is in range");
        (self.read_only, self.modified) = (read_only, modified);
    }

    /// Applies `edits` as `diff` makes them, past read-only. A marker at an edit's end keeps
    /// the text after it, so one at a line's start stays on that line when lines go in above.
    pub fn replace(&mut self, edits: &[(Range<usize>, String)]) -> Result<(), Error> {
        let read_only = std::mem::take(&mut self.read_only);
        let mut result = Ok(());
        // Back to front, so each range is still where `diff` found it.
        for (range, text) in edits.iter().rev() {
            let after: Vec<MarkerId> = (self.markers.iter())
                .filter(|(_, (pos, _))| *pos == range.end)
                .map(|(&id, _)| id)
                .collect();
            result = self
                .delete(range.clone())
                .and_then(|()| self.insert(range.start, text));
            if result.is_err() {
                break;
            }
            let end = range.start + text.chars().count();
            for id in after {
                self.markers.get_mut(&id).expect("live").0 = end;
            }
        }
        self.read_only = read_only;
        result
    }
}

/// What turns a buffer's text into its file's: the edits, and the file's line ending, BOM and hash.
#[derive(Clone, Debug, PartialEq)]
pub struct Revert {
    pub edits: Vec<(Range<usize>, String)>,
    pub crlf: bool,
    pub bom: bool,
    pub hash: u64,
}

/// What turns `old` into the file at `path`, given its read: its bytes and hash, `None` when
/// there is no file, or why it couldn't be read. Diffing is slow, so services call this.
pub fn revert(
    path: &Path,
    old: &Rope,
    file: Result<Option<(Vec<u8>, u64)>, String>,
) -> Result<Revert, String> {
    let (new, crlf, bom, hash) = disk_text(path, file)?;
    let edits = diff(&old.to_string(), &new);
    Ok(Revert {
        edits,
        crlf,
        bom,
        hash,
    })
}

/// The file at `path` decoded from its read, with its line ending, BOM and hash, or why not.
fn disk_text(
    path: &Path,
    file: Result<Option<(Vec<u8>, u64)>, String>,
) -> Result<(String, bool, bool, u64), String> {
    let (bytes, hash) = file?.ok_or_else(|| format!("File {} no longer exists", path.display()))?;
    let (text, crlf, bom) =
        decode(&bytes).map_err(|reason| format!("{}: {reason}", path.display()))?;
    Ok((text, crlf, bom, hash))
}

/// A unified diff from the file at `path`, given its read as for `revert`, to `text`, the text
/// of the buffer `name`; empty when they don't differ. Diffing is slow, so services call this.
pub fn unified_diff(
    path: &Path,
    name: &str,
    text: &Rope,
    file: Result<Option<(Vec<u8>, u64)>, String>,
) -> Result<String, String> {
    let (disk, ..) = disk_text(path, file)?;
    let text = text.to_string();
    let diff = similar::TextDiff::from_lines(&disk, &text);
    // `similar` writes the header only before a hunk, so no differences give "".
    Ok((diff.unified_diff())
        .header(&path.display().to_string(), name)
        .to_string())
}

/// A patch turning `base`, the text of `file` (relative to its repository), into `edited`, for
/// `git apply`.
// shortcut: built from decoded LF text, so a CRLF or BOM file's patch doesn't apply; encode it
// as the index holds it when that grates.
// shortcut: the header isn't quoted, so a path with `"`, `\` or a control char fails to apply;
// quote it as git does if one turns up.
pub fn patch(file: &Path, base: &str, edited: &str) -> String {
    let file = file.display();
    let diff = similar::TextDiff::from_lines(base, edited);
    let hunks = diff.unified_diff().to_string();
    format!("diff --git a/{file} b/{file}\n--- a/{file}\n+++ b/{file}\n{hunks}")
}

/// The changed lines between `old` and `new`, in order: each old char range with its new text.
// shortcut: a marker inside a changed line goes to the hunk's start; diff hunks by chars if that grates.
pub fn diff(old: &str, new: &str) -> Vec<(Range<usize>, String)> {
    let diff = similar::TextDiff::from_lines(old, new);
    let mut at = 0;
    let mut edits = Vec::new();
    for op in diff.ops() {
        let (tag, old_lines, new_lines) = op.as_tag_tuple();
        let len: usize = (old_lines.filter_map(|i| diff.old_slice(i)))
            .map(|s| s.chars().count())
            .sum();
        if tag != similar::DiffTag::Equal {
            edits.push((
                at..at + len,
                new_lines.filter_map(|i| diff.new_slice(i)).collect(),
            ));
        }
        at += len;
    }
    edits
}

/// The runs of lines that differ between `old` and `new`, in order. Diffing is slow, so services
/// call this.
pub fn hunks(old: &str, new: &str) -> Vec<crate::Hunk> {
    let diff = similar::TextDiff::from_lines(old, new);
    let mut hunks: Vec<crate::Hunk> = Vec::new();
    for op in diff
        .ops()
        .iter()
        .filter(|op| op.tag() != similar::DiffTag::Equal)
    {
        let (old, new) = (op.old_range(), op.new_range());
        match hunks.last_mut() {
            Some(last) if last.old.end == old.start && last.new.end == new.start => {
                last.old.end = old.end;
                last.new.end = new.end;
            }
            _ => hunks.push(crate::Hunk { old, new }),
        }
    }
    hunks
}

/// The text as the file's bytes: its BOM and line ending, as loaded.
pub fn encode(text: &Rope, crlf: bool, bom: bool) -> Vec<u8> {
    let mut out = String::with_capacity(text.len_bytes() + 3);
    if bom {
        out.push('\u{feff}');
    }
    for chunk in text.chunks() {
        match crlf {
            true => out.push_str(&chunk.replace('\n', "\r\n")),
            false => out.push_str(chunk),
        }
    }
    out.into_bytes()
}

/// The hash a buffer keeps of its file's bytes, to notice changes on disk. FNV-1a 64, fixed
/// because recovery files store it.
pub fn hash(bytes: &[u8]) -> u64 {
    (bytes.iter()).fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Validates and prepares a preview on the file service worker, without hashing its bytes.
pub fn prepare_preview(bytes: &[u8]) -> Result<Rope, &'static str> {
    decode(bytes).map(|(text, ..)| Rope::from_str(&text))
}

/// A file's bytes as buffer text, and whether it used CRLF and a BOM; or why it is refused.
pub fn decode(bytes: &[u8]) -> Result<(String, bool, bool), &'static str> {
    let bom = bytes.starts_with(b"\xEF\xBB\xBF");
    if bytes[..bytes.len().min(8192)].contains(&0) {
        return Err("binary file");
    }
    let text =
        std::str::from_utf8(&bytes[if bom { 3 } else { 0 }..]).map_err(|_| "not valid UTF-8")?;
    let crlf = text.contains('\n')
        && text
            .match_indices('\n')
            .all(|(i, _)| text[..i].ends_with('\r'));
    let text = match crlf {
        true => text.replace("\r\n", "\n"),
        false => text.to_string(),
    };
    Ok((text, crlf, bom))
}

/// The property at `slot` of the start order: `by_start`'s, or while in order, `slot` itself.
fn at_slot(by_start: &[u32], in_order: bool, slot: usize) -> u32 {
    if in_order {
        slot as u32
    } else {
        by_start[slot]
    }
}

/// The first of `0..n` that `pred` rejects, where it accepts a prefix.
fn partition(n: usize, pred: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, n);
    while low < high {
        let mid = low + (high - low) / 2;
        match pred(mid) {
            true => low = mid + 1,
            false => high = mid,
        }
    }
    low
}

/// Where property `i` of `props` starts and ends.
fn prop_ends<'a>(
    props: &'a [(MarkerId, MarkerId, Prop)],
    markers: &'a BTreeMap<MarkerId, (usize, InsertionType)>,
) -> (impl Fn(u32) -> usize + 'a, impl Fn(u32) -> usize + 'a) {
    let at = |id| markers[&id].0;
    (
        move |i: u32| at(props[i as usize].0),
        move |i: u32| at(props[i as usize].1),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_text(text: &str) -> (Buffers, BufferId) {
        let mut buffers = Buffers::default();
        let id = buffers.create_for_file(Path::new("/t/a.txt"), text);
        (buffers, id)
    }

    #[test]
    fn prose_and_sessions_wrap_at_words_and_the_rest_at_the_edge() {
        let mut buffers = Buffers::default();
        let mut wrap = |path: Option<&str>, mode| {
            let id = buffers.create("b");
            let b = buffers.get_mut(id).unwrap();
            b.file = path.map(|path| FileState {
                path: path.into(),
                ..FileState::default()
            });
            b.major_mode = mode;
            b.wrap(5)
        };
        for path in ["/t/a.md", "/t/a.markdown", "/t/a.txt"] {
            assert_eq!(
                wrap(Some(path), "fundamental-mode"),
                Some((4, true)),
                "{path}"
            );
        }
        assert_eq!(
            wrap(None, crate::agents::MODE),
            Some((4, true)),
            "a session"
        );
        assert_eq!(wrap(Some("/t/a.rs"), "fundamental-mode"), Some((4, false)));
        assert_eq!(wrap(None, "fundamental-mode"), Some((4, false)), "no file");
        let (mut buffers, id) = with_text("");
        let b = buffers.get_mut(id).unwrap();
        assert_eq!(b.wrap(1), None, "too narrow");
        b.truncate_lines = true;
        assert_eq!(b.wrap(5), None, "truncating");
        (b.truncate_lines, b.major_mode) = (false, "minibuffer-mode");
        assert_eq!(b.wrap(5), None, "the minibuffer");
    }

    #[test]
    fn names_are_unique_and_order_is_most_recent_first() {
        let mut buffers = Buffers::default();
        let a = buffers.create("x");
        let b = buffers.create_for_file(Path::new("/d/x"), "");
        let c = buffers.create("x");
        let names = |bs: &Buffers| bs.recent().map(|(_, b)| b.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&buffers), ["x", "x<2>", "x<3>"]);
        assert_eq!(buffers.find("x<2>"), Some(b));
        buffers.raise(c);
        buffers.kill(a).unwrap();
        assert_eq!(names(&buffers), ["x<3>", "x<2>"]);
        assert_eq!(buffers.create("x<2>").0, 3);
        assert_eq!(buffers.get(BufferId(3)).unwrap().name, "x<2><2>");
    }

    #[test]
    fn create_and_look_up() {
        let mut buffers = Buffers::default();
        let id = buffers.create("notes");
        let b = buffers.get(id).unwrap();
        assert_eq!(b.name, "notes");
        assert_eq!(b.text().len_chars(), 0);
        assert_eq!(b.path(), None);
    }

    #[test]
    fn ids_are_not_reused_and_killed_buffers_are_gone() {
        let mut buffers = Buffers::default();
        let a = buffers.create("a");
        buffers.kill(a).unwrap();
        assert!(buffers.get(a).is_none());
        assert_eq!(buffers.kill(a).err(), Some(Error::NoSuchBuffer(a)));
        assert_ne!(buffers.create("b"), a);
    }

    #[test]
    fn buffer_for_a_file() {
        let mut buffers = Buffers::default();
        let path = Path::new("/tmp/proj/src/main.rs");
        let id = buffers.create_for_file(path, "fn main() {}");
        let b = buffers.get(id).unwrap();
        assert_eq!(b.path(), Some(path));
        assert_eq!(b.name, "main.rs");
        assert_eq!(b.text(), "fn main() {}");
        assert!(!b.modified());
    }

    #[test]
    fn edits_by_char_offset() {
        let (mut buffers, id) = with_text("wrld");
        let b = buffers.get_mut(id).unwrap();
        b.insert(2, "ö").unwrap();
        assert_eq!(b.text(), "wröld");

        let (mut buffers, id) = with_text("héllo");
        let b = buffers.get_mut(id).unwrap();
        b.delete(1..3).unwrap();
        assert_eq!(b.text(), "hlo");
    }

    #[test]
    fn invalid_edits_change_nothing() {
        let (mut buffers, id) = with_text("hello");
        let b = buffers.get_mut(id).unwrap();
        assert_eq!(b.insert(6, "x"), Err(Error::OutOfRange));
        assert_eq!(b.delete(3..9), Err(Error::OutOfRange));
        #[allow(clippy::reversed_empty_ranges)]
        let reversed = 3..1;
        assert_eq!(b.delete(reversed), Err(Error::OutOfRange));
        assert_eq!(b.text(), "hello");
        assert!(!b.modified());
    }

    #[test]
    fn hash_is_fnv1a() {
        assert_eq!(hash(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(hash(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn decodes_and_encodes_bom_and_line_endings() {
        assert_eq!(decode(b"a\nb\r\n"), Ok(("a\nb\r\n".into(), false, false)));
        assert_eq!(decode(b"a\r\nb\r\n"), Ok(("a\nb\n".into(), true, false)));
        assert_eq!(decode(b"\xEF\xBB\xBFhi"), Ok(("hi".into(), false, true)));
        assert_eq!(decode(b""), Ok((String::new(), false, false)));
        assert_eq!(decode(b"a\0b"), Err("binary file"));
        assert_eq!(decode(b"caf\xE9"), Err("not valid UTF-8"));
        for (bytes, expected, crlf) in [
            (&b"a\r\nb\n"[..], "a\r\nb\n", false),
            (&b"a\r\nb"[..], "a\nb", true),
        ] {
            assert_eq!(decode(bytes), Ok((expected.into(), crlf, false)));
            assert_eq!(encode(&Rope::from_str(expected), crlf, false), bytes);
        }
        // A NUL past the first 8 KB is valid UTF-8 text.
        let late = [vec![b'a'; 8192], vec![0]].concat();
        assert!(decode(&late).is_ok());

        let (mut buffers, id) = with_text("a\nb\n");
        let b = buffers.get_mut(id).unwrap();
        (b.file.as_mut().unwrap().crlf, b.file.as_mut().unwrap().bom) = (true, true);
        assert_eq!(encode(b.text(), true, true), b"\xEF\xBB\xBFa\r\nb\r\n");
    }

    #[test]
    fn read_only_buffers_refuse_edits() {
        let (mut buffers, id) = with_text("x");
        let b = buffers.get_mut(id).unwrap();
        b.read_only = true;
        assert_eq!(b.insert(0, "y"), Err(Error::ReadOnly));
        assert_eq!(b.delete(0..1), Err(Error::ReadOnly));
        assert_eq!(b.text(), "x");
    }

    #[test]
    fn text_before_the_prompt_is_read_only_and_output_keeps_undo() {
        let (mut buffers, id) = with_text("> ");
        let b = buffers.get_mut(id).unwrap();
        let prompt = b.add_marker(2, InsertionType::Stay).unwrap();
        b.kind = Kind::Session {
            agent: crate::AgentId(0),
            prompt,
        };
        assert_eq!(b.insert(1, "x"), Err(Error::TextReadOnly));
        assert_eq!(b.delete(1..3), Err(Error::TextReadOnly));
        b.insert(2, "ab").unwrap();
        assert_eq!(b.prompt_start(), 2);
        b.undo_boundary(4);
        b.delete(3..4).unwrap();
        b.insert_output(0, "hi\n\n");
        assert_eq!(
            (b.text().to_string(), b.prompt_start()),
            ("hi\n\n> a".into(), 6)
        );
        assert_eq!(b.undo(), Some(8));
        assert_eq!(b.text(), "hi\n\n> ab");
        assert_eq!(b.redo(), Some(7));
        assert_eq!(b.text(), "hi\n\n> a");
        // Replacing output with longer text moves the history with the prompt area.
        b.replace_output(0..2, "hello");
        assert_eq!(b.undo(), Some(11));
        assert_eq!(b.text(), "hello\n\n> ab");
    }

    #[test]
    fn append_passes_read_only_without_undo() {
        let (mut buffers, id) = with_text("x");
        let b = buffers.get_mut(id).unwrap();
        b.read_only = true;
        b.append("y\n");
        assert_eq!(b.text(), "xy\n");
        assert!(b.read_only);
        assert_eq!(b.undo(), None);
    }

    #[test]
    fn modified_flag() {
        let (mut buffers, id) = with_text("");
        let b = buffers.get_mut(id).unwrap();
        b.insert(0, "").unwrap();
        b.delete(0..0).unwrap();
        assert!(!b.modified());
        b.insert(0, "x").unwrap();
        assert!(b.modified());
        b.set_saved();
        assert!(!b.modified());
        assert_eq!(b.text(), "x");
    }

    #[test]
    fn markers_are_added_moved_and_removed() {
        let (mut buffers, id) = with_text("hello");
        let b = buffers.get_mut(id).unwrap();
        let m = b.add_marker(2, InsertionType::Stay).unwrap();
        assert_eq!(b.marker(m), Some(2));
        assert_eq!(b.add_marker(6, InsertionType::Stay), Err(Error::OutOfRange));
        assert_eq!(b.set_marker(m, 6), Err(Error::OutOfRange));
        b.set_marker(m, 5).unwrap();
        assert_eq!(b.marker(m), Some(5));
        b.remove_marker(m);
        assert_eq!(b.marker(m), None);
        b.set_marker(m, 1).unwrap();
        assert_eq!(b.marker(m), None);
    }

    /// Markers at each of `at`, of both insertion types, after `edit`: (stay, advance) per marker.
    fn markers_after(
        text: &str,
        at: &[usize],
        edit: impl FnOnce(&mut Buffer),
    ) -> Vec<(usize, usize)> {
        let (mut buffers, id) = with_text(text);
        let b = buffers.get_mut(id).unwrap();
        let ms: Vec<_> = at
            .iter()
            .map(|&p| {
                let stay = b.add_marker(p, InsertionType::Stay).unwrap();
                (stay, b.add_marker(p, InsertionType::Advance).unwrap())
            })
            .collect();
        edit(b);
        ms.iter()
            .map(|&(s, a)| (b.marker(s).unwrap(), b.marker(a).unwrap()))
            .collect()
    }

    #[test]
    fn inserts_move_markers_by_insertion_type() {
        let moved = markers_after("abcd", &[1, 2, 3], |b| b.insert(2, "XY").unwrap());
        assert_eq!(moved, [(1, 1), (2, 4), (5, 5)]);
        let moved = markers_after("añb", &[1, 2], |b| b.insert(1, "🙂").unwrap());
        assert_eq!(moved, [(1, 2), (3, 3)]);
    }

    #[test]
    fn deletes_move_markers_to_the_range_start() {
        let moved = markers_after("abcde", &[0, 1, 2, 3, 4], |b| b.delete(1..3).unwrap());
        assert_eq!(moved, [(0, 0), (1, 1), (1, 1), (1, 1), (2, 2)]);
        let moved = markers_after("abcdefgh", &[3], |b| b.delete(1..7).unwrap());
        assert_eq!(
            moved,
            [(1, 1)],
            "a marker inside a range longer than its offset"
        );
    }

    #[test]
    fn refused_edits_leave_markers() {
        let moved = markers_after("hello", &[3], |b| {
            b.insert(6, "x").unwrap_err();
            b.delete(2..9).unwrap_err();
        });
        assert_eq!(moved, [(3, 3)]);
    }

    proptest::proptest! {
        /// Between `<` and `>`, whatever is inserted there, a stay marker keeps right after `<`
        /// and an advance marker right before `>`.
        #[test]
        fn markers_follow_edits_elsewhere(
            edits in proptest::collection::vec((proptest::bool::ANY, 0..20usize, 0..4usize, "[a-zé]{0,3}"), 0..30),
        ) {
            let (mut buffers, id) = with_text("ab<>cd");
            let b = buffers.get_mut(id).unwrap();
            let stay = b.add_marker(3, InsertionType::Stay).unwrap();
            let advance = b.add_marker(3, InsertionType::Advance).unwrap();
            let find = |b: &Buffer, s| b.text().chars().position(|c| c == s).unwrap();
            for (insert, at, len, text) in edits {
                let at = at % (b.len_chars() + 1);
                if insert {
                    b.insert(at, &text).unwrap();
                } else {
                    let end = (at + len).min(b.len_chars());
                    // The sentinels stay so there is something to check against.
                    if !b.text().slice(at..end).chars().any(|c| c == '<' || c == '>') {
                        b.delete(at..end).unwrap();
                    }
                }
                proptest::prop_assert_eq!(b.marker(stay), Some(find(b, '<') + 1));
                proptest::prop_assert_eq!(b.marker(advance), Some(find(b, '>')));
            }
        }

        /// Whatever order nested and overlapping properties are added, edited and removed in,
        /// `properties_near` finds what a scan of every property would, in stored order.
        #[test]
        fn properties_near_matches_a_scan(
            ops in proptest::collection::vec((0..5u8, 0..40usize, 0..12usize, "[a-zé]{0,3}"), 0..40),
            queries in proptest::collection::vec((0..45usize, 0..6usize), 1..8),
        ) {
            let (mut buffers, id) = with_text(&"x".repeat(30));
            let b = buffers.get_mut(id).unwrap();
            for (n, (kind, at, len, text)) in ops.into_iter().enumerate() {
                let at = at % (b.len_chars() + 1);
                let end = (at + len).min(b.len_chars());
                match kind {
                    0 | 1 => {
                        let face = Face { fg: Some(n as u32), ..Face::default() };
                        b.add_property(at..end, Prop::Face(face)).unwrap();
                    }
                    2 => b.insert(at, &text).unwrap(),
                    3 => b.delete(at..end).unwrap(),
                    _ => b.remove_properties(at..end),
                }
                for &(start, len) in &queries {
                    let q = start..start + len;
                    let scan: Vec<_> = (b.properties())
                        .filter(|(r, _)| r.end >= q.start && r.start <= q.end)
                        .collect();
                    proptest::prop_assert_eq!(b.properties_near(q), scan);
                }
            }
        }

        /// Undo all restores the original text, redo all the final one, and markers never leave the text.
        #[test]
        fn undo_redo_round_trip_random_edits(
            start in "[a-zé🙂\n]{0,8}",
            markers in proptest::collection::vec((0..20usize, proptest::bool::ANY), 0..4),
            ops in proptest::collection::vec((0..3u8, 0..20usize, 0..4usize, "[a-zé🙂\n]{0,3}"), 0..30),
        ) {
            let (mut buffers, id) = with_text(&start);
            let b = buffers.get_mut(id).unwrap();
            let ms: Vec<_> = markers
                .iter()
                .map(|&(at, advance)| {
                    let kind = if advance { InsertionType::Advance } else { InsertionType::Stay };
                    b.add_marker(at % (b.len_chars() + 1), kind).unwrap()
                })
                .collect();
            let in_bounds = |b: &Buffer| ms.iter().all(|&m| b.marker(m).unwrap() <= b.len_chars());
            for (op, at, len, text) in ops {
                let at = at % (b.len_chars() + 1);
                match op {
                    0 => b.insert(at, &text).unwrap(),
                    1 => b.delete(at..(at + len).min(b.len_chars())).unwrap(),
                    _ => b.undo_boundary(at),
                }
                proptest::prop_assert!(in_bounds(b));
            }
            let end = b.text().to_string();
            while b.undo().is_some() {
                proptest::prop_assert!(in_bounds(b));
            }
            proptest::prop_assert_eq!(b.text().to_string(), start);
            while b.redo().is_some() {
                proptest::prop_assert!(in_bounds(b));
            }
            proptest::prop_assert_eq!(b.text().to_string(), end);
        }
    }

    #[test]
    fn char_idx_clamps_before_the_newline() {
        let (buffers, id) = with_text("ab\ncd");
        let b = buffers.get(id).unwrap();
        assert_eq!(b.char_idx(0, 9), Ok(2), "a line with LF");
        assert_eq!(b.char_idx(1, 9), Ok(5), "a last line without");
        let (buffers, id) = with_text("ab\n");
        assert_eq!(
            buffers.get(id).unwrap().char_idx(1, 9),
            Ok(3),
            "an empty last line"
        );
    }

    #[test]
    fn properties_near_a_range() {
        let (mut buffers, id) = with_text(&"x".repeat(100));
        let b = buffers.get_mut(id).unwrap();
        let face = |n| {
            Prop::Face(Face {
                fg: Some(n),
                ..Face::default()
            })
        };
        for start in (0..100).step_by(10) {
            b.add_property(start..start + 5, face(start as u32))
                .unwrap();
        }
        let near = |b: &Buffer, r| -> Vec<_> {
            b.properties_near(r).into_iter().map(|(r, _)| r).collect()
        };
        assert_eq!(near(b, 23..41), [20..25, 30..35, 40..45]);
        assert_eq!(near(b, 25..29), [20..25], "touching its end");
        b.insert(0, "yy").unwrap();
        b.delete(50..60).unwrap();
        assert_eq!(
            near(b, 40..52),
            [42..47, 52..57],
            "after edits, the emptied one gone"
        );
        // Removing keeps the rest in order.
        b.remove_properties(40..48);
        assert_eq!(near(b, 40..52), [52..57]);
        // A long one added last, over the others, is found from anywhere inside it.
        b.add_property(0..90, face(1)).unwrap();
        assert_eq!(near(b, 68..70), [0..90]);
    }

    #[test]
    fn has_folds_counts_the_folds_a_scan_would() {
        let (mut buffers, id) = with_text("abcdefghij");
        let b = buffers.get_mut(id).unwrap();
        let scan = |b: &Buffer| b.props.iter().any(|(.., p)| p.folds());
        let check = |b: &Buffer| assert_eq!(b.has_folds(), scan(b));
        b.add_property(0..2, Prop::Face(Face::default())).unwrap();
        check(b);
        b.add_property(2..4, Prop::Invisible(String::new()))
            .unwrap();
        b.add_property(5..7, Prop::Display(Vec::new())).unwrap();
        check(b);
        assert!(b.has_folds());
        b.remove_properties(1..4);
        check(b);
        // Deleted to an empty range, it still counts, as the scan counted it.
        b.delete(4..8).unwrap();
        check(b);
        assert!(b.has_folds());
        b.remove_properties(0..10);
        check(b);
        assert!(!b.has_folds());
    }

    #[test]
    fn unfolded_line_skips_the_prompt_continuation_past_the_end() {
        let (mut buffers, id) = with_text("hi\n> a\nb");
        let b = buffers.get_mut(id).unwrap();
        let prompt = b.add_marker(5, InsertionType::Stay).unwrap();
        b.kind = Kind::Session {
            agent: crate::AgentId(0),
            prompt,
        };
        b.add_property(0..1, Prop::Invisible(String::new()))
            .unwrap();
        assert_eq!(b.unfolded_line(2, true), 2);
    }

    #[test]
    fn nested_properties_with_ascending_ends_bisect() {
        let (mut buffers, id) = with_text("abcdefghij");
        let b = buffers.get_mut(id).unwrap();
        let face = Prop::Face(Face::default());
        for r in [1..3, 1..6, 4..6, 5..9] {
            b.add_property(r, face.clone()).unwrap();
        }
        let near = |b: &Buffer, r| -> Vec<_> {
            b.properties_near(r).into_iter().map(|(r, _)| r).collect()
        };
        assert_eq!(near(b, 4..4), [1..6, 4..6]);
        // One added in the middle goes to its sorted place.
        b.add_property(3..6, face.clone()).unwrap();
        assert_eq!(near(b, 3..3), [1..3, 1..6, 3..6]);
        b.remove_properties(3..6);
        b.remove_properties(0..6);
        assert_eq!(
            near(b, 0..10),
            [5..9],
            "only the one past the range is left"
        );
    }

    #[test]
    fn properties_follow_edits() {
        let (mut buffers, id) = with_text("abcdef");
        let b = buffers.get_mut(id).unwrap();
        let face = Prop::Face(Face::default());
        b.add_property(2..4, face.clone()).unwrap();
        for at in [3, 2, 6] {
            b.insert(at, "X").unwrap();
        }
        assert_eq!(b.properties().collect::<Vec<_>>(), [(3..6, &face)]);
        b.delete(1..7).unwrap();
        assert_eq!(b.properties().count(), 0, "deleted whole");
        assert_eq!(b.add_property(1..9, face), Err(Error::OutOfRange));
    }

    #[test]
    fn undo_and_redo_groups() {
        let (mut buffers, id) = with_text("");
        let b = buffers.get_mut(id).unwrap();
        assert_eq!(b.undo(), None);
        b.undo_boundary(0);
        b.insert(0, "ab").unwrap();
        b.insert(2, "c").unwrap();
        b.undo_boundary(3);
        b.insert(9, "x").unwrap_err();
        b.insert(3, "").unwrap();
        b.delete(1..1).unwrap();
        b.undo_boundary(3);
        b.delete(0..1).unwrap();
        b.undo_boundary(0);
        assert_eq!(b.text(), "bc");
        assert_eq!(b.undo(), Some(3), "point before the delete");
        assert_eq!(b.text(), "abc");
        assert_eq!(b.undo(), Some(0), "refused and empty edits made no group");
        assert_eq!(b.text(), "");
        assert_eq!(b.undo(), None);
        assert_eq!(b.redo(), Some(3));
        assert_eq!(b.redo(), Some(0));
        assert_eq!(b.text(), "bc");
        assert_eq!(b.redo(), None);
        b.undo();
        b.insert(0, "z").unwrap();
        assert_eq!(b.redo(), None, "a new edit clears redo");
        assert_eq!(b.text(), "zabc");
    }

    #[test]
    fn undo_without_boundaries_uses_the_edit_position() {
        let (mut buffers, id) = with_text("héllo");
        let b = buffers.get_mut(id).unwrap();
        b.delete(1..3).unwrap();
        assert_eq!(b.undo(), Some(1));
        assert_eq!(b.text(), "héllo");
        assert_eq!(b.redo(), Some(1));
        assert_eq!(b.text(), "hlo");
    }

    #[test]
    fn line_col_round_trips_in_non_ascii_text() {
        let (buffers, id) = with_text("añb\nçd🙂e");
        let b = buffers.get(id).unwrap();
        assert_eq!(b.line_col(8), Ok((1, 4)));
        assert_eq!(b.line_col(9), Err(Error::OutOfRange));
        assert_eq!(b.char_idx(1, 2), Ok(6));
        for idx in 0..=b.len_chars() {
            let (line, col) = b.line_col(idx).unwrap();
            assert_eq!(b.char_idx(line, col), Ok(idx));
        }
    }

    #[test]
    fn column_clamps_and_lines_past_the_end_fail() {
        let (buffers, id) = with_text("ab\ncd");
        let b = buffers.get(id).unwrap();
        assert_eq!(b.char_idx(0, 99), Ok(2));
        assert_eq!(b.char_idx(1, 99), Ok(5));
        assert_eq!(b.char_idx(5, 0), Err(Error::OutOfRange));
        assert_eq!(b.char_idx(2, 0), Err(Error::OutOfRange));
    }

    #[test]
    fn only_lf_breaks_lines() {
        let (buffers, id) = with_text("a\rb\u{2028}c\r\nd");
        let b = buffers.get(id).unwrap();
        assert_eq!(b.len_lines(), 2);
        assert_eq!(b.line_col(7), Ok((1, 0)));
    }

    /// `old` with `diff`'s edits to `new` applied, and where a marker at `at` ends up.
    fn replaced(old: &str, new: &str, at: usize) -> (String, usize) {
        let (mut buffers, id) = with_text(old);
        let b = buffers.get_mut(id).unwrap();
        let m = b.add_marker(at, InsertionType::Stay).unwrap();
        b.replace(&diff(old, new)).unwrap();
        (b.text().to_string(), b.marker(m).unwrap())
    }

    proptest::proptest! {
        #[test]
        fn a_diff_turns_the_old_text_into_the_new(
            old in "[ab\\n\\ré]{0,12}",
            new in "[ab\\n\\ré]{0,12}",
        ) {
            proptest::prop_assert_eq!(replaced(&old, &new, 0).0, new);
        }
    }

    #[test]
    fn markers_on_unchanged_lines_keep_their_line_and_column() {
        let old = "a\nb\nc\nd\n";
        // Lines inserted right above "c", and "a" replaced: "c" at column 0 stays on "c".
        assert_eq!(
            replaced(old, "A\nb\nx\ny\nc\nd\n", 4),
            ("A\nb\nx\ny\nc\nd\n".into(), 8)
        );
        // A marker inside a changed line goes to the start of its replacement.
        assert_eq!(replaced(old, "a\nB\nc\nd\n", 3).1, 2);
        // The end of the text stays the end.
        assert_eq!(replaced("a\nb", "a\nbc", 3).1, 4);
    }

    #[test]
    fn replace_is_one_undoable_edit_past_read_only() {
        let (mut buffers, id) = with_text("a\nb\n");
        let b = buffers.get_mut(id).unwrap();
        b.read_only = true;
        b.undo_boundary(0);
        b.replace(&diff("a\nb\n", "x\nb\ny\n")).unwrap();
        assert!(b.read_only);
        b.undo_boundary(0);
        b.read_only = false;
        b.undo();
        assert_eq!(b.text().to_string(), "a\nb\n");
    }

    #[test]
    fn unified_diff_runs_from_the_file_to_the_buffer() {
        let path = Path::new("/t/a.txt");
        let file = |text: &str| Ok(Some((text.as_bytes().to_vec(), 0)));
        let text = Rope::from_str("a\nb\nc");
        assert_eq!(
            unified_diff(path, "a.txt", &text, file("a\r\nB\r\nc\r\n")).unwrap(),
            "--- /t/a.txt\n+++ a.txt\n@@ -1,3 +1,3 @@\n a\n-B\n-c\n+b\n+c\n\\ No newline at end of file\n"
        );
        assert_eq!(
            unified_diff(path, "a.txt", &text, file("a\nb\nc")),
            Ok("".into())
        );
        let gone = unified_diff(path, "a.txt", &text, Ok(None));
        assert_eq!(gone.unwrap_err(), "File /t/a.txt no longer exists");
    }

    #[test]
    fn set_text_replaces_everything_past_read_only_without_undo() {
        let (mut buffers, id) = with_text("a\nb\n");
        let b = buffers.get_mut(id).unwrap();
        b.read_only = true;
        b.set_text("x");
        assert_eq!(b.text().to_string(), "x");
        assert!(b.read_only && !b.modified());
        assert_eq!(b.undo(), None);
    }

    #[test]
    fn hunks_join_a_change_and_mark_pure_additions_and_removals() {
        let hunk = |old, new| crate::Hunk { old, new };
        let old = "a\nb\nc\nd\n";
        assert_eq!(hunks(old, old), []);
        assert_eq!(hunks(old, "a\nB\nC\nd\n"), [hunk(1..3, 1..3)]);
        assert_eq!(hunks(old, "a\nb\nx\nc\nd\n"), [hunk(2..2, 2..3)]);
        assert_eq!(hunks(old, "b\nc\nd"), [hunk(0..1, 0..0), hunk(3..4, 2..3)]);
        assert_eq!(hunks("", "a\n"), [hunk(0..0, 0..1)]);
    }

    #[test]
    fn revert_decodes_the_file_or_says_why_not() {
        let path = Path::new("/t/a.txt");
        let old = Rope::from_str("a\n");
        let r = revert(
            path,
            &old,
            Ok(Some((b"\xEF\xBB\xBFa\r\nb\r\n".to_vec(), 7))),
        )
        .unwrap();
        assert_eq!(
            (r.edits, r.crlf, r.bom, r.hash),
            (vec![(2..2, "b\n".into())], true, true, 7)
        );
        let err = |file| revert(path, &old, file).unwrap_err();
        assert_eq!(err(Ok(None)), "File /t/a.txt no longer exists");
        assert_eq!(err(Ok(Some((b"a\0".to_vec(), 0)))), "/t/a.txt: binary file");
        assert_eq!(err(Err("/t/a.txt: denied".into())), "/t/a.txt: denied");
    }
}
