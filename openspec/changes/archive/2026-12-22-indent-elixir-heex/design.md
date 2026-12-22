# Design

## Context

`Syntax::indentation` finds the last token before a line, climbs to the smallest node that also holds the line, and looks both up in the language's table. Each `Grammar` holds its table, and an `Injection` holds its grammar, tree and byte ranges. When code didn't parse, Rust takes the line above.

## Goals / Non-Goals

**Goals:** one walk for every language, with what a table can't say kept beside that language's table; Rust's answers unchanged.

**Non-Goals:** a formatter: only where a line starts, never where it breaks.

## Decisions

- **Regions first.** Before anything else the walk goes down the injections to the innermost one that holds both the line and the text before it. A line that starts or closes a region (`"""`, `}`) belongs to its host. A `~H` region keeps its sigil's place as the indentation of its top level. A host without rules (Markdown) isn't entered.
- **Elixir stays a table, with two more anchors**: the column of a container's first item, and the column an operator chain starts at. `mix format` aligns to columns where a call has no parentheses, so an anchor line alone isn't enough. `place` answers what a node counts from: its line's indentation, or the column of the arguments that hold it.
- **A language may look first.** `Rules::first` is asked before the table, for what depends on more than a container and a node: heredocs, blank lines after a clause or a pipeline, unparsed code, and all of HEEx. HEEx has no table: directives are siblings in its tree and don't nest, so a table of containers can't see an open `<%= if a do %>`; the tags and directives before the line are read as a stack instead.
- **Half-typed Elixir is read as a flat list.** An `ERROR` holds its tokens and parsed parts as siblings, so a stack over its openers and closers gives the innermost open one, and walking back from it gives the statement it belongs to. The line above, Rust's fallback, is wrong after a clause's body, on an `end` below one, and after `with a <- b,`. A scan of the text was the alternative; it would have to lex strings, sigils and comments again.
- **A blank line stays in the clause or pipeline.** Both the next statement and the next clause are possible; staying costs one `TAB` in one case instead of the other, and more statements are likelier.
- **An unclosed `~H"""` is injected too**, by a second pattern in the injections query, since templates are typed before their closing quotes. It colours them as well.
- **The rules are written from scratch**, checked against real formatted sources during development.

## Risks / Trade-offs

- [`mix format` picks a layout by width, and an open line doesn't say which] → a guess for keywords after a comma and for `assert %{`, corrected by `TAB` once the line has text.
- [The grammar's error recovery can misread code, such as `foo()` and a next line starting with `in…`] → left as it is and noted in `docs/editor.md`.
- [A large buffer's tree is behind its text] → as for Rust: openers and closers come from the text, and the next `TAB` corrects the rest.
