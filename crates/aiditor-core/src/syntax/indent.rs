//! How a line is indented by its place in the syntax tree, by its language's rules.

use ropey::Rope;
use tree_sitter::Node;

use super::Syntax;
use crate::settings::Indent;

pub(super) mod elixir;
pub(super) mod heex;

/// How a language's lines are indented. A line's *container* is the smallest node holding both
/// the line and the token before it, so it starts on an earlier line; the line's *node* is the
/// container's child it starts with.
pub(super) struct Rules {
    /// The first match wins. A line none matches goes one level past its container's line.
    pub(super) table: &'static [Rule],
    /// What a line ends with to put the next one a level deeper, and what ends that.
    pub(super) openers: &'static [&'static str],
    pub(super) closers: &'static [&'static str],
    /// What a line ends with, short of a bracket, when the next goes a level deeper. Only read
    /// where the tree doesn't say.
    pub(super) awaits: &'static [&'static str],
    /// What a line ends with when nothing goes on from it: the next is level with its start.
    pub(super) ends: &'static [&'static str],
    /// Kinds that end with their last item, so that end isn't theirs, and what starts the line
    /// after one, level with it.
    pub(super) lists: &'static [(&'static str, &'static str)],
    /// The kinds of string literals, whose lines are left as they are.
    pub(super) strings: &'static [&'static str],
    /// Containers with no expressions in the tree, where `continues` tells a continuation.
    pub(super) flat: &'static [&'static str],
    pub(super) continues: &'static [&'static str],
    /// Blocks whose place is that of the node they end, which may start lines above.
    pub(super) blocks: &'static [&'static str],
    /// What starts a comment line indented as the code after it.
    pub(super) comment: Option<&'static str>,
    /// Asked before the table, for what depends on more than a container and a node.
    pub(super) first: Option<fn(&Line) -> Option<Indentation>>,
}

pub(super) struct Rule {
    /// Kinds; empty matches any.
    containers: &'static [&'static str],
    nodes: &'static [&'static str],
    anchor: Anchor,
    levels: isize,
}

/// The line a rule counts its levels from.
#[derive(Clone, Copy)]
enum Anchor {
    /// The one the container starts on.
    Container,
    /// The one the container starts on, but with no levels added when its first child, a method
    /// chain's receiver, has several lines, and then the one that child ends on when that is a
    /// closing bracket's or the chain's.
    Receiver,
    /// The column the container's first item starts at. For arguments in parentheses, and
    /// keywords after other arguments, one level past the container.
    First,
    /// The column a chain of the container's operator starts at.
    Chain,
}

const fn rule(
    containers: &'static [&'static str],
    nodes: &'static [&'static str],
    anchor: Anchor,
    levels: isize,
) -> Rule {
    Rule {
        containers,
        nodes,
        anchor,
        levels,
    }
}

pub(super) static RUST: Rules = Rules {
    table: &[
        rule(&["source_file"], &[], Anchor::Container, 0),
        // A block that is a statement or a value of its own, not the body of what holds it.
        rule(
            &["block", "arguments", "array_expression", "tuple_expression"],
            &["block"],
            Anchor::Container,
            1,
        ),
        rule(
            &[],
            &[
                "block",
                "match_block",
                "declaration_list",
                "field_declaration_list",
                "enum_variant_list",
                "field_initializer_list",
                "where_clause",
                "else_clause",
                "else",
            ],
            Anchor::Container,
            0,
        ),
        // After an attribute.
        rule(
            &["match_arm"],
            &["attribute_item", "match_pattern"],
            Anchor::Container,
            0,
        ),
        rule(
            &["field_initializer", "shorthand_field_initializer"],
            &["attribute_item", "field_identifier", "identifier"],
            Anchor::Container,
            0,
        ),
        rule(&["or_pattern"], &["|"], Anchor::Container, 0),
        rule(&["bounded_type"], &["+"], Anchor::Container, 0),
        rule(&["closure_parameters"], &["|"], Anchor::Container, 0),
        rule(
            &["type_parameters", "type_arguments"],
            &[">"],
            Anchor::Container,
            0,
        ),
        rule(
            &["field_expression", "await_expression"],
            &[],
            Anchor::Receiver,
            1,
        ),
    ],
    openers: &["{", "(", "["],
    closers: &["}", ")", "]"],
    awaits: &["=", "=>", "where"],
    ends: &[";", ","],
    lists: &[("where_clause", "{")],
    strings: &["string_literal", "raw_string_literal"],
    flat: &["token_tree"],
    continues: &[
        ".", "&&", "||", "==", "!=", "<=", ">=", "+ ", "- ", "* ", "/ ", "% ", "| ", "^ ", "< ",
        "> ", "?",
    ],
    blocks: &[],
    comment: None,
    first: None,
};

/// A line's indentation.
#[derive(Debug, PartialEq)]
pub(crate) enum Indentation {
    /// The language has no rules.
    Unruled,
    /// The line starts inside a string, where whitespace is content.
    Keep,
    To(String),
}

/// The whitespace `line` starts with.
pub(crate) fn leading(text: &Rope, line: usize) -> String {
    (text.line(line).chars())
        .take_while(|c| matches!(c, ' ' | '\t'))
        .collect()
}

/// The last non-blank char before `at`.
pub(crate) fn last_shown(text: &Rope, at: usize) -> Option<usize> {
    let back = (text.chars_at(at).reversed()).position(|c| !c.is_whitespace())?;
    Some(at - back - 1)
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `words` holds what `text` starts with, a word being neither the start of a longer one
/// nor a keyword's key.
fn starts(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        (text.strip_prefix(w)).is_some_and(|rest| {
            !w.starts_with(word) || !rest.starts_with(|c| word(c) || matches!(c, ':' | '?' | '!'))
        })
    })
}

fn matches(kinds: &[&str], kind: &str) -> bool {
    kinds.is_empty() || kinds.contains(&kind)
}

/// A line to indent, and the code around it.
pub(super) struct Line<'a> {
    text: &'a Rope,
    rules: &'static Rules,
    indent: &'a Indent,
    root: Node<'a>,
    /// What a line in nothing else of an injected region is level with.
    base: String,
    /// The char the line's text starts from: its start, or point when a newline goes in there.
    at: usize,
    /// The byte its first non-blank char is at.
    start: usize,
    /// Its text from there.
    rest: String,
    /// The line of the last non-blank char before it.
    above: usize,
    /// The char and node of the last token before it that isn't in a comment.
    last: usize,
    token: Node<'a>,
}

impl<'a> Line<'a> {
    /// `line`'s indentation, moved by `levels`.
    fn to(&self, line: usize, levels: isize) -> String {
        // A string's later lines start with its content, so its first stands for them.
        let mut line = line;
        while let Some(string) = {
            let byte = self.text.line_to_byte(line);
            let at = self.root.descendant_for_byte_range(byte, byte);
            std::iter::successors(at, Node::parent)
                .take_while(|n| n.kind() != "interpolation")
                .find(|n| self.rules.strings.contains(&n.kind()) && n.start_byte() < byte)
        } {
            line = string.start_position().row;
        }
        self.moved(leading(self.text, line), levels)
    }

    fn moved(&self, mut to: String, levels: isize) -> String {
        let unit = match self.indent.tabs {
            true => "\t".into(),
            false => " ".repeat(self.indent.width.get()),
        };
        match levels {
            -1 if to.ends_with('\t') => _ = to.pop(),
            -1 => {
                let spaces = to.len() - to.trim_end_matches(' ').len();
                to.truncate(to.len() - spaces.min(self.indent.width.get()));
            }
            _ => to.extend(std::iter::repeat_n(unit, levels.unsigned_abs())),
        }
        to
    }

    /// The whitespace that reaches the column `node` starts at.
    fn column(&self, node: Node) -> String {
        let row = node.start_position().row;
        let before = (self.text).byte_slice(self.text.line_to_byte(row)..node.start_byte());
        let mut to = leading(self.text, row);
        let more = before.len_chars().saturating_sub(to.len());
        to.extend(std::iter::repeat_n(' ', more));
        to
    }

    /// The indentation what `node` holds counts its levels from: that of the line it starts on,
    /// or the column of the arguments it is in when those have no parentheses.
    fn place(&self, mut node: Node<'a>) -> String {
        while let Some(parent) = node.parent() {
            if !self.rules.blocks.contains(&node.kind()) {
                if parent.start_position().row != node.start_position().row {
                    break;
                }
                if bare(parent) && !hangs(node) {
                    return self.column(parent);
                }
            }
            node = parent;
        }
        self.to(node.start_position().row, 0)
    }

    fn closes(&self) -> bool {
        starts(&self.rest, self.rules.closers)
    }

    /// Whether the code before the line ends with one of `words`.
    fn ended(&self, words: &[&str]) -> bool {
        words.iter().any(|w| {
            let Some(from) = (self.last + 1).checked_sub(w.chars().count()) else {
                return false;
            };
            // A word, not the end of a longer one, an atom or a field.
            let longer = |c| word(c) || matches!(c, ':' | '.' | '@' | '&');
            let longer = w.starts_with(word) && from > 0 && longer(self.text.char(from - 1));
            self.text.slice(from..=self.last) == **w && !longer
        })
    }

    /// A line of text with its own layout: moved in to `base` when short of it, and a new one
    /// level with the text above, which starts after `row`.
    fn loose(&self, base: String, row: usize) -> Indentation {
        let line = self.text.char_to_line(self.at);
        let own = leading(self.text, line).len();
        let new = self.rest.is_empty() || self.at != self.text.line_to_char(line);
        if !new && own >= base.len() {
            return Indentation::Keep;
        }
        let above = leading(self.text, self.above);
        Indentation::To(match self.above > row && above.len() > base.len() {
            true => above,
            false => base,
        })
    }
}

/// Whether `node` is the arguments of an Elixir call without parentheses.
fn bare(node: Node) -> bool {
    node.kind() == "arguments" && node.child(0).is_some_and(|n| n.kind() != "(")
}

/// Whether one of those arguments stays with its call's line and not in their column: keywords
/// after others, and a last one with a closer of its own.
fn hangs(node: Node) -> bool {
    let clause = |n: Node| n.parent().is_some_and(|n| n.kind() == "stab_clause");
    if node.next_sibling().is_some() || node.parent().is_some_and(clause) {
        return false;
    }
    match node.kind() {
        // Those after a `with`'s or `for`'s generator, or a `when` on its own line, don't.
        "keywords" => {
            node.prev_sibling().is_some()
                && !node.parent().into_iter().flat_map(children).any(|n| {
                    let operator = n.child(1).filter(|_| n.kind() == "binary_operator");
                    operator.is_some_and(|o| match o.kind() {
                        "<-" => true,
                        "when" => o.start_position().row > n.start_position().row,
                        _ => false,
                    })
                })
        }
        "list" | "map" | "tuple" | "bitstring" | "anonymous_function" | "dot" => true,
        _ => elixir::quote(node).is_some(),
    }
}

fn children<'a>(node: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    // A cursor, as finding a child by its index walks those before it.
    let nodes: Vec<_> = node.children(&mut node.walk()).collect();
    nodes.into_iter()
}

fn unfinished(node: Node) -> bool {
    children(node).last().is_some_and(|n| n.is_missing())
}

/// `node`'s children before `end`, with an `ERROR`'s in its place.
fn before<'a>(node: Node<'a>, end: usize, nodes: &mut Vec<Node<'a>>) {
    for child in children(node).take_while(|n| n.start_byte() < end) {
        match child.is_error() {
            true => before(child, end, nodes),
            false if child.is_missing() => {}
            false => nodes.push(child),
        }
    }
}

impl Syntax {
    /// The indentation of a line starting with what follows `at` on its line, from the text
    /// before it. The tree may be stale, so brackets are read from the text.
    pub(crate) fn indentation(&self, text: &Rope, at: usize, indent: &Indent) -> Indentation {
        let Some(rules) = self.grammar.indent else {
            return Indentation::Unruled;
        };
        let rest = text.slice(at..).line(0).to_string();
        let shown = rest.trim_start().to_string();
        let skipped = match shown.is_empty() {
            true => 0,
            false => rest.len() - shown.len(),
        };
        let Some(last) = last_shown(text, at) else {
            return Indentation::To(String::new());
        };
        let mut line = Line {
            text,
            rules,
            indent,
            root: self.tree.root_node(),
            base: String::new(),
            at,
            start: text.char_to_byte(at) + skipped,
            rest: shown,
            above: text.char_to_line(last),
            last,
            token: self.tree.root_node(),
        };
        // The innermost region that holds both the line and the text before it.
        let (byte, mut injections) = (text.char_to_byte(last), &self.injections);
        while let Some((region, rules)) = injections.iter().find_map(|i| {
            let held = |r: &tree_sitter::Range| {
                let ends = line.start < r.end_byte || r.end_byte == text.len_bytes();
                r.start_byte <= byte && ends
            };
            let rules = i.grammar.indent?;
            i.ranges.iter().any(held).then_some((i, rules))
        }) {
            let host = line.root.descendant_for_byte_range(byte, byte);
            let mut hosts = std::iter::successors(host, Node::parent);
            if hosts.any(|n| heex::raw(n, byte, text).is_some()) {
                break;
            }
            if let Some(string) = host.filter(|n| n.kind() == "quoted_content") {
                line.base = line.place(string);
            }
            (line.root, line.rules, injections) =
                (region.tree.root_node(), rules, &region.children);
        }
        line.skip_comments();
        line.indentation()
    }
}

impl<'a> Line<'a> {
    /// Takes the text of the code after a comment line, unless that closes what the comment is in.
    fn skip_comments(&mut self) {
        let Some(comment) = self.rules.comment else {
            return;
        };
        let node = (self.root).descendant_for_byte_range(self.start, self.start);
        if !self.rest.starts_with(comment) || !node.is_some_and(|n| n.kind() == "comment") {
            return;
        }
        let rows = self.text.byte_to_line(self.start) + 1..self.text.len_lines();
        let mut lines = rows.map(|row| (row, self.text.line(row).to_string()));
        let code =
            lines.find(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with(comment));
        if let Some((row, code)) = code
            && !starts(code.trim_start(), self.rules.closers)
        {
            self.start = self.text.line_to_byte(row) + code.len() - code.trim_start().len();
            self.rest = code.trim_start().to_string();
        }
    }

    fn indentation(mut self) -> Indentation {
        let (text, root, rules, start) = (self.text, self.root, self.rules, self.start);
        self.token = loop {
            let byte = text.char_to_byte(self.last);
            let node = (root.descendant_for_byte_range(byte, byte + 1)).unwrap_or(root);
            let comment = std::iter::successors(Some(node), Node::parent)
                .find(|n| n.kind().contains("comment"));
            let Some(comment) = comment else { break node };
            if comment.end_byte() > start {
                return Indentation::To(match self.rest.starts_with('*') {
                    true => leading(text, comment.start_position().row) + " ",
                    false => self.to(self.above, 0),
                });
            }
            let Some(before) = last_shown(text, text.byte_to_char(comment.start_byte())) else {
                return Indentation::To(String::new());
            };
            self.last = before;
        };
        if let Some(indentation) = rules.first.and_then(|first| first(&self)) {
            return indentation;
        }
        // Its container; `broken` when what ends before the line didn't parse.
        let (mut container, mut broken) = (self.token, false);
        // Where the statement or item before the line starts.
        let mut whole = (self.token.prev_sibling())
            .unwrap_or(self.token)
            .start_position()
            .row;
        while container.end_byte() <= start || container.child_count() == 0 {
            broken |= container.is_error() || unfinished(container);
            let row = container.start_position().row;
            match rules
                .lists
                .iter()
                .find(|(kind, _)| *kind == container.kind())
            {
                Some((_, after)) if self.rest.starts_with(after) => {
                    return Indentation::To(self.to(row, 0));
                }
                None if !broken && container.child_count() > 0 => whole = row,
                _ => {}
            }
            let Some(parent) = container.parent() else {
                // An empty tree stands in for one never parsed.
                broken |= container.child_count() == 0;
                break;
            };
            container = parent;
        }
        if rules.strings.contains(&container.kind()) {
            return Indentation::Keep;
        }
        Indentation::To(self.by_rules(container, broken, whole))
    }

    fn by_rules(&self, container: Node<'a>, broken: bool, whole: usize) -> String {
        let (text, rules, rest) = (self.text, self.rules, self.rest.as_str());
        let closes = self.closes();
        // An arrow's body is closed by what holds the arrow.
        if self.ended(rules.openers) && !(closes && self.ended(&["->"])) {
            let row = text.char_to_line(self.last);
            // A tree never parsed has no node there.
            let place = match self.token.start_position().row == row {
                true => self.place(self.token),
                false => self.to(row, 0),
            };
            return self.moved(place, isize::from(!closes));
        }
        if broken || container.is_error() {
            if self.ended(rules.awaits) {
                return self.to(text.char_to_line(self.last), 1);
            }
            let line = if self.ended(rules.ends) {
                whole
            } else {
                self.above
            };
            return self.to(line, -isize::from(closes));
        }
        if closes {
            return self.place(container);
        }
        if rules.flat.contains(&container.kind()) {
            let line = text.line(self.above).to_string();
            let line = line.trim();
            let continues = |s: &str| starts(s, rules.continues) && !s.starts_with("..");
            if continues(rest) {
                // A chain goes on from a chain, or a receiver's last line, but not an operator.
                let chained = match rest.starts_with('.') {
                    true => line.starts_with('.') || starts(line, rules.closers),
                    false => continues(line),
                };
                return self.to(self.above, isize::from(!chained));
            }
            if self.ended(rules.awaits) {
                return self.to(self.above, 1);
            }
        }
        let node =
            (container.first_child_for_byte(self.start)).filter(|n| n.start_byte() == self.start);
        let kind = node.map_or("", |n| n.kind());
        let rule = (rules.table.iter())
            .find(|r| matches(r.containers, container.kind()) && matches(r.nodes, kind));
        let (anchor, levels) = rule.map_or((Anchor::Container, 1), |r| (r.anchor, r.levels));
        match anchor {
            Anchor::Container => self.moved(self.place(container), levels),
            Anchor::Receiver => {
                let row = container.start_position().row;
                let end = container.child(0).map_or(row, |n| n.end_position().row);
                if end == row {
                    return self.to(row, levels);
                }
                let line = text.line(end).to_string();
                let line = line.trim_start();
                let own = line.starts_with('.') || starts(line, rules.closers);
                self.to(if own { end } else { row }, 0)
            }
            Anchor::First
                if container.kind() == "arguments"
                    && (!bare(container)
                        || node.is_some_and(|n| n.kind() == "keywords" && hangs(n))) =>
            {
                self.moved(self.place(container), 1)
            }
            Anchor::First => self.column(container.named_child(0).unwrap_or(container)),
            Anchor::Chain => {
                let operator = |n: Node<'a>| n.child(1).map(|n| n.kind());
                let chain = std::iter::successors(Some(container), Node::parent).take_while(|n| {
                    n.kind() == container.kind() && operator(*n) == operator(container)
                });
                self.moved(self.column(chain.last().unwrap_or(container)), levels)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Msg;
    use crate::harness::Harness;
    use crate::syntax::PARSE_CUT;

    /// A rustfmt-formatted file with every layout the rules name.
    const SAMPLE: &str = include_str!("../../fixtures/indent.rs");

    /// `source` with the indentation of every line outside its string literal removed.
    fn stripped(source: &str) -> String {
        let mut string = false;
        let lines = source.split_inclusive('\n').map(|line| {
            let kept = if string {
                line
            } else {
                line.trim_start_matches([' ', '\t'])
            };
            string ^= line.matches('"').count() % 2 == 1;
            kept
        });
        lines.collect()
    }

    fn visiting(text: &str, settings: &str) -> Harness {
        let mut h = Harness::new(&[("a.rs", text), ("settings.toml", settings)]);
        h.open("a.rs").keys("C-x C-r");
        h
    }

    /// Types `keys` where `‸` stands in `before`, in a file named `name`.
    pub(super) fn typed(name: &str, before: &str, keys: &str) -> String {
        let (start, end) = before.split_once('‸').expect("a place to type");
        let mut h = Harness::new(&[(name, &format!("{start}{end}"))]);
        h.open(name);
        if !start.is_empty() {
            h.keys(&format!("C-u {} C-f", start.chars().count()));
        }
        h.keys(keys).text()
    }

    /// Checks that `TAB` restores `sample`, a file named `name`, stripped of indentation, and
    /// leaves it alone as it is.
    pub(super) fn restores(name: &str, sample: &str) {
        let lines = sample
            .split_inclusive('\n')
            .map(|l| l.trim_start_matches(' '));
        let stripped: String = lines.collect();
        assert!(stripped != sample, "stripped");
        for text in [stripped.as_str(), sample] {
            let mut h = Harness::new(&[(name, text)]);
            h.open(name);
            assert_eq!(tab_each_line(&mut h), sample);
        }
    }

    /// The text once `TAB` ran on each line, top to bottom. A blank one has nothing to restore.
    fn tab_each_line(h: &mut Harness) -> String {
        h.keys("M-<");
        for _ in 0..h.core.current().len_lines() {
            let (line, _) = h.core.current().line_col(h.point()).unwrap();
            if h.core.current().text().line(line).len_chars() > 1 {
                h.keys("TAB");
            }
            h.keys("C-a C-n");
        }
        h.text()
    }

    #[test]
    fn tab_restores_a_rustfmt_formatted_file() {
        let text = stripped(SAMPLE);
        assert!(!text.contains("\n    fn"), "stripped");
        assert_eq!(tab_each_line(&mut visiting(&text, "")), SAMPLE);
        let mut h = visiting(SAMPLE, "");
        assert_eq!(tab_each_line(&mut h), SAMPLE);
        assert!(!h.core.current().modified(), "nothing to change");
    }

    #[test]
    fn levels_follow_the_settings() {
        for (settings, body) in [("indent_tabs = true", "\t"), ("indent_width = 2", "  ")] {
            let settings = format!("[languages.rust]\n{settings}");
            let mut h = visiting("fn f() {\nif a {\nx();\n}\n}\n", &settings);
            let twice = body.repeat(2);
            assert_eq!(
                tab_each_line(&mut h),
                format!("fn f() {{\n{body}if a {{\n{twice}x();\n{body}}}\n}}\n")
            );
        }
    }

    #[test]
    fn half_typed_code_indents_from_the_previous_line() {
        for (before, keys, expected) in [
            (
                "",
                "fn SPC f() SPC { RET let SPC x SPC = SPC 1; RET } TAB",
                "fn f() {\n    let x = 1;\n}",
            ),
            (
                "impl A {\n",
                "TAB fn SPC f() SPC { RET x(); RET } TAB RET fn SPC g() SPC { RET } TAB",
                "impl A {\n    fn f() {\n        x();\n    }\n    fn g() {\n    }",
            ),
            (
                "fn f() {\n    x(",
                "RET a, RET ) TAB",
                "fn f() {\n    x(\n        a,\n    )",
            ),
            (
                "fn f() {\n    x(); // {",
                "RET y",
                "fn f() {\n    x(); // {\n    y",
            ),
            ("fn f() { // why", "RET y", "fn f() { // why\n    y"),
            (
                "fn f() {\n    let a =",
                "RET b; RET x RET .c(); TAB RET y",
                "fn f() {\n    let a =\n        b;\n    x\n        .c();\n    y",
            ),
            (
                "fn f() {\n    let s = \"a\nb\";",
                "RET x(\"c",
                "fn f() {\n    let s = \"a\nb\";\n    x(\"c",
            ),
            (
                "fn f() {\n    x(\"a\nb\", || {",
                "RET y",
                "fn f() {\n    x(\"a\nb\", || {\n        y",
            ),
            (
                "fn f() {\n    match a {\n        A =>",
                "RET b, RET B",
                "fn f() {\n    match a {\n        A =>\n            b,\n        B",
            ),
            (
                "fn f() {\n    let a = elsewhere",
                "RET y",
                "fn f() {\n    let a = elsewhere\n    y",
            ),
            (
                "fn f() {\n    g(\n        a\n            .b(),",
                "RET y",
                "fn f() {\n    g(\n        a\n            .b(),\n        y",
            ),
            (
                "fn f() {\n    let s = (\"a\nb\", \"c\nd\".x(|| {",
                "RET y",
                "fn f() {\n    let s = (\"a\nb\", \"c\nd\".x(|| {\n        y",
            ),
            (
                "fn f<T>()\nwhere",
                "RET T: SPC A, RET U: SPC B, RET { TAB RET x",
                "fn f<T>()\nwhere\n    T: A,\n    U: B,\n{\n    x",
            ),
        ] {
            let mut h = visiting(before, "");
            h.keys("M->").keys(keys);
            assert_eq!(h.text(), expected);
        }
    }

    #[test]
    fn strings_keep_their_lines_and_comments_follow_theirs() {
        let mut h = visiting("fn f() {\n    x(\"a b\");\n}\n", "");
        h.keys("C-n C-e <left> <left> <left> <left> <left> RET");
        assert_eq!(h.text(), "fn f() {\n    x(\"a\n b\");\n}\n");
        h.keys("TAB");
        assert_eq!(h.text(), "fn f() {\n    x(\"a\n b\");\n}\n");
        let mut h = visiting("    /* a\n* b\nc\n*/\n", "");
        h.keys("C-n TAB C-n TAB C-n TAB");
        assert_eq!(h.text(), "    /* a\n     * b\n     c\n     */\n");
    }

    #[test]
    fn a_large_file_indents_without_a_parse_on_the_core_thread() {
        let mut text = "fn f() {\n    x();\n}\n".repeat(4000);
        assert!(text.len() > PARSE_CUT);
        text.insert_str(0, "fn a() {\nx();\n}\n");
        let mut h = visiting(&text, "");
        h.send(Msg::Tick).parse();
        h.keys("C-n TAB C-e RET");
        assert!(h.text().starts_with("fn a() {\n    x();\n    \n}\n"));
        h.keys("C-n C-e RET");
        assert!(h.text().starts_with("fn a() {\n    x();\n    \n}\n\nfn f"));
        // The tree on the core thread is still the one that arrived, moved by the edits.
        assert_eq!(h.parses.len(), 1, "one asked of the service");
        assert!(!h.core.current_mut().reparse());
        h.keys("C-p C-p C-e if SPC a SPC { RET");
        assert!(
            h.text()
                .starts_with("fn a() {\n    x();\n    if a {\n        \n}\n")
        );
    }

    #[test]
    fn a_large_file_indents_before_its_first_parse() {
        for (name, line, inner) in [
            ("a.rs", "    if a {", "        "),
            ("a.ex", "  if a do", "    "),
            ("a.heex", "  <p>", "  "),
        ] {
            let text = format!("{line}\n{}", "x\n".repeat(PARSE_CUT));
            let mut h = Harness::new(&[(name, &text)]);
            h.open(name).keys("C-e RET");
            assert!(
                h.text().starts_with(&format!("{line}\n{inner}\n")),
                "{name}"
            );
        }
    }
}
