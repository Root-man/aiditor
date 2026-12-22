//! Elixir's rules, for code laid out as `mix format` does.

use tree_sitter::Node;

use super::{Anchor, Indentation, Line, Rules, bare, before, children, rule, unfinished, word};

pub(in crate::syntax) static RULES: Rules = Rules {
    table: &[
        rule(&["source"], &[], Anchor::Container, 0),
        rule(&["binary_operator"], &["|>", "|", "when"], Anchor::Chain, 0),
        rule(&["binary_operator"], &[], Anchor::Chain, 1),
        rule(
            &["arguments", "keywords", "map_content", "tuple"],
            &[],
            Anchor::First,
            0,
        ),
    ],
    openers: &[
        "(", "[", "{", "<<", "do", "->", "fn", "else", "rescue", "catch", "after",
    ],
    closers: &[
        ")", "]", "}", ">>", "end", "else", "rescue", "catch", "after",
    ],
    awaits: &[],
    ends: &[],
    lists: &[],
    strings: &["string", "charlist", "sigil"],
    flat: &[],
    continues: &[],
    blocks: &[
        "->",
        "body",
        "do_block",
        "else_block",
        "rescue_block",
        "catch_block",
        "after_block",
    ],
    comment: Some("#"),
    first: Some(first),
};

const OPENERS: &[&str] = &["do", "fn", "(", "[", "{", "<<", "#{"];
const CLOSERS: &[&str] = &["end", ")", "]", "}", ">>"];
const QUOTES: &[&str] = &["\"\"\"", "'''"];

/// The delimiter of a string, charlist or sigil with its text on lines of its own.
pub(super) fn quote<'a>(node: Node<'a>) -> Option<&'a str> {
    let quote = children(node).find(|n| QUOTES.contains(&n.kind()))?;
    (RULES.strings.contains(&node.kind())).then(|| quote.kind())
}

/// Strings, blank lines after a pipeline or clause, and code that didn't parse.
fn first(line: &Line) -> Option<Indentation> {
    let mut node = line.token;
    // The text of a string not closed yet, or what opens it.
    let last = node
        .parent()
        .filter(|n| n.kind() == "interpolation" && node.kind() == "}");
    let last = last.unwrap_or(node);
    let text =
        matches!(last.kind(), "quoted_content" | "interpolation") || QUOTES.contains(&last.kind());
    if text && last.parent().is_some_and(|n| n.is_error() || unfinished(n)) {
        let quote = std::iter::successors(Some(last), Node::prev_sibling)
            .find(|n| QUOTES.contains(&n.kind()));
        let row = quote.unwrap_or(last).start_position().row;
        return Some(line.loose(line.to(row, 0), row));
    }
    loop {
        // An `end` taken for a name holds nothing.
        let covers = node.end_byte() > line.start && node.child_count() > 0 && !stray(line, node);
        if covers && let Some(quote) = quote(node) {
            let row = node.start_position().row;
            let place = line.place(node);
            return Some(match line.rest.starts_with(quote) {
                true => Indentation::To(place),
                false => line.loose(place, row),
            });
        }
        if node.is_error() || unfinished(node) {
            let holder = node.parent().filter(|_| node.is_error()).unwrap_or(node);
            if let Some(to) = unparsed(line, holder) {
                return Some(Indentation::To(to));
            }
        } else if covers {
            // What could be parsed of a block that isn't whole.
            let stab = node.parent().filter(|n| n.kind() == "stab_clause");
            let error = stab.unwrap_or(node).parent().filter(|n| n.is_error());
            if RULES.blocks.contains(&node.kind())
                && let Some(error) = error
            {
                return unparsed(line, error.parent().unwrap_or(error)).map(Indentation::To);
            }
            return added(line, node).map(Indentation::To);
        } else if line.rest.is_empty() {
            let operator = node.child(1).filter(|n| n.kind() == "|>");
            let row = operator.map_or(0, |n| n.start_position().row);
            let pipe = line.text.line(row).to_string();
            if operator.is_some() && pipe.trim_start().starts_with("|>") {
                return Some(Indentation::To(line.to(row, 0)));
            }
            if node.kind() == "stab_clause" && !node.parent().is_some_and(|n| n.is_error()) {
                return Some(Indentation::To(clause(line, node)));
            }
        }
        node = node.parent()?;
    }
}

/// The place of what follows in the body of `stab`, or of the next clause after one on one line.
fn clause(line: &Line, stab: Node) -> String {
    let arrow = children(stab).find(|n| n.kind() == "->");
    let body = children(stab).last().and_then(|n| n.named_child(0));
    let row = |n: Option<Node>| n.map(|n| n.start_position().row);
    line.moved(line.place(stab), isize::from(row(arrow) != row(body)))
}

/// The indentation of a blank line added in `node`, where the table knows only what is there.
fn added(line: &Line, node: Node) -> Option<String> {
    if !line.rest.is_empty() {
        return None;
    }
    match node.kind() {
        "body" => Some(clause(line, node.parent()?)),
        "binary_operator"
            if node
                .child(1)
                .is_some_and(|n| n.kind() == "|>" && n != line.token) =>
        {
            Some(line.to(line.above, 0))
        }
        "arguments" if bare(node) && line.token.kind() == "," => {
            let mut nodes = Vec::new();
            before(node, line.start, &mut nodes);
            Some(next(line, node.prev_sibling()?, &nodes, || {
                line.place(node)
            }))
        }
        _ => None,
    }
}

/// The place of what follows `arguments` and a comma: in their column, or a level past the call for
/// the first keywords, which a blank line likely gets.
fn next<'a>(
    line: &Line<'a>,
    name: Node,
    arguments: &[Node<'a>],
    place: impl Fn() -> String,
) -> String {
    let pair = (arguments.iter()).find(|n| matches!(n.kind(), "pair" | "keywords"));
    let name = line.text.byte_slice(name.byte_range()).to_string();
    let generators = matches!(name.as_str(), "with" | "for");
    let key = line
        .rest
        .trim_start_matches(|c| word(c) || matches!(c, '?' | '!'));
    let keywords = line.rest.is_empty()
        || line.rest.starts_with('#')
        || key.starts_with(':') && !key.starts_with("::");
    match pair.or(arguments.first().filter(|_| generators || !keywords)) {
        Some(first) => line.column(*first),
        None => line.moved(place(), 1),
    }
}

/// `node`'s children before the line, with those of what isn't whole in its place: an `ERROR`, a
/// block or clause the line is in, the clause of a `fn`, and an `end` taken for a name.
fn flat<'a>(line: &Line<'a>, node: Node<'a>, nodes: &mut Vec<Node<'a>>) {
    let mut found = Vec::new();
    before(node, line.start, &mut found);
    for node in found {
        let block = RULES.blocks.contains(&node.kind()) || node.kind() == "stab_clause";
        let open = block && node.end_byte() > line.start
            || node.kind() == "stab_clause" && nodes.last().is_some_and(|n| n.kind() == "fn");
        if node.child_count() > 0 && (open || stray(line, node)) {
            flat(line, node, nodes);
        } else if node.kind() != "comment" {
            nodes.push(node);
        }
    }
}

/// Whether `node` starts with an `end` that closes nothing, which parses as a name.
fn stray(line: &Line, node: Node) -> bool {
    let first = std::iter::successors(Some(node), |n| n.child(0)).last();
    first.is_some_and(|n| n.kind() == "identifier" && ends(line, n))
}

fn ends(line: &Line, node: Node) -> bool {
    node.kind() == "end"
        || node.kind() == "identifier" && line.text.byte_slice(node.byte_range()) == "end"
}

/// The indentation after the children of `node`, where the code didn't parse, by what they leave
/// open.
fn unparsed<'a>(line: &Line<'a>, node: Node<'a>) -> Option<String> {
    let mut nodes = Vec::new();
    flat(line, node, &mut nodes);
    let last = *nodes.last()?;
    let end = nodes.len() - 1;
    let text = |n: Node| line.text.byte_slice(n.byte_range()).to_string();
    let arrow = |n: Node| n.child_count() < 2 && text(n) == "->";
    let (mut open, mut arrows) = (Vec::new(), Vec::new());
    for (i, node) in nodes.iter().enumerate() {
        if !node.is_named() && OPENERS.contains(&node.kind()) {
            open.push(i);
        } else if ends(line, *node) || !node.is_named() && CLOSERS.contains(&node.kind()) {
            open.pop();
        } else if arrow(*node) {
            arrows.push((open.len(), i));
        }
    }
    // Neither what opens or closes something nor `else` and its like.
    let operator = |n: Node| {
        (!n.is_named() || n.kind() == "operator_identifier")
            && !arrow(n)
            && ![OPENERS, RULES.closers, &["%", "@"]]
                .concat()
                .contains(&n.kind())
    };
    // Where the statement or clause that holds a node starts, or a call in it after an operator.
    let statement = |end: usize| {
        let mut i = end;
        while i > 0 && !open.contains(&(i - 1)) && !arrow(nodes[i - 1]) {
            let row = nodes[i].start_position().row;
            let name = nodes[i].kind() == "identifier";
            let call = children(nodes[i]).any(bare)
                || name && i + 1 < end && !operator(nodes[i + 1]) && nodes[i + 1].kind() != "("
                || name && nodes[end].kind() == "do" && nodes[i - 1].kind() == "=";
            if call && operator(nodes[i - 1]) && nodes[i - 1].kind() != "," {
                break;
            }
            let goes_on = operator(nodes[i]) || operator(nodes[i - 1]);
            if row > nodes[i - 1].end_position().row && !goes_on {
                break;
            }
            i -= 1;
        }
        i
    };
    let row = |i: usize| nodes[i].start_position().row;
    // The first argument of the call without parentheses that starts at a node and goes on to
    // another, as its only one.
    let argument = |from: usize, to: usize| {
        let from = from + usize::from(nodes[from].kind() == "@");
        let held = nodes.get(from + 1..to).unwrap_or_default();
        let argument = match children(nodes[from]).find(|n| bare(*n)) {
            Some(arguments) => arguments.child(0).filter(|n| n.next_sibling().is_none()),
            None if nodes[from].kind() == "identifier" => held.first().copied(),
            None => None,
        };
        // A struct or map stays with the call's line.
        let own = !held.is_empty()
            && held
                .iter()
                .all(|n| matches!(n.kind(), "%" | "struct" | "alias"));
        let more = held.iter().any(|n| n.kind() == ",");
        argument.filter(|n| !operator(*n) && !more && (!own || held[0].kind() == "alias"))
    };
    // The place of what an opener or arrow holds.
    let place = |mut i: usize| {
        if arrow(nodes[i]) {
            let from = statement(i);
            // A clause on the line of its `fn` is in the place of that.
            match from
                .checked_sub(1)
                .filter(|f| nodes[*f].kind() == "fn" && row(*f) == row(i))
            {
                Some(function) => i = function,
                None => return line.to(row(from), 0),
            }
        }
        if nodes[i].parent().is_some_and(|n| !n.is_error()) {
            return line.place(nodes[i]);
        }
        if nodes[i].kind() == "do" {
            return line.to(row(statement(i)), 0);
        }
        while let Some(outer) =
            (open.iter()).rfind(|o| **o < i && row(**o) == row(i) && nodes[**o].kind() != "do")
        {
            i = *outer;
        }
        let from = statement(i);
        match argument(from, i).filter(|_| row(from) == row(i)) {
            Some(argument) => line.column(argument),
            None => line.to(row(i), 0),
        }
    };
    let opener = open.last().copied();
    if line.closes() {
        return opener.map(place);
    }
    let from = statement(end);
    if operator(last) && !opener.is_some_and(|i| !matches!(nodes[i].kind(), "do" | "fn")) {
        let start = || line.to(row(from), 0);
        if last.kind() != "," {
            let start = argument(from, end).map_or_else(start, |n| line.column(n));
            return Some(line.moved(start, 1));
        }
        // A call before what didn't parse, or the name and arguments of one in it.
        return Some(match nodes[from].child_by_field_name("target") {
            Some(name) => {
                let arguments = children(nodes[from]).find(|n| bare(*n));
                let arguments = arguments.map_or(Vec::new(), |n| children(n).collect());
                next(line, name, &arguments, start)
            }
            None => next(line, nodes[from], &nodes[from + 1..], start),
        });
    }
    let opener = opener?;
    if operator(last) && last.kind() != "," || line.rest.starts_with("|>") {
        return Some(line.to(line.above, isize::from(operator(last))));
    }
    let arrow = arrows.iter().rfind(|(depth, _)| *depth == open.len());
    let new = line.rest.contains("->") && !line.rest.contains("fn");
    Some(match arrow {
        Some((_, i)) if !new => line.moved(place(*i), 1),
        _ if last.kind() == "stab_clause" && !new => clause(line, last),
        _ => line.moved(place(opener), 1),
    })
}

#[cfg(test)]
mod tests {
    use crate::syntax::indent::tests::{restores, typed};

    #[test]
    fn tab_restores_a_formatted_file() {
        restores("a.ex", include_str!("../../../fixtures/indent.ex"));
    }

    #[test]
    fn half_typed_code_indents_by_what_is_open() {
        for (before, keys, expected) in [
            (
                "‸",
                "defmodule SPC M SPC do RET def SPC f SPC do RET x RET end TAB RET end TAB",
                "defmodule M do\n  def f do\n    x\n  end\nend",
            ),
            (
                "defmodule M do\n  def f do‸\n  end\nend",
                "RET if SPC a SPC do RET b RET else TAB RET c RET end TAB",
                "defmodule M do\n  def f do\n    if a do\n      b\n    else\n      c\n    end\n  end\nend",
            ),
            (
                "defmodule M do\n  def f do‸\n\n  def g do\n    y\n  end\nend",
                "RET x RET end TAB",
                "defmodule M do\n  def f do\n    x\n  end\n\n  def g do\n    y\n  end\nend",
            ),
            (
                "def f do\n  with {:ok, a} <- b,‸",
                "RET c SPC <- SPC d SPC do RET x",
                "def f do\n  with {:ok, a} <- b,\n       c <- d do\n    x",
            ),
            (
                "def f do\n  with {:ok, a} <- b,‸\nend",
                "RET c SPC <- SPC d SPC do RET x RET end TAB",
                "def f do\n  with {:ok, a} <- b,\n       c <- d do\n    x\n  end\nend",
            ),
            (
                "def f do\n  case x do‸",
                "RET :a SPC -> RET b RET c RET :b SPC -> TAB RET d RET end TAB",
                "def f do\n  case x do\n    :a ->\n      b\n      c\n    :b ->\n      d\n  end",
            ),
            (
                "def f do\n  case x do‸\nend",
                "RET :a SPC -> RET b RET c RET :b SPC -> TAB RET d RET end TAB",
                "def f do\n  case x do\n    :a ->\n      b\n      c\n    :b ->\n      d\n  end\nend",
            ),
            (
                "def f do\n  case x do\n    :a ->\n      b‸\n  end\nend",
                "RET c RET :b SPC -> TAB RET d",
                "def f do\n  case x do\n    :a ->\n      b\n      c\n    :b ->\n      d\n  end\nend",
            ),
            (
                "def f do\n  case x do\n    :a -> b‸\n  end\nend",
                "RET :b SPC -> SPC c RET d",
                "def f do\n  case x do\n    :a -> b\n    :b -> c\n    d\n  end\nend",
            ),
            (
                "def f do\n  x\n  |> a()‸\nend",
                "RET |> SPC b() RET |> SPC c()",
                "def f do\n  x\n  |> a()\n  |> b()\n  |> c()\nend",
            ),
            (
                "def f do\n  x\n  |> a()‸",
                "RET |> SPC b() RET |> SPC c()",
                "def f do\n  x\n  |> a()\n  |> b()\n  |> c()",
            ),
            (
                "def f do\n  y =\n    x\n    |> a()‸\n    |> c()\nend",
                "RET |> SPC b()",
                "def f do\n  y =\n    x\n    |> a()\n    |> b()\n    |> c()\nend",
            ),
            (
                "def f do\n  y =‸",
                "RET x RET |> TAB SPC a(fn SPC b SPC -> RET c RET end) TAB RET |> SPC d()",
                "def f do\n  y =\n    x\n    |> a(fn b ->\n      c\n    end)\n    |> d()",
            ),
            (
                "def f do\n  x‸\nend",
                "RET |> SPC a() TAB RET |> SPC case SPC do RET a SPC -> RET b RET end TAB",
                "def f do\n  x\n  |> a()\n  |> case do\n    a ->\n      b\n  end\nend",
            ),
            (
                "def f do\n  Enum.map(a, fn x ->‸",
                "RET x RET y RET end) TAB RET z",
                "def f do\n  Enum.map(a, fn x ->\n    x\n    y\n  end)\n  z",
            ),
            (
                "def f do\n  Enum.map(a, fn‸\nend",
                "RET {:a} SPC -> RET b RET {:c} SPC -> TAB RET d RET end) TAB",
                "def f do\n  Enum.map(a, fn\n    {:a} ->\n      b\n    {:c} ->\n      d\n  end)\nend",
            ),
            (
                "defmodule M do\n  use Foo,‸",
                "RET a: SPC 1, RET b: SPC 2 RET c",
                "defmodule M do\n  use Foo,\n    a: 1,\n    b: 2\n  c",
            ),
            (
                "defmodule M do\n  use Foo,‸\nend",
                "RET a: SPC 1, RET b: SPC 2 RET c",
                "defmodule M do\n  use Foo,\n    a: 1,\n    b: 2\n  c\nend",
            ),
            (
                "defmodule M do\n  defstruct a: 1,‸",
                "RET b: SPC %{ RET c: SPC 1 RET } TAB",
                "defmodule M do\n  defstruct a: 1,\n            b: %{\n              c: 1\n            }",
            ),
            (
                "defmodule M do\n  @doc \"\"\"‸",
                "RET a RET SPC SPC b RET \"\"\" TAB",
                "defmodule M do\n  @doc \"\"\"\n  a\n    b\n  \"\"\"",
            ),
            (
                "defmodule M do\n  @doc \"\"\"‸\n  \"\"\"\n  def f, do: 1\nend",
                "RET a RET SPC SPC b RET c",
                "defmodule M do\n  @doc \"\"\"\n  a\n    b\n    c\n  \"\"\"\n  def f, do: 1\nend",
            ),
            (
                "def f do\n  try do\n    a‸\nend",
                "RET rescue TAB RET e SPC -> RET b RET after TAB RET c RET end TAB",
                "def f do\n  try do\n    a\n  rescue\n    e ->\n      b\n  after\n    c\n  end\nend",
            ),
            (
                "def f do\n  try do\n    a‸",
                "RET rescue TAB RET e SPC -> RET b RET after TAB RET c RET end TAB",
                "def f do\n  try do\n    a\n  rescue\n    e ->\n      b\n  after\n    c\n  end",
            ),
            (
                "def f do\n  a = [‸",
                "RET 1, RET %{ RET a: SPC 1, RET b: SPC 2 RET }, TAB RET 3 RET ] TAB RET b",
                "def f do\n  a = [\n    1,\n    %{\n      a: 1,\n      b: 2\n    },\n    3\n  ]\n  b",
            ),
            ("def f(a),‸", "RET do: SPC 1", "def f(a),\n  do: 1"),
            (
                "def f do\n  a ||‸",
                "RET b RET c",
                "def f do\n  a ||\n    b\n  c",
            ),
            (
                "def f do\n  # if a do‸",
                "RET b",
                "def f do\n  # if a do\n  b",
            ),
            ("def f do\n  a(:do)‸", "RET b", "def f do\n  a(:do)\n  b"),
            (
                "def f do\n  a = \"x do‸\"\nend",
                "RET y",
                "def f do\n  a = \"x do\ny\"\nend",
            ),
            (
                "def f do\n  receive do\n    a when a > 1 ->‸\n  after\n    10 -> b\n  end\nend",
                "RET x RET y",
                "def f do\n  receive do\n    a when a > 1 ->\n      x\n      y\n  after\n    10 -> b\n  end\nend",
            ),
            (
                "def f do\n  if a do‸ # why",
                "C-e RET b",
                "def f do\n  if a do # why\n    b",
            ),
            (
                "def f do\n  assert foo(‸",
                "RET a RET ) TAB",
                "def f do\n  assert foo(\n           a\n         )",
            ),
            (
                "  def f(a)\n      when b do‸",
                "RET x RET end TAB",
                "  def f(a)\n      when b do\n    x\n  end",
            ),
            (
                "def r do\n  ~H\"\"\"‸",
                "RET <div> RET <p> RET a RET </p> TAB RET </div> TAB RET \"\"\" TAB RET end TAB",
                "def r do\n  ~H\"\"\"\n  <div>\n    <p>\n      a\n    </p>\n  </div>\n  \"\"\"\nend",
            ),
            (
                "def r do\n  ~H\"\"\"‸\n  \"\"\"\nend",
                "RET <div RET class=\"a\" RET > TAB RET <%= SPC if SPC a SPC do SPC %> RET b RET <% SPC else SPC %> TAB RET c RET <% SPC end SPC %> TAB RET </div> TAB",
                "def r do\n  ~H\"\"\"\n  <div\n    class=\"a\"\n  >\n    <%= if a do %>\n      b\n    <% else %>\n      c\n    <% end %>\n  </div>\n  \"\"\"\nend",
            ),
            (
                "def r do\n  ~H\"\"\"\n  <.a>‸\n  </.a>\n  \"\"\"\nend",
                "RET {for SPC a SPC <- SPC b, RET do: SPC c} TAB RET <:col SPC :let={x}> RET {x} RET </:col> TAB",
                "def r do\n  ~H\"\"\"\n  <.a>\n    {for a <- b,\n         do: c}\n    <:col :let={x}>\n      {x}\n    </:col>\n  </.a>\n  \"\"\"\nend",
            ),
            (
                "defmodule M do\n  @type t :: %{‸\nend",
                "RET a: SPC b RET } TAB RET x",
                "defmodule M do\n  @type t :: %{\n          a: b\n        }\n  x\nend",
            ),
            (
                "def f do\n  for a <- b,‸",
                "RET c SPC <- SPC d, RET do: SPC x",
                "def f do\n  for a <- b,\n      c <- d,\n      do: x",
            ),
            (
                "with a <- b,‸",
                "RET c SPC <- SPC d SPC do RET x",
                "with a <- b,\n     c <- d do\n  x",
            ),
            (
                "def f do\n  a(fn x ->\n    if x do‸\n  end)\nend",
                "RET y RET end TAB",
                "def f do\n  a(fn x ->\n    if x do\n      y\n    end\n  end)\nend",
            ),
            (
                "def f do\n  x = %{a: 1}\n\n  if x do‸\n\n  y\nend\n\ndef g do\n  case z do\n    1 -> 2\n  end\nend",
                "RET z RET end TAB",
                "def f do\n  x = %{a: 1}\n\n  if x do\n    z\n  end\n\n  y\nend\n\ndef g do\n  case z do\n    1 -> 2\n  end\nend",
            ),
            (
                "test \"a\", %{conn: conn} do‸",
                "RET b RET end TAB",
                "test \"a\", %{conn: conn} do\n  b\nend",
            ),
            (
                "assert capture_log(fn ->‸",
                "RET b RET end) TAB",
                "assert capture_log(fn ->\n         b\n       end)",
            ),
            (
                "def f do\n  a\nend‸",
                "RET RET def SPC g SPC do RET b",
                "def f do\n  a\nend\n\ndef g do\n  b",
            ),
            (
                "def f do\n  end_time = 1‸\nend",
                "RET end_date SPC = SPC 2 TAB",
                "def f do\n  end_time = 1\n  end_date = 2\nend",
            ),
            (
                "def f do\n  g(a,‸\nend",
                "RET b RET ) TAB",
                "def f do\n  g(a,\n    b\n  )\nend",
            ),
            (
                "assert foo(‸",
                "RET a RET ) TAB",
                "assert foo(\n         a\n       )",
            ),
            (
                "def f do\n  case x do\n    a -> b\n    c ->‸",
                "RET d RET end TAB",
                "def f do\n  case x do\n    a -> b\n    c ->\n      d\n  end",
            ),
            (
                "def f do\n  cond do\n    a ->\n      if b do‸\n\n    c ->\n      d\n  end\nend",
                "RET x RET end TAB",
                "def f do\n  cond do\n    a ->\n      if b do\n        x\n      end\n\n    c ->\n      d\n  end\nend",
            ),
            (
                "def f do\n  x = \"\"\"‸\nend",
                "RET a RET \"\"\" TAB RET b",
                "def f do\n  x = \"\"\"\n  a\n  \"\"\"\n  b\nend",
            ),
            (
                "def f do\n  a\n  |> b(fn c -> c end)‸\n\n  d\nend",
                "RET |> SPC e(fn SPC g SPC -> RET h RET end) TAB RET |>",
                "def f do\n  a\n  |> b(fn c -> c end)\n  |> e(fn g ->\n    h\n  end)\n  |>\n\n  d\nend",
            ),
            ("def f do\n  a |>‸", "RET b", "def f do\n  a |>\n    b"),
            (
                "def f do\n  y =\n    receive do‸\nend",
                "RET a SPC -> RET b RET end TAB",
                "def f do\n  y =\n    receive do\n      a ->\n        b\n    end\nend",
            ),
            (
                "def f do\n  y =\n    receive do‸",
                "RET a SPC -> RET b RET end TAB",
                "def f do\n  y =\n    receive do\n      a ->\n        b\n    end",
            ),
            (
                "defmodule M do\n  test \"a\" do\n    assert_raise E, fn ->‸",
                "RET b RET end TAB RET end TAB RET end TAB",
                "defmodule M do\n  test \"a\" do\n    assert_raise E, fn ->\n      b\n    end\n  end\nend",
            ),
            (
                "def f do\n  assert A.log(fn ->‸",
                "RET a RET b RET end) TAB",
                "def f do\n  assert A.log(fn ->\n           a\n           b\n         end)",
            ),
        ] {
            assert_eq!(typed("a.ex", before, keys), expected, "{keys}");
        }
    }

    #[test]
    fn heredocs_are_level_with_their_line_or_argument() {
        // As `mix format` does: the last argument hangs, others and operands keep their column.
        for (before, close, column) in [
            ("a ", "", 2),
            ("a b, ", "", 2),
            ("a(b, ", ")", 2),
            ("a ", ", b", 4),
            ("a B.c(", "), d", 4),
            ("assert a == ", "", 9),
        ] {
            let pad = " ".repeat(column);
            let text = format!("  {before}\"\"\"\n{pad}x\n{pad}  y\n{pad}\"\"\"{close}\n");
            let keys = "C-n TAB C-n TAB C-n TAB";
            assert_eq!(typed("a.ex", &format!("‸{text}"), keys), text);
        }
        let open = "  @doc \"\"\"\n  a\n      code\nb";
        let keys = "C-n C-n TAB C-n TAB";
        let expected = "  @doc \"\"\"\n  a\n      code\n      b";
        assert_eq!(typed("a.ex", &format!("‸{open}"), keys), expected);
        let open = "  @doc \"\"\"\n      a #{b}\n    code\n      #{c}";
        let keys = "C-n TAB C-n TAB C-n TAB";
        assert_eq!(typed("a.ex", &format!("‸{open}"), keys), open);
        assert_eq!(
            typed("a.ex", &format!("{open}‸"), "RET d"),
            format!("{open}\n      d")
        );
    }

    #[test]
    fn a_comment_stays_in_the_block_that_closes_after_it() {
        let text = "if a do\n  b\n  # c\nelse\n  d\n  # e\nend\n";
        restores("a.ex", text);
    }

    #[test]
    fn heredoc_text_keeps_its_own_layout() {
        let text = "  @doc \"\"\"\n# a\n      b\n\n  \"\"\"\n";
        let keys = "C-n TAB C-n TAB";
        let expected = "  @doc \"\"\"\n  # a\n      b\n\n  \"\"\"\n";
        assert_eq!(typed("a.ex", &format!("‸{text}"), keys), expected);
        let quoted = "‸  @doc '''\n  \"\"\"\n    \"\"\"\n  '''\n";
        assert_eq!(
            typed("a.ex", quoted, "C-n C-n TAB"),
            quoted.replace('‸', ""),
            "another delimiter closes nothing"
        );
    }
}
