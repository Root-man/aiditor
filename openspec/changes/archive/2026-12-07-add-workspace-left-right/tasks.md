# Tasks

## 1. Commands

- [x] 1.1 In `crates/aiditor-core/src/workspace.rs`, add a non-wrapping move beside `cycle_workspace`: index `n` from the current workspace in `self.workspaces`, failing with `No workspace to the left`/`No workspace to the right` (by the sign of `n`) when out of range and `No workspace` in the lobby; verify with the tests in 2.1
- [x] 1.2 Register `workspace-left` (count negated, as `workspace-previous` does) and `workspace-right` in `crates/aiditor-core/src/builtins.rs` with `workspace: true`; verify `M-x workspace-right` runs
- [x] 1.3 Bind `"<left>" = "workspace-left"` and `"<right>" = "workspace-right"` under `[workspace-prefix]` in `crates/aiditor-core/keymap.toml`; verify `C-x t <right>` moves in a harness test

## 2. Tests

- [x] 2.1 In `workspace.rs` tests, cover the spec's scenarios: moving right then left, stopping at each end with the message and the current workspace unchanged, a single workspace, and `C-u 2`/`C-u 3` counts; verify `cargo test -p aiditor-core`
- [x] 2.2 Add `workspace-left` and `workspace-right` to `c_x_t_lists_the_workspace_commands` and to the lobby `No workspace` command list; verify both tests pass

## 3. Docs

- [x] 3.1 In `docs/editor.md`'s workspaces paragraph, name `workspace-left`/`workspace-right` (`C-x t <left>`, `C-x t <right>`) moving along the workspace modeline without wrapping; verify by reading the paragraph
- [x] 3.2 Run `cargo clippy --all-targets` and `cargo test` and verify both pass
