# Proposal

## Why

`workspace-next` and `workspace-previous` wrap from the last workspace to the first, so moving along the workspace modeline never tells you that you hit an end. Arrow keys under the workspace prefix should move left and right across the modeline as it is drawn, and stop with a message at either end.

## What Changes

- Add `workspace-left`, which shows the workspace left of the current one in the workspace modeline, and `workspace-right`, which shows the one to its right. The modeline lists workspaces in creation order, the same order `workspace-next` uses.
- Neither wraps. At the left end `workspace-left` fails with `No workspace to the left`; at the right end `workspace-right` fails with `No workspace to the right`. A failure changes nothing.
- A prefix argument moves that many, the other way when negative; a count past an end fails the same way.
- Bind them in the bundled keymap as `C-x t <left>` and `C-x t <right>` (`workspace-prefix`), runnable through `M-x`.
- In the lobby, both fail with `No workspace`, like the other workspace commands.
- `workspace-next` and `workspace-previous` keep wrapping.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `workspaces`: adds the left/right requirement, lists the two commands among the `C-x t` commands, and adds them to the commands that fail in the lobby.

## Impact

- `crates/aiditor-core/src/workspace.rs`: a non-wrapping move beside `cycle_workspace`, plus tests.
- `crates/aiditor-core/src/builtins.rs`: two command entries.
- `crates/aiditor-core/keymap.toml`: two bindings under `[workspace-prefix]`.
- `docs/editor.md`: the workspaces paragraph names the new commands.
