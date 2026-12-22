# Tasks

## 1. File service

- [x] 1.1 Add `ec4rs` 1.2.0 to `crates/aiditor-services`, and `FileOp::EditorConfig` with its reply. Resolve the files in `files.rs`. Verify with unit tests for nearest file, last section, root, no match, `tab`, `unset`, bad widths, and unreadable and unparsable files.

## 2. Core

- [x] 2.1 Ask for each visited file, keep the answer per file, log its errors, and put it above the settings in `Core::indent`. Verify with harness tests for the override per property, a stale answer, and the note leaving the echo area alone.
- [x] 2.2 Ask again on `C-x C-r`. Verify with a harness test.
- [x] 2.3 Verify end to end over real files in `crates/aiditor-services/tests/boundaries.rs`: `RET` indents by the `.editorconfig`, and a broken one still visits.

## 3. Docs and checks

- [x] 3.1 Update `docs/configuration.md` and `docs/editor.md`. Verify by reading them back.
- [x] 3.2 Everything `.github/workflows/ci.yml` runs passes locally.
