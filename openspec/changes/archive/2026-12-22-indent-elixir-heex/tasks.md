# Tasks

## 1. Shared walk

- [x] 1.1 Find the innermost injected region of a line, add the column anchors, `place` and `Rules::first`, and move the line's facts into one struct. Verify that the Rust tests pass and that every line of this repo's and Zed's Rust sources, whole, stripped and cut, gets the same answer as before.

## 2. Elixir

- [x] 2.1 Add the Elixir table, heredocs and blank lines in clauses and pipelines. Verify with `fixtures/indent.ex`, stripped and restored by `TAB`, and by running the same check over real formatted sources.
- [x] 2.2 Indent unparsed Elixir by what is open. Verify with harness tests that type `do` without `end`, `->`, pipelines, `with`, `use`, brackets, `fn` and `try` at the file's end and before other code.

## 3. HEEx

- [x] 3.1 Add the HEEx rules and the pattern for an unclosed `~H`. Verify with `fixtures/indent.heex`, stripped and restored by `TAB`, and with harness tests for half-typed tags, directives, slots, `<pre>`, `<script>`, tags without end tags, and a `~H` sigil closed and unclosed.

## 4. Docs and checks

- [x] 4.1 Record what is built in `docs/editor.md` and `docs/configuration.md`. Verify by reading it back.
- [x] 4.2 Everything `.github/workflows/ci.yml` runs passes locally.
