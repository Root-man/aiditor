# Tasks

## 1. View model

- [x] 1.1 Add `ViewId`, `ViewKind` (`Editing`, `Diff`, `Workspaces`, `Sessions`, with `temporary()` and a display name) and `id`/`kind` on `Windows`; give every new workspace an `Editing` view and add `Workspace.views`; verify with `cargo test -p aiditor-core` (existing workspace tests pass unchanged)
- [x] 1.2 Add the free function `view::all_windows_mut()` over `core.windows`, each workspace's `windows` and `views`, and use it in `kill_buffer`, `kill_workspace`, `render_diff_list` and `view_window`; verify with a test that killing a buffer shown in an inactive view replaces it there
- [x] 1.3 Add `Core::open_view(kind)` (fresh `Window::new` layout, swap into `core.windows`, clear `pending_visit`, refuse while another kind is active, reactivate a suspended one of the same kind) and `Core::activate_view(id)`; verify with tests for "A temporary view leaves the editing view untouched", "No history from the editing view" and "Away and back" (views spec)
- [x] 1.4 Add `Buffer.view`, make `Buffers::is_here` skip owned buffers, and adopt an owned buffer when a path lookup visits it; verify with tests for "A suspended view's buffers are not listed", "A view's buffer is not killed by name" (buffer-switching) and "Visiting a file a suspended view owns" (views)

## 2. Exit and the command gate

- [x] 2.1 Add `Ctx::exit_view(command, &mut args)`: in the lobby it does nothing; elsewhere it deactivates an active region on `C-g`, asks `Buffer <name> modified; kill anyway? ` per modified owned file buffer through `read_string` re-invocation, then kills the owned buffers and activates the editing view; verify with tests for "Exit with an edited owned buffer, declined/confirmed" and "C-g with a region"
- [x] 2.2 Add `ArgSpec.navigates`, check it in `Ctx::try_call` after `spec.workspace` with `Quit the <view> first (<key>)` from `where_is`, exempt the active view's own keymap layer and the lobby's workspace makers, and set the flag on the #545 audit's commands plus `kill-buffer`, `switch-to-buffer-other-window`, `previous-buffer`/`next-buffer`; verify with tests for "Visiting a file in the diff view", "Changing the window tree", "Through M-x" and "find-file leaves the lobby"
- [x] 2.3 Add the backstop `debug_assert!` in `show_buffer`, `switch_to`, `display_buffer` and the window commands (release fallback: suspend through `reveal`), and the sweep test running every registered command inside each temporary view with its prompts answered by the first candidate or an empty string; verify the sweep passes and fails when the flag is removed from `switch-to-buffer`
- [x] 2.4 Add `Core::reveal(buffer)` (switch workspace as the caller does today, activate the editing view when the active temporary view doesn't show the buffer); verify with a unit test that it suspends a diff view and keeps its owned buffers

## 3. Diff view as a view

- [x] 3.1 Rebuild `show_diff_list` on `open_view(Diff)`, mark the list, side buffers, `*Diff file*` and the file buffers `diff_read` creates as view-owned, and point `sync_diff`, `diff_shown`, `diff_decor`, `diff_file`, `diff_update` and `frame.rs`'s diff bar at `core.windows.kind == Diff`; rediff on reactivation; verify the diff-view tests for layout, list, inline diff, staging and the mode line pass, rewritten off `windows.saved`
- [x] 3.2 Delete `Windows.saved`, `leave_diff_view`, `leave_diff_view_for` and their six call sites; make `diff-quit` call `exit_view`; layer `diff-view` in `bindings.rs` on the view kind; verify `cargo test -p aiditor-core` and `grep -rn "leave_diff_view\|windows.saved" crates` finds nothing
- [x] 3.3 Rework `diff-visit` as exit-then-act (adopt the shown buffer, exit, show at point) and rebind keys: `diff-view` `C-g` = `diff-quit`, `C-c RET` = `diff-visit`, `diff-list-mode` `RET` = `diff-visit`, plus visit in the hint table; replace the "Quitting to the file" and "Other commands leave the view first" tests with tests for "Visit with unsaved edits", "C-g no longer visits", "Hints in the diff window" and "Hints in the list"
- [x] 3.4 Update `docs/editor.md`'s diff view text (#504 layout, #505 `C-g`, and replace #545 "Leaving the view as built" with the view rules); verify by reading it against the diff-view delta spec

## 4. Workspace list, sessions list and the lobby

- [x] 4.1 Open `workspace-list` through `open_view(Workspaces)` with a view-owned `*Workspaces*`; make `workspace-list-quit` call `exit_view` and `workspace-list-visit` exit then switch; drop per-window selection carrying for windows that share the list; delete or rewrite the split tests (`resize_refits_..._unequal_windows_independently`, `tab_redraws_the_shared_list_in_splits...`, `switching_from_the_list_leaves_the_split_as_it_was`, `refresh_keeps_each_windows_row_identity...`); verify with tests for "Opened from a split", "Dismiss or choose the current workspace" and "Enter switches the entire workspace"
- [x] 4.2 Make `show_lobby` build a `Workspaces` view without a workspace and replace `show_workspace`'s lobby-list special case with killing the lobby view's owned buffers; verify with the lobby tests ("Leaving the lobby", "Quit keeps the lobby", "RET on a project") passing
- [x] 4.3 Open `agent-sessions` through `open_view(Sessions)` with a view-owned `*Sessions*`; make `agent-sessions-quit` (now also on `C-g`) call `exit_view` and `agent-sessions-visit` exit then show; let a load answer exit the still-active list then show, else `reveal`; verify with tests for "Full frame from a split", "RET on an open session" and "RET on a session not open"
- [x] 4.4 Update `docs/editor.md`'s workspace list and lobby text, add a Views paragraph under Workspaces, and note in `CLAUDE.md`'s frame list that frame 13c no longer matches (the list is full frame); verify by reading them against the workspaces and views delta specs

## 5. Outside events

- [x] 5.1 Route notification activation through `reveal`; verify with a test for "Over a temporary view" (system-notifications)
- [x] 5.2 Route server edits' opening and finishing through `reveal` and delete the `edits.rs:205` shortcut; verify with a test for "Over a temporary view" (edit-server)
- [x] 5.3 Route session load and new session answers (`agents.rs` 1014, 1126) through `reveal`; verify with a test where a session load started before `diff-status` answers inside it and the diff view is suspended

## 6. Integration

- [x] 6.1 Run `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `openspec validate add-views --strict`; all pass
- [x] 6.2 Run the app (announce the window first) and check by hand: diff-status from a split, `C-x o`, `C-g` restores the split; `C-x b` in the view is refused; `C-x t l` is full frame and `q` restores the split; then a notification click over a diff view suspends it, and `diff-status` brings it back

## Workflow follow-up

- Record on the roadmap (see the roadmap skill) whether this change gets its own issue before implementation.
- Archive the change after review and merge.
