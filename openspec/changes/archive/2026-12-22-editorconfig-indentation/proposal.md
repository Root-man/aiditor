# Proposal

## Why

Projects state their indentation in `.editorconfig`, and aiditor ignores it: a file that a project indents with tabs or by 8 gets the user's `settings.toml` values, so `TAB` and `RET` write indentation the project doesn't use (#562).

## What Changes

- When a file is visited, and on `C-x C-r`, the `.editorconfig` files above it are read, and `indent_style`, `indent_size` and `tab_width` override the `settings.toml` values for that file, each on its own.
- A width that is invalid or above 16 counts as not set.
- An `.editorconfig` that can't be read or parsed is noted in `*Messages*` and skipped.
- Other EditorConfig properties are ignored.

Formatter config (#563) and the project file's settings (#194) are separate. Files are not watched: a changed `.editorconfig` applies on the next visit or `C-x C-r`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `indentation`: adds where a file's width and style come from when an `.editorconfig` applies to it.

## Impact

- `crates/aiditor-services/src/files.rs`: reading and resolving the files. New dependency `ec4rs` 1.2.0, already in the crate shortlist, for parsing; section headers are matched here, as its matcher misses common globs.
- `crates/aiditor-core`: a file operation and its reply, the values kept per visited file, `Core::indent`, the reload, and the test harness.
- `docs/configuration.md` and `docs/editor.md`.
