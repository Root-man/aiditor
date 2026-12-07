## 1. Keymap

- [x] 1.1 In `crates/aiditor-core/keymap.toml`, bind `"C-x d" = "diff-prefix"` beside the other named prefixes and add a `[diff-prefix]` table after `[agent-prefix]`: `d` diff-status, `r` diff-revisions, `f` diff-buffer-with-file

## 2. Tests

- [x] 2.1 In `crates/aiditor-core/src/bindings.rs`, add `c_x_d_hint_lists_the_diff_commands` beside `c_x_a_hint_lists_the_agent_commands`, checking the three entries, and open the view with `C-x d d` in `diff.rs`'s `the_view_replaces_the_layout_and_quitting_restores_it`
- [x] 2.2 Run `cargo fmt --all --check`, `cargo clippy` and `cargo test -p aiditor-core`

## 3. Docs

- [x] 3.1 In `docs/editor.md`, add `diff-prefix` on `C-x d` to the Prefixes paragraph's list of bundled prefixes, and mention `C-x d d`/`C-x d r`/`C-x d f` where `diff-status`, `M-x diff-revisions` and `M-x diff-buffer-with-file` are introduced
