## Why

Nothing opens the diff view from a key: `diff-status`, `diff-revisions` and `diff-buffer-with-file` are reachable only through `M-x`. The project, workspace and agent commands each have a named prefix on `C-x`, and `C-x d` is free in every bundled keymap (aiditor has no dired).

## What Changes

- Add a named prefix `diff-prefix` to the bundled keymap, bound to `C-x d`:
  - `d` → `diff-status`
  - `r` → `diff-revisions`
  - `f` → `diff-buffer-with-file`
- The `C-x d` hint lists these as `+diff-prefix` under `C-x`.
- The in-view keys (`[diff-list-mode]`'s single keys and `[diff-view]`'s `C-c <key>`) are unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities
- `keymaps`: "Bundled prefixes are named" adds `diff-prefix` on `C-x d`.

## Impact

- `crates/aiditor-core/keymap.toml`: the `C-x d` entry and the `[diff-prefix]` table.
- `crates/aiditor-core/src/bindings.rs`: a hint test beside `c_x_a_hint_lists_the_agent_commands`.
- `docs/editor.md`: the Prefixes paragraph and the diff view's "Revisions as built" (`M-x diff-revisions`).
