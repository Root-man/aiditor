# Proposal

## Why

`TAB`, `RET` and `C-j` indent by syntax only in Rust (#559); in Elixir and HEEx they insert to the next stop and copy the line above, so `do` blocks, clauses, pipelines and templates are indented by hand (#561).

## What Changes

- Elixir and HEEx files are indented as `mix format` lays them out: `do` blocks and their `else`, `rescue`, `catch` and `after`, `fn` and `->` clauses, pipelines, `with` and `for`, keyword lists, maps, heredocs, tags, attributes and directives.
- A line in a `~H` sigil is indented as HEEx, relative to the sigil, and one in an expression in HEEx as Elixir.
- Half-typed Elixir and HEEx is indented by what is still open before the line, not by the line above.
- A `~H` heredoc that isn't closed yet counts as HEEx, for indentation and highlighting.

Not included: JavaScript, TypeScript and TSX (#560), further width sources (#562), and reindenting a line as its `end` is typed.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `indentation`: rules for Elixir and HEEx, injected regions, heredocs, and what half-typed code falls back to in each language.

## Impact

- `crates/aiditor-core/src/syntax/indent.rs` and new `indent/elixir.rs` and `indent/heex.rs` beside it; `syntax.rs` for the grammars and the `~H` query.
- Fixtures `indent.ex` and `indent.heex` in `crates/aiditor-core/fixtures`.
- `docs/editor.md`, `docs/configuration.md`.
- No new dependencies.
