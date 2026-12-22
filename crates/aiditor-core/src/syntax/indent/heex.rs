//! HEEx's rules, for templates laid out as `mix format` does.

use ropey::Rope;
use tree_sitter::Node;

use super::{Indentation, Line, Rules, before, children, starts, unfinished};

pub(in crate::syntax) static RULES: Rules = Rules {
    table: &[],
    openers: &[],
    closers: &["</", "/>", ">", "}", "%>"],
    awaits: &[],
    ends: &[],
    lists: &[],
    strings: &["quoted_attribute_value"],
    flat: &[],
    continues: &[],
    blocks: &[],
    comment: None,
    first: Some(first),
};

/// Tags without an end tag.
const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

fn name(tag: Node, text: &Rope) -> Option<String> {
    let name = children(tag).find(|n| n.kind() == "tag_name")?;
    Some(text.byte_slice(name.byte_range()).to_string())
}

/// The name of the tag `node` is, when `byte` is in what it holds and that isn't HEEx.
pub(super) fn raw(node: Node, byte: usize, text: &Rope) -> Option<String> {
    let start = (node.child(0)).filter(|n| n.kind() == "start_tag" && n.end_byte() <= byte)?;
    name(start, text).filter(|n| raw_name(n))
}

fn raw_name(name: &str) -> bool {
    matches!(name, "pre" | "textarea" | "script" | "style")
}

#[derive(PartialEq)]
enum Open {
    Tag,
    /// A directive's `do` or `fn`.
    Block,
    /// A directive with an arrow in a block.
    Clause,
}

/// Works from the tags and directives before the line, as directives don't nest in the tree.
fn first(line: &Line) -> Option<Indentation> {
    if line.root.child_count() == 0 {
        return None;
    }
    let holders = std::iter::successors(Some(line.token), Node::parent).filter(|n| {
        let covers = n.end_byte() > line.start || n.parent().is_none();
        n.child_count() > 0 && (covers || unfinished(*n))
    });
    for node in holders.clone() {
        if let Some(tag) = raw(node, line.start, line.text) {
            return Some(content(line, &tag, node));
        }
    }
    for node in holders {
        match node.kind() {
            "quoted_attribute_value" => return Some(Indentation::Keep),
            "fragment" | "tag" | "component" | "slot" | "ERROR" => {
                if let Some(to) = held(line, node) {
                    return Some(to);
                }
            }
            _ => {
                let levels = isize::from(!line.closes());
                return Some(Indentation::To(line.moved(line.place(node), levels)));
            }
        }
    }
    Some(Indentation::To(line.base.clone()))
}

/// The indentation in `tag`, named `name`, whose content isn't HEEx.
fn content(line: &Line, name: &str, tag: Node) -> Indentation {
    let place = line.place(tag);
    match name {
        "pre" | "textarea" => Indentation::Keep,
        _ if line.rest.starts_with("</") => Indentation::To(place),
        _ => line.loose(line.moved(place, 1), tag.start_position().row),
    }
}

/// The indentation after the children of `node`, by the last one still open.
fn held(line: &Line, node: Node) -> Option<Indentation> {
    let mut nodes = Vec::new();
    before(node, line.start, &mut nodes);
    nodes.reverse();
    let mut open = Vec::new();
    while let Some(node) = nodes.pop() {
        match node.kind() {
            // An unclosed tag takes the end tag of the one around it.
            "tag"
                if (node.child(0).and_then(|n| name(n, line.text)))
                    .is_some_and(|n| VOID.contains(&n.as_str())) =>
            {
                let from = nodes.len();
                before(node, line.start, &mut nodes);
                nodes[from..].reverse();
            }
            "start_tag" if name(node, line.text).is_some_and(|n| VOID.contains(&n.as_str())) => {}
            "start_tag" | "start_component" | "start_slot" | "<" | "<:" | "{" => {
                open.push((Open::Tag, node));
            }
            "end_tag" | "end_component" | "end_slot" | "</" | "</:" | "/>" | "}" => {
                close(&mut open, Open::Tag);
            }
            "directive" => {
                let code = line.text.byte_slice(node.byte_range()).to_string();
                match node.child(1).map(|n| n.kind()) {
                    Some("ending_expression_value") => close(&mut open, Open::Block),
                    Some("partial_expression_value") if clause(&code) => {
                        open.pop_if(|(o, _)| *o == Open::Clause);
                        open.push((Open::Clause, node));
                    }
                    Some("partial_expression_value") => open.push((Open::Block, node)),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let raw = open
        .iter()
        .find_map(|(_, n)| Some((name(*n, line.text).filter(|n| raw_name(n))?, *n)));
    if let Some((tag, node)) = raw {
        return Some(content(line, &tag, node));
    }
    let rest = line.rest.trim_start_matches(['<', '%', '=']).trim_start();
    let directive = line.rest.starts_with("<%");
    let middle = directive && starts(rest, &["end", "else", "rescue", "catch", "after"]);
    if middle || directive && clause(&line.rest) {
        open.pop_if(|(o, _)| *o == Open::Clause);
    }
    if line.rest.starts_with("</") {
        while open.pop_if(|(o, _)| *o != Open::Tag).is_some() {}
    }
    let (_, node) = open.last()?;
    let levels = isize::from(!middle && !line.closes());
    Some(Indentation::To(line.moved(line.place(*node), levels)))
}

/// Drops the last `kind` and what was opened in it.
fn close(open: &mut Vec<(Open, Node)>, kind: Open) {
    if let Some(i) = open.iter().rposition(|(o, _)| *o == kind) {
        open.truncate(i);
    }
}

/// Whether a directive starts a clause, not an anonymous function.
fn clause(code: &str) -> bool {
    let code = code.split("%>").next().unwrap_or(code);
    code.trim_end().ends_with("->") && !code.contains("fn ")
}

#[cfg(test)]
mod tests {
    use crate::harness::Harness;
    use crate::syntax::indent::tests::{restores, typed};

    #[test]
    fn tab_restores_a_formatted_file() {
        restores("a.heex", include_str!("../../../fixtures/indent.heex"));
    }

    #[test]
    fn half_typed_code_indents_by_what_is_open() {
        for (before, keys, expected) in [
            (
                "<div>\n  <p class={[‸",
                "RET \"a\", RET \"b\" RET ]}> TAB RET x",
                "<div>\n  <p class={[\n    \"a\",\n    \"b\"\n  ]}>\n    x",
            ),
            (
                "<div>\n  <%= case a do %>‸",
                "RET <% SPC :a SPC -> SPC %> RET x RET <% SPC :b SPC -> SPC %> TAB RET <br> RET y RET <% SPC end SPC %> TAB RET </div> TAB",
                "<div>\n  <%= case a do %>\n    <% :a -> %>\n      x\n    <% :b -> %>\n      <br>\n      y\n  <% end %>\n</div>",
            ),
            (
                "<.t>‸",
                "RET <:c SPC :let={x}> RET {x} RET </:c> TAB RET </.t> TAB",
                "<.t>\n  <:c :let={x}>\n    {x}\n  </:c>\n</.t>",
            ),
            ("<pre>‸</pre>", "RET a RET b", "<pre>\na\nb</pre>"),
            (
                "<script>‸\n</script>",
                "RET a SPC { RET SPC SPC b RET c",
                "<script>\n  a {\n    b\n    c\n</script>",
            ),
            (
                "<div>\n  <p‸\n</div>",
                "RET a=\"b\" RET > TAB RET x RET </p> TAB",
                "<div>\n  <p\n    a=\"b\"\n  >\n    x\n  </p>\n</div>",
            ),
            (
                "<div>\n  <%= for a <- b do %>‸\n</div>",
                "RET <.c SPC /> RET <% SPC end SPC %> TAB RET x",
                "<div>\n  <%= for a <- b do %>\n    <.c />\n  <% end %>\n  x\n</div>",
            ),
            (
                "<p>\n  {‸\n</p>",
                "RET a RET } TAB RET <b> RET c",
                "<p>\n  {\n    a\n  }\n  <b>\n    c\n</p>",
            ),
        ] {
            assert_eq!(typed("a.heex", before, keys), expected, "{keys}");
        }
    }

    #[test]
    fn whitespace_that_is_content_is_kept() {
        for text in [
            "<p>\n  <pre>\n a\nb\n</pre>\n</p>",
            "<p>\n  <textarea>\n a\nb\n</textarea>\n</p>",
            "<p>\n  <pre>\n a\nb\n",
            "<p>\n  <textarea>\n a\nb\n",
            "<p>\n  <b c=\"\n a\nb\n\">\n",
        ] {
            let keys = "C-n C-n TAB C-n TAB";
            assert_eq!(typed("a.heex", &format!("‸{text}"), keys), text);
        }
        assert_eq!(typed("a.heex", "<p>\n  <pre>‸", "RET a"), "<p>\n  <pre>\na");
        assert_eq!(
            typed("a.heex", "<p>\n  <style>‸\n  </style>", "RET a SPC { RET"),
            "<p>\n  <style>\n    a {\n    \n  </style>"
        );
    }

    #[test]
    fn regions_take_the_width_of_the_buffers_language() {
        let settings = "[languages.elixir]\nindent_width = 4\n";
        let mut h = Harness::new(&[("a.ex", "~H\"\"\""), ("settings.toml", settings)]);
        h.open("a.ex").keys("C-x C-r M->");
        h.keys("RET <p> RET {a( RET b RET )} TAB");
        assert_eq!(h.text(), "~H\"\"\"\n<p>\n    {a(\n        b\n    )}");
    }
}
