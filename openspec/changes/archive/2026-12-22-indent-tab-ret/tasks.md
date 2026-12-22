# Tasks

## 1. Settings

- [x] 1.1 Reject an `indent_width` above 16 at the top level and in language tables, naming the key; note the limit in `docs/configuration.md`. Verify with the settings tests.

## 2. Rules

- [x] 2.1 Add the rule table, the walk and the fallback in `crates/aiditor-core/src/syntax/indent.rs`, with `Grammar` holding a language's rules. Verify with tests for half-typed code, brackets in comments, strings and block comments.
- [x] 2.2 Add the Rust table. Verify with a rustfmt-formatted sample, stripped and restored by `TAB` line by line, and by running the same check over real sources.

## 3. Commands

- [x] 3.1 Add `indent-for-tab-command` on `TAB`. Verify with harness tests: point, unchanged lines, tabs and width, next stops in YAML, Markdown, TOML and text, and `TAB` in the minibuffer, a session prompt, a terminal and a list.
- [x] 3.2 Indent in `newline` and `electric-newline-and-maybe-indent` in buffers visiting a file. Verify with harness tests: rules, copying, undo, blank lines, counts, pushed-down text and session prompts.
- [x] 3.3 Test that a file over 64 KiB indents without a parse on the core thread.

## 4. Docs and checks

- [x] 4.1 Record what is built and the settled details in `docs/editor.md`. Verify by reading it back.
- [x] 4.2 Everything `.github/workflows/ci.yml` runs passes locally.
