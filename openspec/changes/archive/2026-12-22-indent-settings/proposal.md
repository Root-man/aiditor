# Proposal

## Why

Indentation (#559) needs to know how wide a level is and whether it is tabs, and that differs by language: Rust uses 4 columns, Elixir and most web code 2. The settings have no such values and no place for per-language ones.

## What Changes

- New settings `indent_width` (a positive integer, bundled as 4) and `indent_tabs` (a boolean, bundled as `false`).
- New `[languages.<name>]` tables that override them for one language, with bundled tables for every language aiditor highlights. A user table changes single keys of a bundled one.
- A bad width, type, key or language name rejects the settings file, as other settings errors do.
- One function answers the width and style for a buffer from the settings in effect, so `C-x C-r` reaches open buffers and later sources can go above `settings.toml` there.

Nothing indents yet; `TAB`, `RET` and `C-j` come with #559. Project overrides (#194), formatter config and `.editorconfig` (#562) are separate.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: adds the indentation values, the per-language tables, their bundled values and validation, and how a reload applies them.

## Impact

- `crates/aiditor-core/settings.toml`: the bundled values.
- `crates/aiditor-core/src/settings.rs`: the fields, their validation and tests.
- `crates/aiditor-core/src/syntax.rs`: the list of language names, beside the languages.
- `crates/aiditor-core/src/lib.rs`: the per-buffer answer.
- `docs/configuration.md` and `docs/editor.md`.
- No new dependencies.
