# Proposal

## Why

The diff view, the workspace list and the sessions list each take over the frame in their own way, and the result is inconsistent. The diff view parks the workspace layout inside the layout that replaced it (`Windows.saved`). Anything that reaches a shared choke point (`show_buffer`, `switch_to`, `display_buffer`, the window commands) silently quits the view, and `C-g` jumps to the shown file instead of restoring the layout. The workspace and sessions lists are plain buffers in the selected window, and the lobby is a third special case. Navigating between these and the normal layout keeps producing surprises. Views replace all three with one model, with a clear rule for what may happen inside them.

## What Changes

- New concept: a **view**, a window layout of a workspace with a kind and its own windows (tree, selection, fresh window histories). Every workspace has a base editing view and exactly one active view. The model leaves room for more editing views later, but this change builds none.
- **Temporary views**: the diff view (`diff-status`, `diff-revisions`), the workspace list (`workspace-list`) and the sessions list (`agent-sessions`). Each is full frame, its window tree can't change, and commands that would show another buffer or change the window tree are refused with `Quit the <view> first (q)` before they do anything. Inside the view these still work: `C-x o` between its own windows, editing, saving, the minibuffer, in-buffer search and the view's own commands.
- A temporary view **owns the buffers it makes**: the diff list, `<path> (index)`, `*Diff file*`, file buffers the diff view had to visit, `*Workspaces*` and `*Sessions*`. Owned buffers are left out of buffer lists and die with the view.
- **Exiting** with `q`, or `C-g` with no active region: for each modified owned buffer it asks `Buffer modified; kill anyway? ` as `kill-buffer` does, and `no` cancels the exit. Then it kills the owned buffers and restores the view it was opened from exactly. Commands that exit and then act (`RET` in the workspace and sessions lists, diff-visit) run the act after the exit.
- **BREAKING**: `C-g` in the diff view now restores the layout instead of visiting the file at point. Visiting the file moves to `RET` in the list and `C-c RET` in the diff window.
- **BREAKING**: commands that used to quit the diff view first (`C-x b`, `C-x C-f`, `C-x 2`/`3`/`0`/`1`, grep hits, links, and so on) are now refused inside it.
- **BREAKING**: the workspace list and the sessions list become full-frame views instead of buffers in the selected window. The split they were opened from is restored on exit rather than kept around the list. Frame 13c becomes obsolete.
- Switching workspace from a temporary view is allowed. The view stays active in its workspace and is on screen again on return.
- **Outside events take precedence**: a notification click, a server edit, or an answer to something started before the view opened. Such an event switches to its workspace as it does today, and to the view holding its buffer, which is the editing view when no view shows it. A temporary view left this way is **suspended**: it stays alive with its owned buffers. Running its opening command again brings it back with its point.
- The lobby becomes a workspace-list view with no workspace and no exit.
- Removed: `Windows.saved`, `leave_diff_view_for`, the leave hooks in the window commands and `show_buffer`/`switch_to`, the lobby special case in `show_workspace`, and the `edits.rs` shortcut about a server edit into a workspace left in the diff view.

## Capabilities

### New Capabilities
- `views`: a workspace's views and its active one; the rules of temporary views (full frame, fixed tree, refused commands, owned buffers); exiting with its questions; suspension on outside events and reactivation; the lobby as a view.

### Modified Capabilities
- `diff-view`: the view is a temporary view. It no longer saves the layout itself. `C-g` restores the layout and visiting the file moves to `RET`/`C-c RET`. Commands that showed other buffers are refused instead of quitting the view. The single mode line is unconditional, since the layout can't change.
- `workspaces`: buffer ownership gains an owning view; a workspace's window configuration is its views; the workspace list is a temporary full-frame view (opening, dismissal, `RET`, fitting the frame rather than a split's window); the lobby is a workspace-list view.
- `sessions-list`: `*Sessions*` opens as a temporary full-frame view owned by it. `RET` exits and then shows the session, and `q` exits.
- `buffer-switching`: buffers owned by a view are left out of `switch-to-buffer` and `kill-buffer` completion.
- `system-notifications`: a click activates the view holding the notification's buffer, suspending a temporary view.
- `edit-server`: a server edit shows its file in the workspace's editing view, suspending a temporary view there.

## Impact

- Core model: `workspace.rs` (`Windows`, `Workspace`, `show_workspace`, lobby), a new `view.rs`, `buffer.rs` (owner), `lib.rs` (`Core`).
- Diff view: `diff.rs` (enter, exit, visit, `diff_shown`, `sync_diff`, decor and the mode line in `frame.rs`), `bindings.rs` (the `diff-view` keymap layer becomes the view's keymap).
- Lists: `workspace_list.rs`, `sessions.rs`.
- Gate: `command.rs` (`ArgSpec`), `builtins.rs` (flags on the commands that navigate), `frame.rs`, `visiting.rs`.
- Events: `notifications.rs`, `edits.rs`, `agents.rs`.
- Keys: `keymap.toml` (`C-g` and `q` exit; `RET`/`C-c RET` visit).
- Docs: `docs/editor.md` sections on the diff view (#504, #505, #545), the workspace list and the lobby; a note on frame 13c in `CLAUDE.md`/`docs/design`.
- No frontend or service protocol changes.
