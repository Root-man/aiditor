# Tasks

## 1. Settings

- [x] 1.1 Add `indent_width`, `indent_tabs` and the nine `[languages.<name>]` tables with comments to `crates/aiditor-core/settings.toml`, their fields to `Settings`, and the language name list and check. Verify with settings tests for the bundled values, a single-key override, and rejection of bad widths, types, keys and names with the key named.
- [x] 1.2 Test that the name list, `syntax::language` and the bundled tables agree.
- [x] 1.3 Document the settings in `docs/configuration.md` and note in `docs/editor.md` what is built. Verify by reading them back.

## 2. A buffer's indentation

- [x] 2.1 Add `Core::indent`. Verify with harness tests: a language's table wins, a file with no language uses the top-level values, and `C-x C-r` changes both for open buffers.

## 3. Checks

- [x] 3.1 Everything `.github/workflows/ci.yml` runs passes locally.
