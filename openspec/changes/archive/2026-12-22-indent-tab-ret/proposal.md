# Proposal

## Why

`TAB` is unbound in files and `RET` starts every line at column 0, so indentation is typed by hand (#559). The rules, the keys and the width settings are decided (`docs/editor.md`, Indentation; #110, #111), and `Core::indent` answers the width (#558).

## What Changes

- `TAB` runs a new `indent-for-tab-command`, which indents point's line for the buffer's language.
- `newline` (`RET`) and `electric-newline-and-maybe-indent` (`C-j`) indent the line they start in buffers visiting a file, and leave no whitespace on a blank line they leave.
- Rust indents by a table of rules over the syntax tree, as rustfmt lays code out. Half-typed code falls back to the previous line.
- Other languages, and files with none, insert to the next indent stop on `TAB` and copy the previous indentation on `RET` and `C-j`.
- **BREAKING**: `indent_width` above 16 rejects the settings file, since the width now decides how much text a key inserts.

Rules for JavaScript, TypeScript and TSX (#560) and Elixir and HEEx (#561), and further width sources (#562), are separate.

## Capabilities

### New Capabilities

- `indentation`: how a line's indentation is worked out, by rules, by fallback and in languages without rules, and the `TAB` command.

### Modified Capabilities

- `editing-keys`: `RET` and `C-j` indent in buffers visiting a file.
- `settings`: `indent_width` has an upper limit.

## Impact

- `crates/aiditor-core/src/syntax.rs` and a new `src/syntax/indent.rs`: the rules, beside each grammar.
- `crates/aiditor-core/src/editing.rs`, `builtins.rs`, `buffer.rs`, `keymap.toml`: the commands and the key.
- `crates/aiditor-core/src/settings.rs`: the limit.
- `docs/editor.md`, `docs/configuration.md`.
- No new dependencies.
