//! TOML settings: bundled defaults with the user's file merged over them.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::ops::RangeInclusive;
use toml::Table;

use crate::buffer::{Face, FaceRef};
use crate::syntax::LANGUAGES;

pub const BUNDLED: &str = include_str!("../settings.toml");

const FONT_SIZES: RangeInclusive<f32> = 6.0..=72.0;
const LINE_HEIGHTS: RangeInclusive<f32> = 1.0..=3.0;
pub const MAX_INDENT_WIDTH: usize = 16;

/// Parses `bundled`, merges `user` over it key by key and deserializes the result.
pub fn load<T: DeserializeOwned>(bundled: &str, user: Option<&str>) -> Result<T, String> {
    let mut table: Table = toml::from_str(bundled).map_err(|e| e.to_string())?;
    if let Some(user) = user {
        merge(&mut table, toml::from_str(user).map_err(|e| e.to_string())?);
    }
    table.try_into().map_err(|e: toml::de::Error| e.to_string())
}

/// Tables merge recursively; any other value replaces the default.
fn merge(base: &mut Table, over: Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge(b, o),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// Checks the variables of an `env` table can be set on a process.
pub(crate) fn check_env(env: &BTreeMap<String, String>) -> Result<(), String> {
    for (name, value) in env {
        if name.is_empty() || name.contains(['=', '\0']) {
            return Err(format!("env {name:?}: not a variable name"));
        }
        if value.contains('\0') {
            return Err(format!("env {name}: the value holds a NUL"));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// `None` means the platform's monospace font.
    pub font_family: Option<String>,
    pub font_size: f32,
    /// `font_size` as the settings give it, which the text-scale commands move away from.
    #[serde(skip)]
    pub default_font_size: f32,
    /// A multiple of the font size; `line_height()` gives it in px.
    pub line_height: f32,
    /// The workspace modeline's size before any zoom; `workspace_font_size()` adds it.
    pub workspace_font_size: f32,
    /// Option is Meta on macOS; false leaves it for characters and dead keys. Linux's Alt is always Meta.
    pub option_as_meta: bool,
    /// How files, `*scratch*` and `*Messages*` number their lines, until one toggles it.
    pub line_numbers: LineNumbers,
    /// Whether point's line has the `hl-line` background.
    pub hl_line: bool,
    /// Whether anything posts system notifications.
    pub notifications: bool,
    /// The seconds a terminal command runs before its end notifies; 0 never.
    pub terminal_notify_after: u64,
    pub max_watched_files: usize,
    /// Files project grep searches at once.
    pub grep_workers: NonZeroUsize,
    pub paste_fold_lines: usize,
    /// The widest a session draws a table, in chars; wider ones wrap their cells.
    pub table_width: usize,
    /// Whether session buffers leave agent thoughts out.
    pub hide_thoughts: bool,
    /// Columns per indent level, for languages with no value of their own.
    pub indent_width: NonZeroUsize,
    /// Whether to indent with tabs, for languages with no value of their own.
    pub indent_tabs: bool,
    /// What languages override, by a name of `syntax::LANGUAGES`.
    pub languages: BTreeMap<String, Language>,
    /// The file's `theme`: which of `themes` is drawn.
    #[serde(rename = "theme")]
    pub theme_name: String,
    /// Themes by name, as written; each lists only what it changes from `default`.
    pub themes: BTreeMap<String, Table>,
    /// `themes.default` with the selected theme over it.
    #[serde(skip)]
    pub theme: Theme,
    /// The agents sessions can start, by name.
    pub agents: BTreeMap<String, Agent>,
    /// The agents offered in every project whose file has no list of its own; `None` is all.
    pub enabled_agents: Option<Vec<String>>,
}

/// How a window numbers its lines, as Emacs's `display-line-numbers`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineNumbers {
    Off,
    Absolute,
    /// Each line's distance from point's line, which keeps its own number.
    Relative,
}

/// One language's settings, or one file's from `.editorconfig`; what it leaves unset takes the
/// next layer's value.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Language {
    pub indent_width: Option<NonZeroUsize>,
    pub indent_tabs: Option<bool>,
}

/// How to indent a buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Indent {
    /// Columns per level.
    pub width: NonZeroUsize,
    pub tabs: bool,
}

/// How to start an agent: its ACP adapter's command line and environment.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// Variables set on top of the captured environment, under the project file's.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// The session mode to switch to once the agent advertises its modes.
    pub default_mode: Option<String>,
}

/// The faces the design names, spelled in kebab-case in `settings.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FaceName {
    Default,
    Cursor,
    Echo,
    Separator,
    ModeLine,
    ModeLineInactive,
    ModeLineDim,
    ModeLineBufferId,
    ModeLineElixir,
    ModeLineJavascript,
    ModeLineTypescript,
    ModeLineRust,
    ModeLineYaml,
    ModeLineMarkdown,
    ModeLineToml,
    WorkspaceBar,
    WorkspaceCurrent,
    Divider,
    LineNumber,
    LineNumberCurrent,
    HlLine,
    Region,
    Match,
    MatchCurrent,
    CompletionMatch,
    CompletionSelected,
    Annotation,
    Prompt,
    Directory,
    GrepFile,
    GrepLineNumber,
    VcsBranch,
    StatusModified,
    StatusWaiting,
    StatusRunning,
    StatusFailed,
    StatusInfo,
    SessionUser,
    SessionUserRule,
    SessionThought,
    SessionBlock,
    SessionCode,
    DiffAdded,
    DiffRemoved,
    DiffHunk,
    DiffFileModified,
    DiffFileAdded,
    DiffFileDeleted,
    DiffFileUntracked,
    DiffListGroup,
    KeyHint,
    Permission,
    Link,
    Attachment,
    MessageAtPoint,
    QualityPoor,
    QualityCommon,
    QualityUncommon,
    QualityRare,
    QualityEpic,
    QualityLegendary,
    QualityArtifact,
    SessionListGroup,
    SessionListPinned,
    SessionListCount,
    SessionListToday,
    AgentClaude,
    AgentCodex,
}

/// A resolved theme: `themes.default` with the selected one merged over it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// Terminals' ANSI colours 0 to 15.
    pub ansi: [u32; 16],
    pub faces: BTreeMap<FaceName, Face>,
    /// Code's faces by tree-sitter capture name; `function.method` falls back to `function`.
    pub syntax: BTreeMap<String, Face>,
}

impl Theme {
    /// `name`'s face; the bundled theme defines all of them.
    pub fn face(&self, name: FaceName) -> Face {
        self.faces.get(&name).copied().unwrap_or_default()
    }

    /// `refs` over each other, later ones on top.
    pub(crate) fn resolve(&self, refs: &[FaceRef]) -> Face {
        (refs.iter()).fold(Face::default(), |under, r| {
            let face = match *r {
                FaceRef::Face(name) => self.face(name),
                FaceRef::Syntax(name) => {
                    crate::syntax::face(&self.syntax, name).unwrap_or_default()
                }
                FaceRef::Fg(i) => Face {
                    fg: Some(self.ansi[i as usize]),
                    ..Face::default()
                },
                FaceRef::Bg(i) => Face {
                    bg: Some(self.ansi[i as usize]),
                    ..Face::default()
                },
                FaceRef::Bold => Face {
                    bold: true,
                    ..Face::default()
                },
                FaceRef::Italic => Face {
                    italic: true,
                    ..Face::default()
                },
                FaceRef::Underline => Face {
                    underline: true,
                    ..Face::default()
                },
                FaceRef::Strike => Face {
                    strike: true,
                    ..Face::default()
                },
                FaceRef::Is(face) => face,
            };
            face.over(under)
        })
    }

    /// The `default` face's text colour.
    pub fn foreground(&self) -> u32 {
        self.face(FaceName::Default).fg.unwrap_or_default()
    }

    /// The `default` face's background.
    pub fn background(&self) -> u32 {
        self.face(FaceName::Default).bg.unwrap_or_default()
    }

    /// The `cursor` face's background.
    pub fn cursor(&self) -> u32 {
        self.face(FaceName::Cursor).bg.unwrap_or_default()
    }
}

impl Settings {
    /// The bundled defaults with the user's `settings.toml` text, if any, over them.
    pub fn parse(user: Option<&str>) -> Result<Self, String> {
        let mut settings: Settings = load(BUNDLED, user)?;
        if !FONT_SIZES.contains(&settings.font_size) {
            return Err(format!(
                "font_size {} is outside 6 to 72",
                settings.font_size
            ));
        }
        if !LINE_HEIGHTS.contains(&settings.line_height) {
            return Err(format!(
                "line_height {} is outside 1 to 3",
                settings.line_height
            ));
        }
        if !FONT_SIZES.contains(&settings.workspace_font_size) {
            return Err(format!(
                "workspace_font_size {} is outside 6 to 72",
                settings.workspace_font_size
            ));
        }
        settings.default_font_size = settings.font_size;
        for (name, agent) in &settings.agents {
            if agent.command.trim().is_empty() {
                return Err(format!("agents.{name}: command is empty"));
            }
            check_env(&agent.env).map_err(|err| format!("agents.{name}: {err}"))?;
        }
        if let Some(name) = (settings.enabled_agents.iter().flatten())
            .find(|name| !settings.agents.contains_key(*name))
        {
            return Err(format!(
                "enabled_agents: {name:?} is not a registered agent"
            ));
        }
        if let Some(name) = (settings.languages.keys()).find(|n| !LANGUAGES.contains(&n.as_str())) {
            let known = LANGUAGES.join(", ");
            return Err(format!(
                "languages.{name}: unknown language, expected one of {known}"
            ));
        }
        let widths = (settings.languages.iter())
            .filter_map(|(name, l)| {
                Some((format!("languages.{name}.indent_width"), l.indent_width?))
            })
            .chain([("indent_width".into(), settings.indent_width)]);
        for (key, width) in widths {
            if width.get() > MAX_INDENT_WIDTH {
                return Err(format!("{key} {width} is outside 1 to {MAX_INDENT_WIDTH}"));
            }
        }
        let default = settings.themes.get("default").cloned().unwrap_or_default();
        for (name, theme) in &settings.themes {
            let mut merged = default.clone();
            merge(&mut merged, theme.clone());
            let merged: Theme =
                (merged.try_into()).map_err(|e: toml::de::Error| format!("themes.{name}: {e}"))?;
            if *name == settings.theme_name {
                settings.theme = merged;
            }
        }
        if !settings.themes.contains_key(&settings.theme_name) {
            let name = &settings.theme_name;
            return Err(format!("theme {name:?}: no [themes.{name}] table"));
        }
        Ok(settings)
    }

    /// Moves the font size by `px`, staying in the range `font_size` allows.
    pub(crate) fn zoom(&mut self, px: f32) {
        self.font_size = (self.font_size + px).clamp(*FONT_SIZES.start(), *FONT_SIZES.end());
    }

    /// The height of one line of text in px.
    pub fn line_height(&self) -> f32 {
        self.font_size * self.line_height
    }

    /// The height of a mode line and the echo line in px.
    pub fn mode_line_height(&self) -> f32 {
        (self.line_height() + 5.).round()
    }

    /// The workspace modeline's font size in px, with the frame's zoom.
    pub fn workspace_font_size(&self) -> f32 {
        let zoom = self.font_size - self.default_font_size;
        (self.workspace_font_size + zoom).clamp(*FONT_SIZES.start(), *FONT_SIZES.end())
    }

    /// The height of the workspace modeline in px.
    pub fn workspace_modeline_height(&self) -> f32 {
        (self.workspace_font_size() * self.line_height + 4.).round()
    }

    /// The whole text rows above the mode line of a window `height` px high, at least one.
    pub(crate) fn text_rows(&self, height: f32) -> usize {
        // A height of whole rows must not lose one to float error.
        (((height - self.mode_line_height()) / self.line_height() + 0.001) as usize).max(1)
    }

    /// `text_rows` plus the row the mode line cuts off, if any, as Emacs draws it.
    pub(crate) fn drawn_rows(&self, height: f32) -> usize {
        let rows = (height - self.mode_line_height()) / self.line_height();
        ((rows - 0.001).ceil() as usize).max(1)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings::parse(None).expect("bundled settings are valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_defaults_parse() {
        let s = Settings::default();
        assert_eq!(s.font_family, None);
        assert_eq!(s.font_size, 14.0);
        assert_eq!(s.default_font_size, 14.0);
        assert_eq!(s.theme.cursor(), 0xffcc00);
        assert!(s.option_as_meta);
        assert_eq!(s.line_numbers, LineNumbers::Absolute);
        assert!(s.hl_line);
        assert!(s.notifications);
        assert_eq!(s.terminal_notify_after, 10);
        assert_eq!(s.max_watched_files, 10000);
        assert_eq!(s.grep_workers.get(), 1);
        assert_eq!(s.paste_fold_lines, 20);
        assert_eq!(s.table_width, 100);
        assert!(!s.hide_thoughts);
        assert_eq!((s.indent_width.get(), s.indent_tabs), (4, false));
        let s = Settings::parse(Some("grep_workers = 8")).unwrap();
        assert_eq!(s.grep_workers.get(), 8);
        assert_eq!(
            Settings::parse(Some("max_watched_files = 0"))
                .unwrap()
                .max_watched_files,
            0
        );
    }

    #[test]
    fn paste_folding_accepts_nonnegative_line_counts() {
        for n in [0, 3, 20] {
            let settings = Settings::parse(Some(&format!("paste_fold_lines = {n}"))).unwrap();
            assert_eq!(settings.paste_fold_lines, n);
        }
        for value in ["-1", "1.5", "\"many\""] {
            let error = Settings::parse(Some(&format!("paste_fold_lines = {value}"))).unwrap_err();
            assert!(error.contains("paste_fold_lines"), "{error}");
        }
    }

    #[test]
    fn table_width_accepts_nonnegative_widths() {
        let settings = Settings::parse(Some("table_width = 60")).unwrap();
        assert_eq!(settings.table_width, 60);
        for value in ["-1", "\"wide\""] {
            let error = Settings::parse(Some(&format!("table_width = {value}"))).unwrap_err();
            assert!(error.contains("table_width"), "{error}");
        }
    }

    #[test]
    fn hide_thoughts_is_a_bool() {
        assert!(
            Settings::parse(Some("hide_thoughts = true"))
                .unwrap()
                .hide_thoughts
        );
        let error = Settings::parse(Some("hide_thoughts = \"yes\"")).unwrap_err();
        assert!(error.contains("hide_thoughts"), "{error}");
    }

    #[test]
    fn every_language_has_a_bundled_indent_width() {
        let s = Settings::default();
        assert!(s.languages.keys().eq(LANGUAGES));
        for (name, language) in &s.languages {
            let width = if name == "rust" { 4 } else { 2 };
            assert_eq!(language.indent_width.unwrap().get(), width, "{name}");
            let spaces = ["elixir", "heex", "yaml"].contains(&name.as_str());
            assert_eq!(language.indent_tabs, spaces.then_some(false), "{name}");
        }
    }

    #[test]
    fn a_user_language_table_changes_single_keys() {
        let s = Settings::parse(Some("[languages.rust]\nindent_tabs = true")).unwrap();
        let rust = &s.languages["rust"];
        assert_eq!(rust.indent_width.unwrap().get(), 4);
        assert_eq!(rust.indent_tabs, Some(true));
    }

    #[test]
    fn bad_indentation_names_its_key() {
        for line in [
            "indent_width = 0",
            "indent_width = -2",
            "indent_width = 17",
            "indent_width = \"wide\"",
            "indent_tabs = \"yes\"",
            "indent_with = 2",
        ] {
            let key = line.split(' ').next().unwrap();
            for user in [line.into(), format!("[languages.rust]\n{line}")] {
                let err = Settings::parse(Some(&user)).unwrap_err();
                assert!(err.contains(key), "{user:?}: {err}");
                assert_eq!(
                    err.contains("languages.rust"),
                    user != line,
                    "{user:?}: {err}"
                );
            }
        }
        let err = Settings::parse(Some("[languages.rsut]\nindent_width = 2")).unwrap_err();
        assert!(err.starts_with("languages.rsut: unknown language"), "{err}");
        let err = Settings::parse(Some("languages.rust = 2")).unwrap_err();
        assert!(err.contains("languages.rust"), "{err}");
    }

    #[test]
    fn terminal_notify_after_accepts_nonnegative_seconds() {
        let settings = Settings::parse(Some("terminal_notify_after = 30")).unwrap();
        assert_eq!(settings.terminal_notify_after, 30);
        for value in ["-1", "\"soon\""] {
            let error =
                Settings::parse(Some(&format!("terminal_notify_after = {value}"))).unwrap_err();
            assert!(error.contains("terminal_notify_after"), "{error}");
        }
    }

    #[test]
    fn chrome_heights_follow_the_design() {
        let s = Settings::parse(Some("font_size = 15")).unwrap();
        assert_eq!(s.line_height(), 21.);
        assert_eq!(s.mode_line_height(), 26.);
        assert_eq!(s.workspace_modeline_height(), 22.);
        let s = Settings::parse(Some("line_height = 2\nworkspace_font_size = 10")).unwrap();
        assert_eq!(s.line_height(), 28.);
        assert_eq!(s.mode_line_height(), 33.);
        assert_eq!(s.workspace_modeline_height(), 24.);
    }

    #[test]
    fn the_workspace_font_takes_the_zoom_within_the_range() {
        let mut s = Settings::parse(Some("workspace_font_size = 6")).unwrap();
        assert_eq!(s.workspace_font_size(), 6.);
        s.zoom(2.);
        assert_eq!(s.workspace_font_size(), 8.);
        s.zoom(-4.);
        assert_eq!(s.workspace_font_size(), 6.);
    }

    #[test]
    fn user_keys_override_and_the_rest_stay_default() {
        let s = Settings::parse(Some(
            "font_size = 18\n[themes.default.faces]\nregion = { bg = 0x123456 }\nmode-line = { bg = 0x111111 }",
        ))
        .unwrap();
        let bundled = Settings::default().theme;
        assert_eq!(s.font_size, 18.0);
        assert_eq!(s.default_font_size, 18.0);
        assert_eq!(s.theme.face(FaceName::Region).bg, Some(0x123456));
        let line = s.theme.face(FaceName::ModeLine);
        assert_eq!(line.bg, Some(0x111111));
        assert_eq!(line.fg, bundled.face(FaceName::ModeLine).fg);
        let inactive = FaceName::ModeLineInactive;
        assert_eq!(s.theme.face(inactive), bundled.face(inactive));
        assert!(bundled.face(FaceName::Attachment).boxed.is_some());
        let boxed = "[themes.default.faces]\nattachment = { box = 0x504945, strike = true }";
        let attachment = Settings::parse(Some(boxed))
            .unwrap()
            .theme
            .face(FaceName::Attachment);
        assert_eq!(
            (attachment.boxed, attachment.strike),
            (Some(0x504945), true)
        );
        assert_eq!(s.theme.background(), bundled.background());
        let ansi = (0..16).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let s = Settings::parse(Some(&format!("[themes.default]\nansi = [{ansi}]"))).unwrap();
        assert_eq!(s.theme.ansi[1], 1);
        let s = Settings::parse(Some(
            "[themes.default.syntax]\nkeyword = { fg = 0xff0000 }\nfoo = { fg = 1, italic = true }",
        ))
        .unwrap();
        assert_eq!(s.theme.syntax["keyword"].fg, Some(0xff0000));
        assert_eq!(s.theme.syntax["string"], bundled.syntax["string"]);
        assert!(s.theme.syntax["foo"].italic);
    }

    #[test]
    fn syntax_overrides_merge_attributes_and_can_disable_inherited_styles() {
        let defaults = "theme = 'mine'\n[themes.default.syntax]\ncomment = { italic = true }\nkeyword = { bold = true }\n";
        for (overrides, italic, bold) in [
            ("comment = { fg = 7 }\nkeyword = { fg = 8 }", true, true),
            (
                "comment = { fg = 7, italic = false }\nkeyword = { fg = 8, bold = false }",
                false,
                false,
            ),
        ] {
            let settings = format!("{defaults}[themes.mine.syntax]\n{overrides}");
            let theme = Settings::parse(Some(&settings)).unwrap().theme;
            assert_eq!(
                (theme.syntax["comment"].fg, theme.syntax["comment"].italic),
                (Some(7), italic)
            );
            assert_eq!(
                (theme.syntax["keyword"].fg, theme.syntax["keyword"].bold),
                (Some(8), bold)
            );
            assert_eq!(
                theme.syntax["string"],
                Settings::default().theme.syntax["string"]
            );
        }
    }

    #[test]
    fn the_theme_key_picks_a_table_merged_over_default() {
        let s = Settings::parse(Some(
            "theme = \"mine\"\n[themes.mine.faces]\ndefault = { bg = 1 }",
        ))
        .unwrap();
        let bundled = Settings::default().theme;
        assert_eq!(s.theme.background(), 1);
        assert_eq!(s.theme.foreground(), bundled.foreground());
        assert_eq!(s.theme.ansi, bundled.ansi);
        let name = FaceName::SessionBlock;
        assert_eq!(s.theme.face(name), bundled.face(name));
    }

    #[test]
    fn every_face_is_bundled_and_read_by_name() {
        let names = [
            "default",
            "cursor",
            "echo",
            "separator",
            "mode-line",
            "mode-line-inactive",
            "mode-line-dim",
            "mode-line-buffer-id",
            "mode-line-elixir",
            "mode-line-javascript",
            "mode-line-typescript",
            "mode-line-rust",
            "mode-line-yaml",
            "mode-line-markdown",
            "mode-line-toml",
            "workspace-bar",
            "workspace-current",
            "divider",
            "line-number",
            "line-number-current",
            "hl-line",
            "region",
            "match",
            "match-current",
            "completion-match",
            "completion-selected",
            "annotation",
            "prompt",
            "directory",
            "grep-file",
            "grep-line-number",
            "vcs-branch",
            "status-modified",
            "status-waiting",
            "status-running",
            "status-failed",
            "status-info",
            "session-user",
            "session-user-rule",
            "session-thought",
            "session-block",
            "session-code",
            "diff-added",
            "diff-removed",
            "diff-hunk",
            "diff-file-modified",
            "diff-file-added",
            "diff-file-deleted",
            "diff-file-untracked",
            "diff-list-group",
            "key-hint",
            "permission",
            "link",
            "attachment",
            "message-at-point",
            "quality-poor",
            "quality-common",
            "quality-uncommon",
            "quality-rare",
            "quality-epic",
            "quality-legendary",
            "quality-artifact",
            "session-list-group",
            "session-list-pinned",
            "session-list-count",
            "session-list-today",
            "agent-claude",
            "agent-codex",
        ];
        let theme = Settings::default().theme;
        assert_eq!(theme.faces.len(), names.len());
        // A theme can't unset what it inherits, and inline code sits on whatever is under it.
        assert_eq!(theme.face(FaceName::SessionCode).bg, None);
        for name in names {
            let parsed = toml::Value::String(name.into()).try_into().unwrap();
            assert!(theme.faces.contains_key(&parsed), "{name}");
            if name.starts_with("quality-")
                || name.starts_with("session-list-")
                || name.starts_with("agent-")
                || name == "session-user-rule"
            {
                assert!(theme.face(parsed).fg.is_some(), "{name}");
            }
        }
        let user = theme.face(FaceName::SessionUser);
        assert!(user.fg.is_some() && user.bg.is_some() && user.bold);
    }

    #[test]
    fn faces_stack_with_unset_attributes_taking_what_is_under() {
        let s = Settings::parse(Some(
            "[themes.default.faces]\nstatus-failed = { fg = 7 }\nmode-line = { fg = 8, bg = 9 }",
        ))
        .unwrap();
        let (bar, failed) = (
            FaceRef::Face(FaceName::ModeLine),
            FaceRef::Face(FaceName::StatusFailed),
        );
        let face = s.theme.resolve(&[bar, failed, FaceRef::Bold]);
        assert_eq!((face.fg, face.bg, face.bold), (Some(7), Some(9), true));
    }

    #[test]
    fn bundled_claude_agent_and_user_overrides_or_additions() {
        let claude = &Settings::default().agents["claude"];
        assert_eq!(claude.command, "claude-agent-acp");
        assert!(claude.args.is_empty());
        let env: Vec<_> = (claude.env.iter())
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        assert_eq!(
            env,
            [
                "CLAUDE_CODE_ENABLE_TASKS=1",
                "CLAUDE_CODE_ENABLE_TODO_TOOLS=1"
            ]
        );
        assert_eq!(claude.default_mode.as_deref(), Some("auto"));
        let s = Settings::parse(Some(
            "[agents.claude]\ncommand = \"/opt/claude\"\n[agents.codex]\ncommand = \"codex-acp\"\nargs = [\"-v\"]",
        ))
        .unwrap();
        assert_eq!(s.agents["claude"].command, "/opt/claude");
        assert_eq!(s.agents["claude"].default_mode.as_deref(), Some("auto"));
        assert_eq!(s.agents["codex"].args, ["-v"]);
        assert_eq!(s.agents["codex"].default_mode, None);
    }

    #[test]
    fn enabled_agents_must_be_registered() {
        assert_eq!(Settings::default().enabled_agents, None);
        let s = Settings::parse(Some("enabled_agents = [\"claude\"]")).unwrap();
        assert_eq!(s.enabled_agents, Some(vec!["claude".into()]));
        let err = Settings::parse(Some("enabled_agents = [\"codex\"]")).unwrap_err();
        assert_eq!(err, "enabled_agents: \"codex\" is not a registered agent");
        let err = Settings::parse(Some("enabled_agents = \"claude\"")).unwrap_err();
        assert!(err.contains("enabled_agents"), "{err}");
    }

    #[test]
    fn bad_files_are_rejected() {
        for (user, needle) in [
            ("font_size = \"big\"", "font_size"),
            ("font_sise = 16", "font_sise"),
            ("theme = \"nope\"", "nope"),
            ("[theme]\nbackground = 1", "theme"),
            ("[themes.other.faces]\nmode-lin = { fg = 1 }", "mode-lin"),
            (
                "[themes.other.faces]\nregion = { background = 1 }",
                "background",
            ),
            ("[themes.other.syntax]\nkeyword = 1", "themes.other"),
            ("[themes.other]\nbackground = 1", "background"),
            ("line_numbers = \"sometimes\"", "sometimes"),
            ("hl_line = \"yes\"", "hl_line"),
            ("notifications = \"yes\"", "notifications"),
            ("font_size = 0", "outside"),
            ("line_height = 0.5", "line_height 0.5 is outside"),
            ("line_height = 3.5", "line_height 3.5 is outside"),
            (
                "workspace_font_size = 5",
                "workspace_font_size 5 is outside",
            ),
            (
                "workspace_font_size = 100",
                "workspace_font_size 100 is outside",
            ),
            ("font_size = ", ""),
            ("max_watched_files = -1", "max_watched_files"),
            ("max_watched_files = \"many\"", "max_watched_files"),
            ("grep_workers = 0", "grep_workers"),
            ("grep_workers = -1", "grep_workers"),
            ("grep_workers = \"many\"", "grep_workers"),
            ("grep_workers = 1.5", "grep_workers"),
            ("[agents.claude]\ncomand = \"x\"", "agents.claude"),
            ("[agents.mine]\nargs = []", "agents.mine"),
            (
                "[agents.mine]\ncommand = \"\"",
                "agents.mine: command is empty",
            ),
            (
                "[agents.mine]\ncommand = \"  \"",
                "agents.mine: command is empty",
            ),
            ("[agents.claude]\nargs = \"-v\"", "args"),
            (
                "[agents.claude.env]\n\"A=B\" = \"c\"",
                "agents.claude: env \"A=B\"",
            ),
            (
                "[agents.claude.env]\nA = \"\\u0000\"",
                "agents.claude: env A",
            ),
        ] {
            let err = Settings::parse(Some(user)).unwrap_err();
            assert!(err.contains(needle), "{user:?}: {err}");
        }
    }
}
