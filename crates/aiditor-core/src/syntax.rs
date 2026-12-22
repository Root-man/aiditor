//! Tree-sitter parsing of a visited file and highlighting of the lines a window shows.

use crate::Msg;
use crate::buffer::{BufferId, Face};
use ropey::Rope;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;
use tree_sitter::{
    InputEdit, Language, Node, Parser, Point, Query, QueryCursor, StreamingIterator, Tree,
};

pub(crate) mod indent;
mod locals;

/// A language and its highlights query.
struct Grammar {
    language: Language,
    highlights: Query,
    locals: Option<Query>,
    indent: Option<&'static indent::Rules>,
}

/// The languages `language` knows, in lower case, sorted: the names of `[languages.<name>]` tables.
pub(crate) const LANGUAGES: [&str; 9] = [
    "elixir",
    "heex",
    "javascript",
    "markdown",
    "rust",
    "toml",
    "tsx",
    "typescript",
    "yaml",
];

/// The language a file extension or a fence's full name or extension names, and its grammar. A
/// new one goes in `LANGUAGES` too.
fn language(name: &str) -> Option<(&'static str, &'static Grammar)> {
    Some(match name {
        "javascript" | "js" | "mjs" | "cjs" | "jsx" => ("JavaScript", &JAVASCRIPT),
        "typescript" | "ts" | "mts" | "cts" => ("TypeScript", &TYPESCRIPT),
        "tsx" => ("TSX", &TSX),
        "rust" | "rs" => ("Rust", &RUST),
        "elixir" | "ex" | "exs" => ("Elixir", &ELIXIR),
        "heex" => ("HEEx", &HEEX),
        "yaml" | "yml" => ("YAML", &YAML),
        "md" | "markdown" => ("Markdown", &MARKDOWN),
        "toml" => ("TOML", &TOML),
        _ => return None,
    })
}

/// Compiles `queries` joined, later patterns overriding earlier ones, as Zed and Helix extend
/// JavaScript's query for TypeScript.
fn grammar(language: Language, queries: &[&str]) -> Grammar {
    let highlights = Query::new(&language, &queries.concat()).expect("bundled queries compile");
    Grammar {
        language,
        highlights,
        locals: None,
        indent: None,
    }
}

impl Grammar {
    fn with_locals(mut self, queries: &[&str]) -> Self {
        self.locals =
            Some(Query::new(&self.language, &queries.concat()).expect("bundled locals compile"));
        self
    }

    fn with_indent(mut self, rules: &'static indent::Rules) -> Self {
        self.indent = Some(rules);
        self
    }
}

const JS: &str = tree_sitter_javascript::HIGHLIGHT_QUERY;
const JSX: &str = tree_sitter_javascript::JSX_HIGHLIGHT_QUERY;
const TS: &str = tree_sitter_typescript::HIGHLIGHTS_QUERY;

static JAVASCRIPT: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(tree_sitter_javascript::LANGUAGE.into(), &[JS, JSX])
        .with_locals(&[tree_sitter_javascript::LOCALS_QUERY])
});
static TYPESCRIPT: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        &[JS, TS],
    )
    .with_locals(&[
        tree_sitter_javascript::LOCALS_QUERY,
        tree_sitter_typescript::LOCALS_QUERY,
    ])
});
static TSX: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(tree_sitter_typescript::LANGUAGE_TSX.into(), &[JS, JSX, TS]).with_locals(&[
        tree_sitter_javascript::LOCALS_QUERY,
        tree_sitter_typescript::LOCALS_QUERY,
    ])
});
static RUST: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_rust::LANGUAGE.into(),
        &[
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            "(let_declaration pattern: (identifier) @variable)
           (closure_parameters (identifier) @variable.parameter)",
        ],
    )
    .with_locals(&[include_str!("../queries/rust/locals.scm")])
    .with_indent(&indent::RUST)
});
static ELIXIR: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_elixir::LANGUAGE.into(),
        &[tree_sitter_elixir::HIGHLIGHTS_QUERY],
    )
    .with_indent(&indent::elixir::RULES)
});
static ELIXIR_INJECTIONS: LazyLock<Query> = LazyLock::new(|| {
    Query::new(
        &ELIXIR.language,
        // The second is one not closed yet.
        r#"((sigil (sigil_name) @_name (quoted_content) @content) (#eq? @_name "H"))
           ((ERROR (sigil_name) @_name . ["\"\"\"" "'''"] . (quoted_content) @content) (#eq? @_name "H"))"#,
    )
    .expect("bundled queries compile")
});
static HEEX_INJECTIONS: LazyLock<Query> = LazyLock::new(|| {
    Query::new(&HEEX.language, tree_sitter_heex::INJECTIONS_QUERY).expect("bundled queries compile")
});
static HEEX: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_heex::LANGUAGE.into(),
        &[tree_sitter_heex::HIGHLIGHTS_QUERY],
    )
    .with_indent(&indent::heex::RULES)
});
static YAML: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_yaml::LANGUAGE.into(),
        &[tree_sitter_yaml::HIGHLIGHTS_QUERY],
    )
});
static MARKDOWN: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_md::LANGUAGE.into(),
        &[tree_sitter_md::HIGHLIGHT_QUERY_BLOCK],
    )
});
static MARKDOWN_INLINE: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_md::INLINE_LANGUAGE.into(),
        &[tree_sitter_md::HIGHLIGHT_QUERY_INLINE],
    )
});
static MARKDOWN_INJECTIONS: LazyLock<Query> = LazyLock::new(|| {
    Query::new(
        &MARKDOWN.language,
        "[(inline) (pipe_table_cell)] @content
         (fenced_code_block (info_string (language) @language)
                            (code_fence_content) @content)",
    )
    .expect("bundled queries compile")
});
static TOML: LazyLock<Grammar> = LazyLock::new(|| {
    grammar(
        tree_sitter_toml_ng::LANGUAGE.into(),
        // The bundled query colours a plain key as a type; keys in a pair are properties.
        &[
            tree_sitter_toml_ng::HIGHLIGHTS_QUERY,
            "(pair (bare_key) @property)",
        ],
    )
});

/// Text over this many bytes is parsed by a `Parse` effect, not on the core thread.
pub(crate) const PARSE_CUT: usize = 64 * 1024;

/// A buffer's syntax tree, kept in step with its text.
pub(crate) struct Syntax {
    /// The language's name, for the mode line.
    pub(crate) name: &'static str,
    grammar: &'static Grammar,
    parser: Parser,
    tree: Tree,
    injections: Vec<Injection>,
    /// Edits since the last parse.
    stale: bool,
    /// A `Parse` is outstanding.
    parsing: bool,
    /// The edits made since the outstanding `Parse` was asked for, replayed on its result.
    since: Vec<InputEdit>,
    /// The last highlights: their ranges, palette and runs, reused while the tree is unchanged.
    cache: RefCell<Option<Highlights>>,
    locals: RefCell<locals::Cache>,
}

// The core hands a `Syntax` to a service in a `Parse`.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<Syntax>();
};

type Runs = Vec<(Range<usize>, Face)>;
type Highlights = (Vec<Range<usize>>, BTreeMap<String, Face>, Runs);

#[derive(Clone)]
struct Injection {
    grammar: &'static Grammar,
    ranges: Vec<tree_sitter::Range>,
    tree: Tree,
    children: Vec<Injection>,
    locals: RefCell<locals::Cache>,
}

fn content_ranges(node: Node) -> Vec<tree_sitter::Range> {
    let mut range = node.range();
    let mut ranges = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "block_continuation" {
            if range.start_byte < child.start_byte() {
                ranges.push(tree_sitter::Range {
                    end_byte: child.start_byte(),
                    end_point: child.start_position(),
                    ..range
                });
            }
            range.start_byte = child.end_byte();
            range.start_point = child.end_position();
        }
    }
    if range.start_byte < range.end_byte {
        ranges.push(range);
    }
    ranges
}

fn injections(
    host: &'static Grammar,
    text: &Rope,
    tree: &Tree,
    old: Vec<Injection>,
) -> Vec<Injection> {
    let (query, default): (&Query, &Grammar) = if std::ptr::eq(host, &*MARKDOWN) {
        (&MARKDOWN_INJECTIONS, &MARKDOWN_INLINE)
    } else if std::ptr::eq(host, &*ELIXIR) {
        (&ELIXIR_INJECTIONS, &HEEX)
    } else if std::ptr::eq(host, &*HEEX) {
        (&HEEX_INJECTIONS, &ELIXIR)
    } else {
        return Vec::new();
    };
    let mut old: BTreeMap<_, _> = old
        .into_iter()
        .map(|i| (i.ranges[0].start_byte, i))
        .collect();
    let mut parser = Parser::new();
    let mut cursor = QueryCursor::new();
    let source = |node: Node| {
        text.byte_slice(node.byte_range())
            .chunks()
            .map(str::as_bytes)
    };
    let mut matches = cursor.matches(query, tree.root_node(), source);
    let included = tree.included_ranges();
    let mut regions = Vec::new();
    let mut combined = BTreeMap::<usize, Vec<tree_sitter::Range>>::new();
    while let Some(m) = matches.next() {
        let mut content = None;
        let mut grammar: Option<&Grammar> = Some(default);
        for c in m.captures() {
            match query.capture_names()[c.index as usize] {
                "content" | "injection.content" => content = Some(c.node),
                "language" => {
                    let name = text.byte_slice(c.node.byte_range()).to_string();
                    // Markdown stays out of fences: a nested Markdown injection is not handled.
                    grammar = language(&name)
                        .map(|(_, g)| g)
                        .filter(|g| !std::ptr::eq(*g, &*MARKDOWN));
                }
                _ => {}
            }
        }
        let (Some(content), Some(grammar)) = (content, grammar) else {
            continue;
        };
        let ranges = content_ranges(content)
            .into_iter()
            .flat_map(|r| {
                included.iter().filter_map(move |parent| {
                    let start_byte = r.start_byte.max(parent.start_byte);
                    let end_byte = r.end_byte.min(parent.end_byte);
                    (start_byte < end_byte).then_some(tree_sitter::Range {
                        start_byte,
                        end_byte,
                        start_point: r.start_point.max(parent.start_point),
                        end_point: r.end_point.min(parent.end_point),
                    })
                })
            })
            .collect::<Vec<_>>();
        if query
            .property_settings(m.pattern_index)
            .iter()
            .any(|p| p.key.as_ref() == "injection.combined")
        {
            combined.entry(m.pattern_index).or_default().extend(ranges);
        } else {
            regions.push((grammar, ranges));
        }
    }
    regions.extend(combined.into_values().map(|ranges| (default, ranges)));
    let mut injections = Vec::new();
    for (grammar, ranges) in regions {
        let Some(first) = ranges.first() else {
            continue;
        };
        let previous = old
            .remove(&first.start_byte)
            .filter(|i| std::ptr::eq(i.grammar, grammar) && i.ranges == ranges);
        parser
            .set_language(&grammar.language)
            .expect("bundled grammar");
        parser
            .set_included_ranges(&ranges)
            .expect("ordered content ranges");
        let tree = parse(&mut parser, text, previous.as_ref().map(|i| &i.tree));
        let (old_children, locals) = previous.map_or_else(
            || (Vec::new(), RefCell::default()),
            |i| (i.children, i.locals),
        );
        let children = self::injections(grammar, text, &tree, old_children);
        injections.push(Injection {
            grammar,
            ranges,
            tree,
            children,
            locals,
        });
    }
    injections.sort_by_key(|i| i.ranges[0].start_byte);
    injections
}

impl Injection {
    fn edit(&mut self, edit: &InputEdit) {
        if self.grammar.locals.is_some() {
            self.locals.get_mut().edit(&self.tree, edit);
        }
        self.tree.edit(edit);
        for range in &mut self.ranges {
            edit.edit_range(range);
        }
        for child in &mut self.children {
            child.edit(edit);
        }
    }
}

fn paint_injections(
    injections: &[Injection],
    text: &Rope,
    bytes: Range<usize>,
    palette: &BTreeMap<String, Face>,
    painted: &mut [Option<Face>],
) {
    // Combined directives can surround other expressions, so sibling ends are not sorted.
    for injection in injections
        .iter()
        .take_while(|i| i.ranges[0].start_byte < bytes.end)
        .filter(|i| i.ranges.last().unwrap().end_byte > bytes.start)
    {
        let first = injection
            .ranges
            .partition_point(|r| r.end_byte <= bytes.start);
        for included in injection.ranges[first..]
            .iter()
            .take_while(|r| r.start_byte < bytes.end)
        {
            let start = included.start_byte.max(bytes.start);
            let end = included.end_byte.min(bytes.end);
            if start >= end {
                continue;
            }
            let painted = &mut painted[start - bytes.start..end - bytes.start];
            if !std::ptr::eq(injection.grammar, &*MARKDOWN_INLINE) {
                painted.fill(None);
            }
            paint(
                injection.grammar,
                &injection.tree,
                text,
                start..end,
                palette,
                painted,
                &injection.locals,
            );
            paint_injections(&injection.children, text, start..end, palette, painted);
        }
    }
}

/// The byte offset and tree-sitter point of char `char_idx`.
pub(crate) fn position(text: &Rope, char_idx: usize) -> (usize, Point) {
    let byte = text.char_to_byte(char_idx);
    let row = text.char_to_line(char_idx);
    (byte, Point::new(row, byte - text.line_to_byte(row)))
}

fn parse(parser: &mut Parser, text: &Rope, old: Option<&Tree>) -> Tree {
    let mut read = |byte: usize, _| match byte < text.len_bytes() {
        true => {
            let (chunk, start, _, _) = text.chunk_at_byte(byte);
            &chunk.as_bytes()[byte - start..]
        }
        false => &[][..],
    };
    (parser.parse_with_options(&mut read, old, None))
        .expect("a parse without timeout or cancellation finishes")
}

type NodeRange = (usize, usize);
type Locals = BTreeMap<NodeRange, Option<u32>>;

fn local_pattern(query: &Query, pattern: usize, local: bool) -> bool {
    query
        .property_predicates(pattern)
        .iter()
        .all(|(p, positive)| p.key.as_ref() != "local" || local == *positive)
}

fn paint(
    grammar: &Grammar,
    tree: &Tree,
    text: &Rope,
    bytes: Range<usize>,
    palette: &BTreeMap<String, Face>,
    painted: &mut [Option<Face>],
    locals: &RefCell<locals::Cache>,
) {
    let locals = locals
        .borrow_mut()
        .locals(grammar, tree, text, bytes.clone());
    let compose = std::ptr::eq(grammar, &*MARKDOWN_INLINE);
    let query = &grammar.highlights;
    let faces: Vec<_> = query
        .capture_names()
        .iter()
        .map(|name| face(palette, name))
        .collect();
    let mut cursor = QueryCursor::new();
    cursor.set_byte_range(bytes.clone());
    let source = |node: Node| {
        text.byte_slice(node.byte_range())
            .chunks()
            .map(str::as_bytes)
    };
    let mut matches = cursor.matches(query, tree.root_node(), source);
    let mut captures = Vec::new();
    while let Some(m) = matches.next() {
        for capture in m.captures() {
            let key = (capture.node.start_byte(), capture.node.end_byte());
            if !local_pattern(query, m.pattern_index, locals.contains_key(&key)) {
                continue;
            }
            if let Some(face) = faces[capture.index as usize] {
                captures.push((capture.node.byte_range(), m.pattern_index, face));
            }
        }
    }
    for (&(start, end), capture) in locals
        .range(..(bytes.end, 0))
        .rev()
        .take_while(|((_, end), _)| *end > bytes.start)
    {
        if let Some(face) = capture.and_then(|c| faces[c as usize]) {
            captures.push((start..end, usize::MAX, face));
        }
    }
    // Painted in order, so the innermost node wins, then the later pattern on one node.
    captures.sort_by_key(|(r, pattern, _)| (Reverse(r.len()), *pattern));
    for (r, _, face) in captures {
        let clamp = |b: usize| b.clamp(bytes.start, bytes.end) - bytes.start;
        for under in &mut painted[clamp(r.start)..clamp(r.end).max(clamp(r.start))] {
            *under = Some(if compose {
                face.over(under.unwrap_or_default())
            } else {
                face
            });
        }
    }
}

/// `name`'s face in `palette`, or that of its longest dotted prefix there.
pub(crate) fn face(palette: &BTreeMap<String, Face>, mut name: &str) -> Option<Face> {
    loop {
        if let Some(&face) = palette.get(name) {
            return Some(face);
        }
        name = &name[..name.rfind('.')?];
    }
}

impl Syntax {
    pub(crate) fn snapshot(&self) -> Self {
        Self {
            locals: self.locals.clone(),
            ..self.copy()
        }
    }

    /// A copy without the locals cache, which a parse doesn't touch.
    fn copy(&self) -> Self {
        let mut parser = Parser::new();
        parser
            .set_language(&self.grammar.language)
            .expect("bundled grammar");
        Self {
            name: self.name,
            grammar: self.grammar,
            parser,
            tree: self.tree.clone(),
            injections: self.injections.clone(),
            stale: false,
            parsing: false,
            since: Vec::new(),
            cache: RefCell::default(),
            locals: RefCell::default(),
        }
    }

    /// `text` parsed in the language `path`'s extension names, if aiditor has its grammar. Text
    /// over the cut is left for a `Parse`.
    pub(crate) fn for_file(path: &Path, text: &Rope) -> Option<Syntax> {
        let mut ext = path.extension()?.to_str()?;
        // An EEx template (`a.html.heex.eex`) is highlighted as the file it generates.
        if ext == "eex" {
            ext = Path::new(path.file_stem()?).extension()?.to_str()?;
        }
        let (name, grammar) = language(ext)?;
        let mut parser = Parser::new();
        (parser.set_language(&grammar.language)).expect("bundled grammars suit this tree-sitter");
        // Text over the cut starts uncoloured, with an empty tree, until its `Parse` arrives.
        let large = text.len_bytes() > PARSE_CUT;
        let tree = match large {
            true => parser.parse("", None).expect("an empty parse finishes"),
            false => parse(&mut parser, text, None),
        };
        let injections = injections(grammar, text, &tree, Vec::new());
        Some(Syntax {
            name,
            grammar,
            parser,
            tree,
            injections,
            stale: large,
            parsing: false,
            since: Vec::new(),
            cache: RefCell::default(),
            locals: RefCell::default(),
        })
    }

    /// Records that the text from `start` to `old_end` became the text from `start` to `new_end`.
    pub(crate) fn edit(
        &mut self,
        start: (usize, Point),
        old_end: (usize, Point),
        new_end: (usize, Point),
    ) {
        let edit = InputEdit {
            start_byte: start.0,
            old_end_byte: old_end.0,
            new_end_byte: new_end.0,
            start_position: start.1,
            old_end_position: old_end.1,
            new_end_position: new_end.1,
        };
        self.apply(&edit);
        if self.parsing {
            self.since.push(edit);
        }
        self.stale = true;
    }

    fn apply(&mut self, edit: &InputEdit) {
        // Only a grammar with locals reads the cache; walking the tree for others costs per edit.
        if self.grammar.locals.is_some() {
            self.locals.get_mut().edit(&self.tree, edit);
        }
        self.apply_to_trees(edit);
    }

    fn apply_to_trees(&mut self, edit: &InputEdit) {
        self.tree.edit(edit);
        for injection in &mut self.injections {
            injection.edit(edit);
        }
        self.cache.take();
    }

    /// Reparses `text`, reusing the old tree, if it was edited since the last parse.
    pub(crate) fn reparse(&mut self, text: &Rope) -> bool {
        let stale = std::mem::take(&mut self.stale);
        if stale {
            self.parse(text);
        }
        stale
    }

    fn parse(&mut self, text: &Rope) {
        // An empty tree stands in for one never parsed, which has nothing to reuse.
        let old = (self.tree.root_node().child_count() > 0).then_some(&self.tree);
        self.tree = parse(&mut self.parser, text, old);
        self.injections = injections(
            self.grammar,
            text,
            &self.tree,
            std::mem::take(&mut self.injections),
        );
        self.cache.take();
    }

    /// A parse of `text` for a service, if it is over the cut, was edited since the last parse
    /// and none is outstanding.
    pub(crate) fn ask(&mut self, text: &Rope) -> Option<Parse> {
        if text.len_bytes() <= PARSE_CUT || !self.stale || self.parsing {
            return None;
        }
        (self.stale, self.parsing) = (false, true);
        Some(Parse {
            syntax: self.copy(),
            text: text.clone(),
        })
    }

    /// Takes the outstanding parse's result, moved by the edits made since it was asked for. The
    /// locals cache stays: it saw every edit, and a new tree rebuilds what changed.
    pub(crate) fn parsed(&mut self, parse: Parse) {
        if !std::mem::take(&mut self.parsing) {
            return;
        }
        (self.tree, self.injections) = (parse.syntax.tree, parse.syntax.injections);
        let since = std::mem::take(&mut self.since);
        for edit in &since {
            self.apply_to_trees(edit);
        }
        self.stale |= !since.is_empty();
        self.cache.take();
    }

    /// The faces `palette` gives the chars of sorted, disjoint `ranges` of `text`, as sorted,
    /// disjoint char ranges. Painting queries each range alone; scope-relative binding records
    /// retain inherited definitions outside the window.
    pub(crate) fn highlights(
        &self,
        text: &Rope,
        ranges: &[Range<usize>],
        palette: &BTreeMap<String, Face>,
    ) -> Runs {
        if let Some((cached, faces, runs)) = &*self.cache.borrow()
            && cached == ranges
            && faces == palette
        {
            return runs.clone();
        }
        let mut runs: Runs = Vec::new();
        for range in ranges {
            let bytes = text.char_to_byte(range.start)..text.char_to_byte(range.end);
            let mut painted = vec![None; bytes.len()];
            paint(
                self.grammar,
                &self.tree,
                text,
                bytes.clone(),
                palette,
                &mut painted,
                &self.locals,
            );
            paint_injections(&self.injections, text, bytes.clone(), palette, &mut painted);
            let mut byte = 0;
            for (i, c) in text.slice(range.clone()).chars().enumerate() {
                let at = range.start + i;
                match (painted[byte], runs.last_mut()) {
                    (Some(face), Some((r, last))) if r.end == at && *last == face => r.end += 1,
                    (Some(face), _) => runs.push((at..at + 1, face)),
                    (None, _) => {}
                }
                byte += c.len_utf8();
            }
        }
        *self.cache.borrow_mut() = Some((ranges.to_vec(), palette.clone(), runs.clone()));
        runs
    }
}

/// A large buffer's text and last tree, parsed off the core thread by `Parse::run`.
pub struct Parse {
    syntax: Syntax,
    text: Rope,
}

impl Parse {
    /// Parses the text, reusing the last tree, and answers with `Msg::Parsed`.
    pub fn run(mut self, buffer: BufferId) -> Msg {
        self.syntax.parse(&self.text);
        Msg::Parsed {
            buffer,
            parse: self,
        }
    }
}

impl Clone for Parse {
    fn clone(&self) -> Self {
        Parse {
            syntax: self.syntax.copy(),
            text: self.text.clone(),
        }
    }
}

/// `Tree` has no `PartialEq`; its S-expression shows every node.
impl PartialEq for Parse {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.syntax.tree.root_node().to_sexp() == other.syntax.tree.root_node().to_sexp()
    }
}

impl std::fmt::Debug for Parse {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        (f.debug_struct("Parse"))
            .field("language", &self.syntax.name)
            .field("bytes", &self.text.len_bytes())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::Harness;

    fn fg(color: u32) -> Face {
        Face {
            fg: Some(color),
            ..Face::default()
        }
    }

    fn palette(entries: &[(&str, u32)]) -> BTreeMap<String, Face> {
        (entries.iter())
            .map(|&(k, v)| (k.to_string(), fg(v)))
            .collect()
    }

    /// Each coloured run of `text` parsed as `file`, as (text, colour).
    fn runs(file: &str, text: &str, palette: &BTreeMap<String, Face>) -> Vec<(String, u32)> {
        let rope = Rope::from_str(text);
        let syntax = Syntax::for_file(Path::new(file), &rope).unwrap();
        (syntax
            .highlights(&rope, &[0..rope.len_chars()], palette)
            .into_iter())
        .map(|(r, f)| (rope.slice(r).to_string(), f.fg.unwrap()))
        .collect()
    }

    #[test]
    fn languages_by_extension() {
        let rope = Rope::from_str("x");
        let exts = ["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"];
        for ext in exts.into_iter().chain([
            "rs", "ex", "exs", "heex", "yml", "yaml", "md", "markdown", "toml",
        ]) {
            let path = format!("a.{ext}");
            let name = Syntax::for_file(Path::new(&path), &rope).expect(ext).name;
            assert!(LANGUAGES.contains(&name.to_lowercase().as_str()), "{name}");
        }
        for name in LANGUAGES {
            assert_eq!(language(name).unwrap().0.to_lowercase(), name);
        }
        for file in ["a.html.heex.eex", "a.ex.eex", "a.js.eex"] {
            assert!(Syntax::for_file(Path::new(file), &rope).is_some(), "{file}");
        }
        assert!(Syntax::for_file(Path::new("a.eex"), &rope).is_none());
        assert!(Syntax::for_file(Path::new("a.html.eex"), &rope).is_none());
        assert!(Syntax::for_file(Path::new("a.txt"), &rope).is_none());
        assert!(Syntax::for_file(Path::new("Makefile"), &rope).is_none());
    }

    #[test]
    fn a_typescript_snippet() {
        let p = palette(&[("keyword", 1), ("type", 2), ("number", 3), ("string", 4)]);
        assert_eq!(
            runs("a.ts", "const x: number = 1; // é\nlet s = \"hi\";", &p),
            [
                ("const".into(), 1),
                ("number".into(), 2),
                ("1".into(), 3),
                ("let".into(), 1),
                ("\"hi\"".into(), 4),
            ]
        );
    }

    #[test]
    fn rust_elixir_heex_and_yaml_snippets() {
        let p = palette(&[
            ("keyword", 1),
            ("function", 2),
            ("module", 3),
            ("tag", 4),
            ("attribute", 5),
            ("string", 6),
            ("property", 7),
            ("boolean", 8),
        ]);
        let r = |file, text| runs(file, text, &p);
        assert_eq!(
            r("a.rs", "fn main() {}"),
            [("fn".into(), 1), ("main".into(), 2)]
        );
        assert_eq!(
            r("a.ex", "defmodule Foo do end"),
            [
                ("defmodule".into(), 1),
                ("Foo".into(), 3),
                ("do".into(), 1),
                ("end".into(), 1),
            ]
        );
        assert_eq!(
            r("a.heex", "<div class=\"a\"></div>"),
            [
                ("div".into(), 4),
                ("class".into(), 5),
                ("\"a\"".into(), 6),
                ("div".into(), 4),
            ]
        );
        assert_eq!(
            r("a.yaml", "a: true"),
            [("a".into(), 7), ("true".into(), 8)]
        );
    }

    #[test]
    fn markdown_blocks() {
        let p = palette(&[
            ("text.title", 1),
            ("text.literal", 2),
            ("punctuation.special", 3),
            ("text.reference", 4),
            ("text.uri", 5),
        ]);
        assert_eq!(
            runs(
                "a.md",
                "# Title\n\n- item\n\n> quote\n\n---\n\n```sh\nfn x\n```\n\n[a]: http://x\n",
                &p
            ),
            [
                ("#".into(), 3),
                ("Title".into(), 1),
                // Markers' nodes take the space or newline after them.
                ("- ".into(), 3),
                ("> ".into(), 3),
                ("---\n".into(), 3),
                ("```sh\nfn x\n```\n".into(), 2),
                ("[a]".into(), 4),
                ("http://x".into(), 5),
            ]
        );
    }

    fn faces(file: &str, text: &str) -> Vec<Face> {
        let rope = Rope::from_str(text);
        let syntax = Syntax::for_file(Path::new(file), &rope).unwrap();
        let mut faces = vec![Face::default(); rope.len_chars()];
        for (range, face) in syntax.highlights(
            &rope,
            &[0..rope.len_chars()],
            &crate::settings::Settings::default().theme.syntax,
        ) {
            faces[range].fill(face);
        }
        faces
    }

    fn face_at(text: &str, faces: &[Face], needle: &str) -> Face {
        faces[text[..text.find(needle).unwrap()].chars().count()]
    }

    #[test]
    fn heex_sigils_and_standalone_templates_have_elixir_expressions() {
        let template = r#"<div class="a" id={String.upcase("é")}><%= if true do %>
          <.card value={%{count: 42}} /> plain
          <%= String.downcase("VALUE") %><% end %><!-- comment --></div>"#;
        let p = crate::settings::Settings::default().theme.syntax;
        for (file, text) in [
            ("a.heex", template.to_string()),
            (
                "a.ex",
                format!("def render(assigns) do\n~H\"\"\"\n{template}\n\"\"\"\nend"),
            ),
            // Not closed yet.
            (
                "a.ex",
                format!("def render(assigns) do\n~H\"\"\"\n{template}\n"),
            ),
            (
                "a.md",
                format!(
                    "> ```elixir\n> ~H\"\"\"\n> {}\n> \"\"\"\n> ```\n",
                    template.replace('\n', "\n> ")
                ),
            ),
        ] {
            let highlighted = faces(file, &text);
            for (needle, name) in [
                ("div", "tag"),
                ("class", "attribute"),
                ("\"a\"", "string"),
                ("String", "module"),
                ("upcase", "function"),
                ("\"é\"", "string"),
                ("if", "keyword"),
                ("true", "constant"),
                ("do", "keyword"),
                ("card", "function"),
                ("42", "number"),
                ("downcase", "function"),
                ("end %>", "keyword"),
                ("<!-- comment -->", "comment"),
                ("{String", "punctuation.bracket"),
                ("<%=", "punctuation.bracket"),
            ] {
                assert_eq!(
                    face_at(&text, &highlighted, needle),
                    face(&p, name).unwrap_or_default(),
                    "{file}: {needle}"
                );
            }
            assert_eq!(face_at(&text, &highlighted, "plain"), Face::default());
            if file == "a.md" {
                assert_eq!(
                    face_at(&text, &highlighted, ">           <.card"),
                    p["punctuation.special"]
                );
            }
        }
    }

    #[test]
    fn heex_sigils_keep_delimiters_and_separate_template_contexts() {
        let p = crate::settings::Settings::default().theme.syntax;
        for sigil in ["~H", "~s", "~h"] {
            let text = format!("{sigil}|<div>plain</div>|");
            let highlighted = faces("a.ex", &text);
            let sigil_face = if sigil == "~s" {
                "string"
            } else {
                "string.special"
            };
            assert_eq!(face_at(&text, &highlighted, "|"), p[sigil_face]);
            assert_eq!(
                face_at(&text, &highlighted, "div"),
                p[if sigil == "~H" { "tag" } else { sigil_face }]
            );
        }
        let text = "~H|<%= \"unclosed %>|\n~H|<span><%= String.upcase(\"ok\") %></span>|";
        let highlighted = faces("a.ex", text);
        assert_eq!(face_at(text, &highlighted, "span"), p["tag"]);
        assert_eq!(face_at(text, &highlighted, "String"), p["module"]);
        assert_eq!(face_at(text, &highlighted, "upcase"), p["function"]);
        assert_eq!(face_at(text, &highlighted, "\"ok\""), p["string"]);
    }

    #[test]
    fn heex_visible_ranges_keep_expression_context_and_current_palette() {
        let text =
            "~H\"\"\"\n<div><%= if true do %>\n<%= \"é\ncontinued\" %>\n<% end %></div>\n\"\"\"";
        let rope = Rope::from_str(text);
        let syntax = Syntax::for_file(Path::new("a.ex"), &rope).unwrap();
        for (needle, name) in [("continued", "string"), ("end", "keyword")] {
            let start = text[..text.find(needle).unwrap()].chars().count();
            for color in [1, 2] {
                let p = palette(&[(name, color)]);
                let ranges = if needle.len() == 3 {
                    vec![start..start + 3]
                } else {
                    vec![start..start + 3, start + 4..start + needle.len()]
                };
                let expected: Vec<_> = ranges.iter().cloned().map(|r| (r, fg(color))).collect();
                assert_eq!(syntax.highlights(&rope, &ranges, &p), expected);
            }
        }
    }

    #[test]
    fn heex_nested_edits_match_fresh_parses() {
        for (file, original) in [
            (
                "/a.ex",
                "é = ~H|<div>{String.upcase(\"é\")}</div>|\n~H|<p><%= 42 %></p>|",
            ),
            (
                "/a.heex",
                "<div>{String.upcase(\"é\")}</div>\n<p><%= 42 %></p>",
            ),
            (
                "/a.md",
                "> ```elixir\n> é = ~H|<div>{String.upcase(\"é\")}</div>|\n> ```",
            ),
        ] {
            let path = Path::new(file);
            let mut buffers = crate::buffer::Buffers::default();
            let id = buffers.create_for_file(path, original);
            let b = buffers.get_mut(id).unwrap();
            let p = crate::settings::Settings::default().theme.syntax;
            let check = |b: &mut crate::buffer::Buffer| {
                b.reparse();
                let fresh = Syntax::for_file(path, b.text()).unwrap();
                assert_eq!(
                    b.highlights(&[0..b.len_chars()], &p),
                    fresh.highlights(b.text(), &[0..b.len_chars()], &p),
                    "{file}: {}",
                    b.text()
                );
            };
            check(b);
            for (from, to) in [
                ("é", "😀\n"),
                ("upcase", "downcase"),
                ("(\"é\")", "(42)"),
                ("{String", "String"),
                ("~H", "~s"),
                ("<div>", "<%= if true do %><div>"),
                ("</div>", "</div><% end %>"),
                ("|<", "|\n<"),
            ] {
                let text = b.text().to_string();
                let Some(byte) = text.find(from) else {
                    continue;
                };
                let start = text[..byte].chars().count();
                b.undo_boundary(0);
                b.delete(start..start + from.chars().count()).unwrap();
                b.insert(start, to).unwrap();
                b.undo_boundary(0);
                check(b);
                b.undo();
                check(b);
                b.redo();
                check(b);
                b.undo();
                check(b);
            }
            b.delete(0..b.len_chars()).unwrap();
            check(b);
            b.insert(0, original).unwrap();
            check(b);
        }
    }

    fn local_faces(file: &str, text: &str, name: &str) -> Vec<Option<u32>> {
        let rope = Rope::from_str(text);
        let syntax = Syntax::for_file(Path::new(file), &rope).unwrap();
        let p = palette(&[
            ("variable.parameter", 1),
            ("variable", 2),
            ("variable.builtin", 3),
            ("function", 4),
            ("function.builtin", 5),
        ]);
        let runs = syntax.highlights(&rope, &[0..rope.len_chars()], &p);
        text.match_indices(name)
            .map(|(byte, _)| {
                let at = rope.byte_to_char(byte);
                runs.iter()
                    .find(|(r, _)| r.contains(&at))
                    .and_then(|(_, f)| f.fg)
            })
            .collect()
    }

    #[test]
    fn rust_parameters_and_shadowed_locals_keep_their_definition_faces() {
        let text = "fn f(value: i32) { value; { let value = value; value; } value; let value = value; value; } fn g() { value; }";
        assert_eq!(
            local_faces("a.rs", text, "value"),
            [
                Some(1),
                Some(1),
                Some(2),
                Some(1),
                Some(2),
                Some(1),
                Some(2),
                Some(1),
                Some(2),
                None
            ]
        );
        let text = "fn f(value: i32) { let f = || value; let g = |value| value; value; fn nested() { value; } }";
        assert_eq!(
            local_faces("a.rs", text, "value"),
            [Some(1), Some(1), Some(1), Some(1), Some(1), None]
        );
    }

    #[test]
    fn typescript_parameters_and_javascript_builtins_resolve_locally() {
        for ext in ["ts", "tsx"] {
            let text = "function f(console: number) { console; { let console = 1; console; } console; } console;";
            assert_eq!(
                local_faces(&format!("a.{ext}"), text, "console"),
                [Some(1), Some(1), Some(2), Some(2), Some(1), Some(3)]
            );
        }
        let text = "console; function f(console) { console; } console; { let require = 1; require(); } require();";
        assert_eq!(
            local_faces("a.js", text, "console"),
            [Some(3), Some(2), Some(2), Some(3)]
        );
        assert_eq!(
            local_faces("a.js", text, "require"),
            [Some(2), Some(2), Some(5)]
        );
    }

    #[test]
    fn offscreen_local_definitions_use_the_current_palette_and_partial_ranges() {
        let text = "// é\nfn f(value: i32) {\n value;\n value;\n}";
        let rope = Rope::from_str(text);
        let syntax = Syntax::for_file(Path::new("a.rs"), &rope).unwrap();
        let start = rope.byte_to_char(text.rfind("value").unwrap()) + 1;
        for p in [
            palette(&[("variable.parameter", 1)]),
            palette(&[("variable", 2)]),
        ] {
            assert_eq!(
                syntax.highlights(&rope, &[start..start + 3], &p),
                [(start..start + 3, p.values().next().copied().unwrap())]
            );
        }
    }

    #[test]
    fn markdown_fences_have_separate_local_bindings() {
        let text = "```rust\nfn f(value: i32) { value; }\n```\n\n```rust\nfn g() { value; }\n```";
        assert_eq!(local_faces("a.md", text, "value"), [Some(1), Some(1), None]);
    }

    #[test]
    fn local_bindings_follow_unicode_edits_undo_and_redo() {
        for (file, text) in [
            ("/a.rs", "fn f(été: i32) { été; }"),
            ("/a.md", "```rust\nfn f(été: i32) { été; }\n```"),
        ] {
            let mut buffers = crate::buffer::Buffers::default();
            let id = buffers.create_for_file(Path::new(file), text);
            let b = buffers.get_mut(id).unwrap();
            let p = palette(&[("variable.parameter", 1)]);
            let reference = text[..text.rfind("été").unwrap()].chars().count();
            let check = |b: &mut crate::buffer::Buffer, start, expected| {
                b.reparse();
                let mut faces = [Face::default(); 3];
                for (range, face) in b.highlights(&[start..start + 3], &p) {
                    faces[range.start - start..range.end - start].fill(face);
                }
                assert_eq!(faces, [expected; 3]);
            };
            check(b, reference, fg(1));
            let definition = text[..text.find("été").unwrap()].chars().count();
            b.undo_boundary(0);
            b.delete(definition..definition + 3).unwrap();
            b.insert(definition, "étéx").unwrap();
            b.undo_boundary(0);
            check(b, reference + 1, Face::default());
            b.undo();
            check(b, reference, fg(1));
            b.redo();
            check(b, reference + 1, Face::default());
        }
    }

    #[test]
    fn edited_local_faces_match_fresh_parses_and_keep_snapshots_isolated() {
        for (file, source, binding) in [
            (
                "/a.rs",
                "fn f(value: i32) { value; { let value = value; value; } value; }\nfn g(other: i32) { other; }\n",
                "value",
            ),
            (
                "/a.js",
                "let console = 1; function f(value) { console; value; { let value = value; value; } }\nfunction g(other) { other; }\n",
                "console",
            ),
            (
                "/a.ts",
                "let console = 1; function f(value: number) { console; value; { let value = value; value; } }\nfunction g(other: number) { other; }\n",
                "console",
            ),
            (
                "/a.tsx",
                "let console = 1; function f(value: number) { console; return <div>{value}</div>; }\nfunction g(other: number) { return <b>{other}</b>; }\n",
                "console",
            ),
            (
                "/a.md",
                "```rust\nfn f(value: i32) { value; { let value = value; value; } value; }\n```\n```js\nlet console = 1; function f() { console; }\n```\n",
                "value",
            ),
        ] {
            let p = palette(&[
                ("variable.parameter", 1),
                ("variable", 2),
                ("variable.builtin", 3),
                ("function", 4),
            ]);
            let mut buffers = crate::buffer::Buffers::default();
            let id = buffers.create_for_file(Path::new(file), source);
            let b = buffers.get_mut(id).unwrap();
            let original = b.text().clone();
            let snapshot = b.syntax_snapshot().unwrap();
            let original_runs = snapshot.highlights(&original, &[0..original.len_chars()], &p);
            let compare = |b: &mut crate::buffer::Buffer| {
                b.reparse();
                let text = b.text();
                let fresh = Syntax::for_file(Path::new(file), text).unwrap();
                assert_eq!(
                    b.highlights(&[0..text.len_chars()], &p),
                    fresh.highlights(text, &[0..text.len_chars()], &p),
                    "{file}: {text}"
                );
                assert_eq!(
                    snapshot.highlights(&original, &[0..original.len_chars()], &p),
                    original_runs
                );
            };
            compare(b);
            let at = source[..source.find(binding).unwrap()].chars().count();
            b.undo_boundary(0);
            b.delete(at..at + binding.chars().count()).unwrap();
            b.insert(at, &"z".repeat(binding.chars().count())).unwrap();
            b.undo_boundary(0);
            compare(b);
            b.insert(0, " \n").unwrap();
            b.undo_boundary(0);
            compare(b);
            b.undo();
            compare(b);
            b.undo();
            compare(b);
            b.redo();
            compare(b);
            b.set_text(source);
            compare(b);
            if file.ends_with("md") {
                b.delete(3..7).unwrap();
                b.insert(3, "ts").unwrap();
                compare(b);
            }
        }
    }

    #[test]
    fn independent_scopes_keep_their_analysis_after_an_edit() {
        let source: String = (0..200)
            .map(|i| format!("fn f{i}(value: i32) {{ value; }}\n"))
            .collect();
        let mut rope = Rope::from_str(&source);
        let mut syntax = Syntax::for_file(Path::new("a.rs"), &rope).unwrap();
        let p = palette(&[("variable.parameter", 1)]);
        syntax.highlights(&rope, &[0..rope.len_chars()], &p);
        let before = syntax.locals.borrow().rebuilt;
        let at = rope.line_to_char(100) + 8;
        let start = position(&rope, at);
        rope.insert(at, " ");
        syntax.edit(start, start, position(&rope, at + 1));
        syntax.reparse(&rope);
        let runs = syntax.highlights(&rope, &[0..rope.len_chars()], &p);
        let fresh = Syntax::for_file(Path::new("a.rs"), &rope).unwrap();
        assert_eq!(runs, fresh.highlights(&rope, &[0..rope.len_chars()], &p));
        assert!(
            syntax.locals.borrow().rebuilt - before < 10,
            "before={before} after={}",
            syntax.locals.borrow().rebuilt
        );
    }

    #[test]
    #[ignore = "release diagnostic for the 10k/100k independent-function benchmark"]
    fn scope_reuse_diagnostic() {
        use std::time::Instant;
        for lines in [10_000, 100_000] {
            let source: String = (0..lines)
                .map(|i| {
                    let open = if i % 100 == 0 {
                        format!("mod group_{} {{ ", i / 100)
                    } else {
                        String::new()
                    };
                    let close = if i % 100 == 99 { "}" } else { "" };
                    format!("{open}fn item_{i}() -> usize {{ let café = {i}; café + 1 }}{close}\n")
                })
                .collect();
            let mut rope = Rope::from_str(&source);
            let mut syntax = Syntax::for_file(Path::new("a.rs"), &rope).unwrap();
            let p = palette(&[("variable", 1)]);
            let start = rope.line_to_char(lines / 2);
            let range = start..rope.line_to_char(lines / 2 + 50);
            syntax.highlights(&rope, std::slice::from_ref(&range), &p);
            let before = syntax.locals.borrow().rebuilt;
            let at = position(&rope, start);
            rope.insert(start, " ");
            syntax.edit(at, at, position(&rope, start + 1));
            let reparse = Instant::now();
            syntax.reparse(&rope);
            let reparse = reparse.elapsed();
            let first = Instant::now();
            let ranges = [range.start + 1..range.end + 1];
            let runs = syntax.highlights(&rope, &ranges, &p);
            let first = first.elapsed();
            let cached = Instant::now();
            assert_eq!(syntax.highlights(&rope, &ranges, &p), runs);
            let cached = cached.elapsed();
            let rebuilt = syntax.locals.borrow().rebuilt - before;
            println!(
                "{lines}: reparse={reparse:?} first={first:?} cached={cached:?} rebuilt={rebuilt} initial={before}"
            );
            assert!(rebuilt < 10);
        }
    }

    #[test]
    fn markdown_inline_faces_keep_markup_and_heading_context() {
        let text = "# é *one **two** three* `code` [docs](https://x.dev)\n";
        let faces = faces("a.md", text);
        let p = crate::settings::Settings::default().theme.syntax;
        assert_eq!(
            face_at(text, &faces, "one"),
            p["text.emphasis"].over(p["text.title"])
        );
        assert_eq!(
            face_at(text, &faces, "two"),
            p["text.strong"].over(p["text.emphasis"].over(p["text.title"]))
        );
        assert_eq!(
            face_at(text, &faces, "*"),
            p["text.emphasis"].over(p["text.title"])
        );
        assert_eq!(
            face_at(text, &faces, "`code`"),
            p["text.literal"].over(p["text.title"])
        );
        assert_eq!(
            face_at(text, &faces, "docs"),
            p["text.reference"].over(p["text.title"])
        );
        assert_eq!(
            face_at(text, &faces, "https"),
            p["text.uri"].over(p["text.title"])
        );
    }

    #[test]
    fn markdown_fences_use_each_languages_faces() {
        for (language, file, code) in [
            ("rust", "a.rs", "fn main() { let s = \"é\"; }\n"),
            (
                "elixir",
                "a.ex",
                "defmodule Foo do\n  def run, do: :ok\nend\n",
            ),
            ("js", "a.js", "const f = (x) => x + 1;\n"),
            ("ts", "a.ts", "const x: number = 1;\n"),
            ("yaml", "a.yaml", "a: true\n"),
            ("toml", "a.toml", "[package]\nname = \"é\"\n"),
            ("typescript", "a.ts", "const x: number = 1;\n"),
            ("javascript", "a.js", "const f = (x) => x + 1;\n"),
            ("tsx", "a.tsx", "const a = <div x={1} />;\n"),
            ("rs", "a.rs", "fn main() { let s = \"é\"; }\n"),
            ("yml", "a.yaml", "a: true\n"),
        ] {
            let prefix = format!("é\n\n```{language} extra\n");
            let text = format!("{prefix}{code}```\n");
            let highlighted = faces("a.md", &text);
            let start = prefix.chars().count();
            assert_eq!(
                &highlighted[start..start + code.chars().count()],
                faces(file, code),
                "{language}"
            );
            let literal = crate::settings::Settings::default().theme.syntax["text.literal"];
            assert_eq!(face_at(&text, &highlighted, "```"), literal);
            assert_eq!(highlighted[highlighted.len() - 2], literal);
        }
    }

    #[test]
    fn editing_markdown_leaves_the_locals_cache_alone() {
        let mut rope = Rope::from_str("# a\n\n*b* and `c`\n");
        let mut syntax = Syntax::for_file(Path::new("a.md"), &rope).unwrap();
        let start = position(&rope, 4);
        rope.insert(4, "x");
        syntax.edit(start, start, position(&rope, 5));
        assert!(syntax.locals.borrow().edited.is_empty());
        let inline = &syntax.injections[0];
        assert!(inline.locals.borrow().edited.is_empty());
    }

    #[test]
    fn markdown_unknown_unlabeled_and_empty_fences() {
        let literal = crate::settings::Settings::default().theme.syntax["text.literal"];
        for label in ["unknown", "", "rusty"] {
            let text = format!("```{label}\nfn main() {{}} *plain*\n```\n");
            assert_eq!(faces("a.md", &text), vec![literal; text.chars().count()]);
        }
        let text = "```rust\n```\n\n*after*\n";
        assert!(face_at(text, &faces("a.md", text), "after").italic);
    }

    #[test]
    fn markdown_continuations_tables_and_list_fences() {
        let text = "> *é\n> continued*\n\n| Header |\n| --- |\n| **cell** |\n\n- ```rust\n  fn main() {}\n  ```\n\n> ```rust\n> let s = \"é\n> continued\";\n> ```\n";
        let highlighted = faces("a.md", text);
        let p = crate::settings::Settings::default().theme.syntax;
        assert_eq!(
            face_at(text, &highlighted, "continued*"),
            p["text.emphasis"]
        );
        assert_eq!(
            face_at(text, &highlighted, "> continued*"),
            p["punctuation.special"]
        );
        assert_eq!(face_at(text, &highlighted, "cell"), p["text.strong"]);
        assert_eq!(face_at(text, &highlighted, "fn"), p["keyword"]);
        assert_eq!(face_at(text, &highlighted, "continued\""), p["string"]);
        assert_eq!(
            face_at(text, &highlighted, "> continued\""),
            p["punctuation.special"]
        );
    }

    #[test]
    fn markdown_visible_ranges_keep_injected_string_context() {
        let text = "```rust\nlet s = \"é\ncontinued\";\n```\n";
        let rope = Rope::from_str(text);
        let syntax = Syntax::for_file(Path::new("a.md"), &rope).unwrap();
        let start = text[..text.find("continued").unwrap()].chars().count();
        let p = crate::settings::Settings::default().theme.syntax;
        assert_eq!(
            syntax.highlights(&rope, &[start..start + 3, start + 4..start + 7], &p),
            [
                (start..start + 3, p["string"]),
                (start + 4..start + 7, p["string"]),
            ]
        );
    }

    #[test]
    fn markdown_edits_match_fresh_parses() {
        let mut buffers = crate::buffer::Buffers::default();
        let path = Path::new("/a.md");
        let id = buffers.create_for_file(path, "é *one*\n\n```rust\nfn main() {}\n```\n");
        let b = buffers.get_mut(id).unwrap();
        let p = crate::settings::Settings::default().theme.syntax;
        let check = |b: &mut crate::buffer::Buffer| {
            b.reparse();
            let fresh = Syntax::for_file(path, b.text()).unwrap();
            assert_eq!(
                b.highlights(&[0..b.len_chars()], &p),
                fresh.highlights(b.text(), &[0..b.len_chars()], &p),
                "{}",
                b.text()
            );
        };
        check(b);
        for (from, to) in [
            ("é", "😀\n\n"),
            ("one", "two **bold**"),
            ("fn main() {}", "fn main() { let s = \"é\"; }"),
            ("rust", "unknown"),
            ("unknown", "elixir"),
            ("fn main() { let s = \"é\"; }", "defmodule Foo do end"),
            ("```elixir", "elixir"),
            ("elixir", "~~~js"),
            ("~~~js", "```rust"),
        ] {
            let text = b.text().to_string();
            let start = text[..text.find(from).unwrap()].chars().count();
            b.undo_boundary(0);
            b.delete(start..start + from.chars().count()).unwrap();
            b.insert(start, to).unwrap();
            b.undo_boundary(0);
            check(b);
            b.undo();
            check(b);
            b.redo();
            check(b);
        }
        b.delete(0..b.len_chars()).unwrap();
        check(b);
        b.insert(0, "```ts\nconst x: number = 1;\n```\n\n*new*\n")
            .unwrap();
        check(b);
    }

    #[test]
    fn toml_keys_and_values() {
        let p = palette(&[
            ("type", 1),
            ("property", 2),
            ("string", 3),
            ("boolean", 4),
            ("operator", 5),
        ]);
        assert_eq!(
            runs("a.toml", "[package]\nname = \"a\"\nx.y = true\n", &p),
            [
                ("package".into(), 1),
                // The bundled query captures the whole pair, so its spaces take the key's colour.
                ("name ".into(), 2),
                ("=".into(), 5),
                (" ".into(), 2),
                ("\"a\"".into(), 3),
                ("x".into(), 2),
                ("y".into(), 2),
                ("=".into(), 5),
                ("true".into(), 4),
            ]
        );
    }

    #[test]
    fn bundled_toml_files_parse_cleanly() {
        for text in [crate::settings::BUNDLED, include_str!("../Cargo.toml")] {
            let syntax = Syntax::for_file(Path::new("a.toml"), &Rope::from_str(text)).unwrap();
            assert!(!syntax.tree.root_node().has_error());
        }
    }

    #[test]
    fn jsx_tags_in_tsx_and_js() {
        let p = palette(&[("tag", 5)]);
        assert_eq!(runs("a.tsx", "const a = <div />;", &p), [("div".into(), 5)]);
        assert_eq!(runs("a.js", "const a = <div />;", &p), [("div".into(), 5)]);
    }

    #[test]
    fn prefix_fallback_and_inner_nodes_win() {
        let p = palette(&[("function", 6), ("string", 4), ("comment", 7)]);
        assert_eq!(face(&p, "function.method"), Some(fg(6)));
        assert_eq!(face(&p, "keyword"), None);
        assert_eq!(
            runs("a.js", "o.f(`a${g()}b`) /* c */", &p),
            [
                ("f".into(), 6),
                ("`a${".into(), 4),
                ("g".into(), 6),
                ("()}b`".into(), 4),
                ("/* c */".into(), 7),
            ]
        );
    }

    #[test]
    fn only_the_given_range_is_coloured() {
        let rope = Rope::from_str("let a;\nlet b;\nlet c;");
        let syntax = Syntax::for_file(Path::new("a.js"), &rope).unwrap();
        let p = palette(&[("keyword", 1)]);
        assert_eq!(syntax.highlights(&rope, &[7..14], &p), [(7..10, fg(1))]);
    }

    #[test]
    fn each_range_keeps_the_context_before_it() {
        let rope = Rope::from_str("let s = \"abcdef\"; let t;");
        let syntax = Syntax::for_file(Path::new("a.js"), &rope).unwrap();
        let p = palette(&[("keyword", 1), ("string", 4)]);
        // Inside a string opened before the range; the `let` past the ranges is not coloured.
        let runs = syntax.highlights(&rope, &[11..13, 15..17], &p);
        assert_eq!(runs, [(11..13, fg(4)), (15..16, fg(4))]);
    }

    #[test]
    fn highlights_are_reused_until_an_edit_or_another_palette() {
        let mut rope = Rope::from_str("let a;");
        let mut syntax = Syntax::for_file(Path::new("a.js"), &rope).unwrap();
        let p = palette(&[("keyword", 1)]);
        assert_eq!(syntax.highlights(&rope, &[0..6], &p), [(0..3, fg(1))]);
        // A tree swapped without `edit` isn't queried: the cached runs come back.
        rope = Rope::from_str("a; let b;");
        syntax.tree = parse(&mut syntax.parser, &rope, None);
        assert_eq!(syntax.highlights(&rope, &[0..6], &p), [(0..3, fg(1))]);
        assert_eq!(
            syntax.highlights(&rope, &[0..6], &palette(&[("keyword", 2)])),
            [(3..6, fg(2))]
        );
        let start = position(&rope, 0);
        rope.insert(0, "// ");
        syntax.edit(start, start, position(&rope, 3));
        syntax.reparse(&rope);
        let p = palette(&[("keyword", 1), ("comment", 7)]);
        assert_eq!(syntax.highlights(&rope, &[0..9], &p), [(0..9, fg(7))]);
        syntax.edit(start, start, start);
        assert_eq!(syntax.cache.borrow().as_ref(), None, "an edit drops them");
    }

    /// Rust text a little over the parse cut.
    fn large() -> String {
        let line = "fn f(value: i32) -> &'static str { let s = \"x\"; value; s }\n";
        line.repeat(PARSE_CUT / line.len() + 1)
    }

    /// Its parse result, as `Parse::run` answers it.
    fn run(parse: Parse, id: BufferId) -> Parse {
        let Msg::Parsed { parse, .. } = parse.run(id) else {
            unreachable!("a parse answers with Parsed")
        };
        parse
    }

    #[test]
    fn a_parse_of_an_edited_tree_matches_a_fresh_parse() {
        let mut buffers = crate::buffer::Buffers::default();
        let id = buffers.create_for_file(Path::new("/a.rs"), &large());
        let b = buffers.get_mut(id).unwrap();
        if let Some(parse) = b.ask_parse() {
            b.parsed(run(parse, id));
        }
        b.insert(0, "// ").unwrap();
        let parse = b
            .ask_parse()
            .expect("an edit over the cut asks for a parse");
        b.parsed(run(parse, id));
        let p = palette(&[("keyword", 1), ("string", 4), ("comment", 7)]);
        let all = [0..b.len_chars()];
        let mut fresh = Syntax::for_file(Path::new("/a.rs"), b.text()).unwrap();
        fresh.stale = true;
        fresh.reparse(b.text());
        assert_eq!(b.highlights(&all, &p), fresh.highlights(b.text(), &all, &p));
        assert_eq!(b.highlights(&[0..3], &p), [(0..3, fg(7))]);
    }

    /// A fresh parse of `text`, as a visit of a small file makes.
    fn fresh(path: &str, text: &Rope) -> Syntax {
        let mut syntax = Syntax::for_file(Path::new(path), text).unwrap();
        syntax.stale = true;
        syntax.reparse(text);
        syntax
    }

    /// The text and foreground of each span in the window's first `rows` lines.
    fn colors(h: &mut Harness, rows: usize) -> Vec<(String, Option<u32>)> {
        (h.display(rows).lines.into_iter())
            .flat_map(|l| l.spans)
            .map(|s| (s.text, s.face.fg))
            .collect()
    }

    /// A harness visiting `a.rs`, over the cut, with its first parse delivered.
    fn visiting_large() -> (Harness, BufferId) {
        let mut h = Harness::new(&[("a.rs", &large()), ("b.rs", "fn f() {}\n")]);
        h.open("a.rs").send(Msg::Tick).parse();
        assert!(h.parses.is_empty());
        let id = h.core.buffers.find("a.rs").unwrap();
        (h, id)
    }

    #[test]
    fn an_edit_burst_over_the_cut_asks_for_one_parse_and_one_under_it_for_none() {
        let (mut h, id) = visiting_large();
        h.keys("x");
        assert!(h.text().starts_with("xfn f("));
        assert_eq!(h.parses.iter().map(|(b, _)| *b).collect::<Vec<_>>(), [id]);
        h.keys("y z");
        assert_eq!(
            h.parses.len(),
            1,
            "edits during a parse ask for no second one"
        );
        h.parses.clear();
        h.open("b.rs").keys("/ / SPC");
        assert!(h.parses.is_empty());
        let comment = h.core.settings().theme.syntax["comment"].fg;
        assert_eq!(colors(&mut h, 1), [("// fn f() {}".into(), comment)]);
    }

    #[test]
    fn colours_move_with_a_line_inserted_above_while_a_parse_is_outstanding() {
        let (mut h, _) = visiting_large();
        let before = colors(&mut h, 2);
        let keyword = h.core.settings().theme.syntax["keyword"].fg;
        assert!(before.contains(&("fn".into(), keyword)));
        h.keys("RET");
        assert_eq!(h.parses.len(), 1);
        assert!(colors(&mut h, 3).ends_with(&before));
    }

    #[test]
    fn a_late_parse_is_moved_asks_again_and_settles_to_a_fresh_parse() {
        let (mut h, id) = visiting_large();
        h.keys("C-e").send(Msg::Insert {
            text: " //x".into(),
            replace: None,
        });
        let held = std::mem::take(&mut h.parses);
        h.keys("y z");
        h.parses = held;
        h.parse();
        let comment = h.core.settings().theme.syntax["comment"].fg;
        let first = colors(&mut h, 1);
        // The result's comment, moved: tree-sitter grows a node over an insert at its end.
        assert_eq!(first.last(), Some(&("//xyz".into(), comment)));
        assert_eq!(h.parses.len(), 1, "a late result asks for one more parse");
        h.parse();
        assert!(h.parses.is_empty(), "a current result asks for none");
        let p = h.core.settings().theme.syntax.clone();
        let b = h.core.buffers.get(id).unwrap();
        let all = [0..b.len_chars()];
        let fresh = fresh("/a.rs", b.text());
        assert_eq!(b.highlights(&all, &p), fresh.highlights(b.text(), &all, &p));
    }

    #[test]
    fn a_parse_for_a_killed_buffer_changes_nothing() {
        let (mut h, id) = visiting_large();
        h.keys("x");
        let (_, parse) = h.parses.pop().unwrap();
        h.core.kill_buffer(id);
        h.send(Msg::Tick);
        let text = h.text();
        assert!(h.core.handle(h.now, parse.run(id)).is_empty());
        assert_eq!(h.text(), text);
        assert!(h.core.buffers.get(id).is_none());
    }

    #[test]
    fn a_large_file_opens_uncoloured_and_is_coloured_when_its_parse_arrives() {
        let mut h = Harness::new(&[("a.rs", &large())]);
        h.open("a.rs").send(Msg::Tick);
        let keyword = h.core.settings().theme.syntax["keyword"].fg;
        assert!(h.text().starts_with("fn f("));
        assert!(colors(&mut h, 2).iter().all(|(_, fg)| fg.is_none()));
        assert_eq!(h.parses.len(), 1);
        h.parse();
        assert!(h.parses.is_empty());
        assert!(colors(&mut h, 2).contains(&("fn".into(), keyword)));
    }

    proptest::proptest! {
        /// The same edits to a small buffer, parsed on each frame, and to the same text after a
        /// large prefix, parsed by `Parse` results arriving at random points, colour the shared
        /// text as a fresh parse of each buffer does. The two are not compared with each other:
        /// tree-sitter recovers from broken text differently after a prefix, even fresh.
        #[test]
        fn parses_off_the_core_colour_as_parses_on_it(
            edits in proptest::collection::vec(
                (proptest::bool::ANY, 0..80usize, 0..4usize, "[a-z é;{}\"\n]{0,3}", proptest::bool::ANY),
                0..20,
            ),
        ) {
            let shared = "const A: u32 = 1;\nfn f(value: i32) { let s = \"é\"; value; }\n";
            let pad = large();
            let mut buffers = crate::buffer::Buffers::default();
            let small = buffers.create_for_file(Path::new("/a.rs"), shared);
            let padded = buffers.create_for_file(Path::new("/b.rs"), &(pad.clone() + shared));
            let off = pad.chars().count();
            let mut held = None;
            for (insert, at, len, text, deliver) in edits {
                let n = buffers.get(small).unwrap().len_chars();
                let at = at % (n + 1);
                let range = at..(at + len).min(n);
                for (id, by) in [(small, 0), (padded, off)] {
                    let b = buffers.get_mut(id).unwrap();
                    if insert {
                        b.insert(at + by, &text).unwrap();
                    } else {
                        b.delete(range.start + by..range.end + by).unwrap();
                    }
                }
                buffers.get_mut(small).unwrap().reparse();
                let b = buffers.get_mut(padded).unwrap();
                if deliver && let Some(parse) = held.take() {
                    b.parsed(run(parse, padded));
                }
                held = held.or_else(|| b.ask_parse());
            }
            let b = buffers.get_mut(padded).unwrap();
            while let Some(parse) = held.take().or_else(|| b.ask_parse()) {
                b.parsed(run(parse, padded));
            }
            let p = crate::settings::Settings::default().theme.syntax;
            let n = buffers.get(small).unwrap().len_chars();
            for (id, by) in [(small, 0), (padded, off)] {
                let b = buffers.get(id).unwrap();
                let shared = [by..by + n];
                let fresh = fresh("/a.rs", b.text()).highlights(b.text(), &shared, &p);
                proptest::prop_assert_eq!(b.highlights(&shared, &p), fresh);
            }
        }
    }

    #[test]
    fn edits_reparse_incrementally() {
        let mut rope = Rope::from_str("let a = 1;");
        let mut syntax = Syntax::for_file(Path::new("a.js"), &rope).unwrap();
        let start = position(&rope, 0);
        rope.insert(0, "// ");
        syntax.edit(start, start, position(&rope, 3));
        syntax.reparse(&rope);
        let p = palette(&[("keyword", 1), ("comment", 7)]);
        let all = 0..rope.len_chars();
        assert_eq!(syntax.highlights(&rope, &[all], &p), [(0..13, fg(7))]);
    }

    #[test]
    fn buffer_edits_after_multibyte_text_keep_the_tree_in_step() {
        let mut buffers = crate::buffer::Buffers::default();
        let id = buffers.create_for_file(Path::new("/a.js"), "'é'\nx;");
        let b = buffers.get_mut(id).unwrap();
        b.insert(4, "let ").unwrap();
        b.delete(0..4).unwrap();
        b.reparse();
        let p = palette(&[("keyword", 1), ("string", 4)]);
        assert_eq!(b.text().to_string(), "let x;");
        assert_eq!(b.highlights(&[0..6], &p), [(0..3, fg(1))]);
        b.undo();
        b.reparse();
        assert_eq!(b.highlights(&[0..b.len_chars()], &p), [(0..3, fg(4))]);
    }
}
