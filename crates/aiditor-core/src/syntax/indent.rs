//! How a line is indented by its place in the syntax tree, by its language's rules.

use ropey::Rope;
use tree_sitter::Node;

use super::Syntax;
use crate::settings::Indent;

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

/// Whether `words` holds what `text` starts with.
fn starts(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.starts_with(w))
}

fn matches(kinds: &[&str], kind: &str) -> bool {
    kinds.is_empty() || kinds.contains(&kind)
}

impl Syntax {
    /// The indentation of a line starting with what follows `at` on its line, from the text
    /// before it. The tree may be stale, so brackets are read from the text.
    pub(crate) fn indentation(&self, text: &Rope, at: usize, indent: &Indent) -> Indentation {
        let Some(rules) = self.grammar.indent else {
            return Indentation::Unruled;
        };
        let line = text.slice(at..).line(0).to_string();
        let rest = line.trim_start();
        let skipped = match rest.is_empty() {
            true => 0,
            false => line.len() - rest.len(),
        };
        let start = text.char_to_byte(at) + skipped;
        let root = self.tree.root_node();
        let to = |line: usize, levels: isize| {
            // A string's later lines start with its content, so its first stands for them.
            let mut line = line;
            while let Some(string) = {
                let byte = text.line_to_byte(line);
                std::iter::successors(root.descendant_for_byte_range(byte, byte), Node::parent)
                    .find(|n| rules.strings.contains(&n.kind()) && n.start_byte() < byte)
            } {
                line = string.start_position().row;
            }
            let mut to = leading(text, line);
            let unit = match indent.tabs {
                true => "\t".into(),
                false => " ".repeat(indent.width.get()),
            };
            match levels {
                -1 if to.ends_with('\t') => _ = to.pop(),
                -1 => {
                    let spaces = to.len() - to.trim_end_matches(' ').len();
                    to.truncate(to.len() - spaces.min(indent.width.get()));
                }
                _ => to.extend(std::iter::repeat_n(unit, levels.unsigned_abs())),
            }
            Indentation::To(to)
        };
        let Some(above) = last_shown(text, at) else {
            return Indentation::To(String::new());
        };
        // The last token before the line that isn't in a comment.
        let mut last = above;
        let token = loop {
            let byte = text.char_to_byte(last);
            let node = (root.descendant_for_byte_range(byte, byte + 1)).unwrap_or(root);
            let comment = std::iter::successors(Some(node), Node::parent)
                .find(|n| n.kind().contains("comment"));
            let Some(comment) = comment else { break node };
            if comment.end_byte() > start {
                return match rest.starts_with('*') {
                    true => {
                        let column = leading(text, comment.start_position().row);
                        Indentation::To(column + " ")
                    }
                    false => to(text.char_to_line(above), 0),
                };
            }
            let Some(before) = last_shown(text, text.byte_to_char(comment.start_byte())) else {
                return Indentation::To(String::new());
            };
            last = before;
        };
        // Its container; `broken` when what ends before the line didn't parse.
        let (mut container, mut broken) = (token, false);
        // Where the statement or item before the line starts.
        let mut whole = (token.prev_sibling()).unwrap_or(token).start_position().row;
        while container.end_byte() <= start || container.child_count() == 0 {
            let end = (container.child_count().checked_sub(1)).and_then(|i| container.child(i));
            broken |= container.is_error() || end.is_some_and(|n| n.is_missing());
            let row = container.start_position().row;
            match rules
                .lists
                .iter()
                .find(|(kind, _)| *kind == container.kind())
            {
                Some((_, after)) if rest.starts_with(after) => return to(row, 0),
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
        let closes = starts(rest, rules.closers);
        let ended = |words: &[&str]| {
            words.iter().any(|w| {
                let Some(from) = (last + 1).checked_sub(w.chars().count()) else {
                    return false;
                };
                // A word, not the end of a longer one.
                let word = |c: char| c.is_alphanumeric() || c == '_';
                let longer = w.starts_with(word) && from > 0 && word(text.char(from - 1));
                text.slice(from..=last) == **w && !longer
            })
        };
        if ended(rules.openers) {
            return to(text.char_to_line(last), isize::from(!closes));
        }
        let above = text.char_to_line(above);
        if broken || container.is_error() {
            if ended(rules.awaits) {
                return to(text.char_to_line(last), 1);
            }
            let line = if ended(rules.ends) { whole } else { above };
            return to(line, -isize::from(closes));
        }
        let row = container.start_position().row;
        if closes {
            return to(row, 0);
        }
        if rules.flat.contains(&container.kind()) {
            let line = text.line(above).to_string();
            let line = line.trim();
            let continues = |s: &str| starts(s, rules.continues) && !s.starts_with("..");
            if continues(rest) {
                // A chain goes on from a chain, or a receiver's last line, but not an operator.
                let chained = match rest.starts_with('.') {
                    true => line.starts_with('.') || starts(line, rules.closers),
                    false => continues(line),
                };
                return to(above, isize::from(!chained));
            }
            if ended(rules.awaits) {
                return to(above, 1);
            }
        }
        let node = (container.first_child_for_byte(start))
            .filter(|n| n.start_byte() == start)
            .map_or("", |n| n.kind());
        let rule = (rules.table.iter())
            .find(|r| matches(r.containers, container.kind()) && matches(r.nodes, node));
        match rule.map_or((Anchor::Container, 1), |r| (r.anchor, r.levels)) {
            (Anchor::Container, levels) => to(row, levels),
            (Anchor::Receiver, levels) => {
                let end = container.child(0).map_or(row, |n| n.end_position().row);
                if end == row {
                    return to(row, levels);
                }
                let line = text.line(end).to_string();
                let line = line.trim_start();
                let own = line.starts_with('.') || starts(line, rules.closers);
                to(if own { end } else { row }, 0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Msg;
    use crate::harness::Harness;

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
        assert!(text.len() > crate::syntax::PARSE_CUT);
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
}
