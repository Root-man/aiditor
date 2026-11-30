# Design

## Context

See proposal.md (Why). The current state that shapes the approach:

- `Core.windows: Windows` is what is on screen. About 420 call sites read the selected window as `core.windows.window`. A workspace that isn't current parks its `Windows` in `Workspace.windows`.
- The diff view swaps a new `Windows` into `core.windows` and parks the old one in `Windows.saved`, inside the layout that replaced it. `leave_diff_view()` is called from `split_window`, `display_buffer`, `delete_window`, `delete_other_windows`, `show_buffer` and `switch_to` (`leave_diff_view_for`). `bindings.rs` layers the `diff-view` keymap while `saved` is set.
- The view's right window is made with `Window::split`, which copies the workspace window's history.
- `*Workspaces*` and `*Sessions*` are ordinary buffers shown with `switch_to` and dismissed with `kill_buffer`. The lobby is `buffers.workspace == None`, and `show_workspace` kills its list.
- `ArgSpec.workspace` is checked in `Ctx::try_call` before any prompt opens. That is the precedent for a declarative gate.
- `Buffers::is_here` is the single filter behind buffer listing and lookup by name (`find_here`, `buffer_names`).

## Goals / Non-Goals

**Goals:**
- One model for every full-frame takeover. The diff view, both lists and the lobby share the same open, exit and suspend code.
- Rules enforced at the command boundary before any side effect, with a backstop that fails tests when a navigating command lacks its flag.
- No churn at the ~420 `core.windows` call sites: what is on screen stays in `core.windows`.

**Non-Goals:**
- More than one editing view per workspace, or a command to switch views. The structure allows both later.
- Nested temporary views, or two temporary views of the same kind in one workspace.
- Frontend or protocol changes. The frontend still gets one `FrameDisplay`.

## Decisions

### A view is a `Windows` with an id and a kind

`Windows` gains `id: ViewId` and `kind: ViewKind` (`Editing`, `Diff`, `Workspaces`, `Sessions`), and loses `saved`. `ViewKind::temporary()` is true for all kinds but `Editing`. `Workspace` gains `views: Vec<Windows>`, holding its inactive views: its editing view while a temporary view is active, and suspended temporary views. The active view stays in `core.windows` while the workspace is current and in `Workspace.windows` while it isn't, as today.

*Alternative:* a `View` struct wrapping `Windows`, with `Core` reading through `core.active_view().windows`. That is cleaner on paper, but it rewrites hundreds of call sites for no change in behaviour. Renaming `Windows` to `View` is a later cosmetic change if wanted.

*Alternative:* a stack of views per workspace. Suspension breaks stack order, because the editing view becomes active while a temporary view still lives, so a flat list plus one active view fits better.

### Activating a view is a swap

`Core::activate_view(id)` swaps `core.windows` with the view of that id in `Workspace.views`, then raises the selected buffer and clears `pending_visit`, as `show_workspace` does. Opening a temporary view builds a fresh `Windows` with `Window::new` (no copied history) and activates it. Exiting kills the view's owned buffers and activates the workspace's editing view; the exited `Windows` is released.

`// shortcut: exit returns to the editing view, the only view a temporary view opens from; record the opener once a workspace can have several editing views.`

### Ownership is a field on `Buffer`

`Buffer.view: Option<ViewId>` sits next to `workspace`. The diff view sets it on the list, `side_buffer`s, `*Diff file*`, and on a file buffer it creates through its own visit (`diff_read`). The two lists set it on their buffers. `Buffers::is_here` also requires `view.is_none()`, so buffer completion, `find_here` and the workspace list's inventory skip owned buffers in one place. Visiting a path (`find-file`'s lookup of the workspace's buffer visiting a path) finds owned buffers too and clears `view`, which adopts the buffer, so a suspended view never holds a buffer the editing view shows. Exiting kills the buffers whose `view` is this view.

*Alternative:* a list of owned ids on the view. That duplicates state the buffer already carries, and every lookup would have to consult two places.

### The gate is an `ArgSpec` flag, checked in `try_call`

`ArgSpec.navigates: bool` means "shows another buffer or changes the window tree". `try_call` checks it right after `spec.workspace`. When the active view is temporary and the command isn't in that view's own keymap layer, it fails with `Quit the <view name> first (<key>)`, where `<key>` is `where_is` of the view's quit command. The flag goes on every command in the #545 audit list (`editor.md`, "Leaving the view as built"), plus `kill-buffer`, `switch-to-buffer-other-window`, `previous-buffer`/`next-buffer`, the grep and link commands, `diff-buffer-with-file` and the terminal and session openers.

Commands that open a temporary view aren't flagged. The open path (`Core::open_view(kind)`) refuses when a temporary view of another kind is active. With the same kind active it does the in-view behaviour. With the same kind suspended it reactivates the view. The lobby's workspace makers (`find-file`, `project-switch`, workspace-list `RET`) pass because the lobby check exempts them: with no workspace, the command makes one, and `show_workspace` drops the lobby view.

*Alternative:* an allow-list (only flagged commands run in views). It is safer for new commands, but every motion and edit command would need marking. The sweep test below closes the gap a deny-list leaves.

### Backstop and sweep test

`show_buffer`, `switch_to`, `display_buffer` and the window-tree commands `debug_assert!` that the active view isn't temporary unless the buffer is the view's own. In release builds they fall back to treating the call as an outside event, suspending the view, so a missed flag degrades to the event behaviour instead of corrupting the view. One test opens each temporary view and runs every registered command with its declared prompts answered by the first completion candidate, or an empty string. It then asserts that the view is still active, with an unchanged tree and the same buffer in each window, or that the command was the view's own.

### Exit, and exit then act, re-run the command with answers

`Ctx::exit_view(command, &mut args) -> Result<bool, String>` handles the questions. It walks the view's modified file buffers in name order and asks `Buffer <name> modified; kill anyway? ` through `read_string(command, args, ...)`. That is the pattern `kill-buffer` uses: the command runs again with the answers appended to `args.strings`. It returns `Ok(false)` while a question is open and `Ok(true)` once the view is gone. `diff-quit`, `workspace-list-quit` and `agent-sessions-quit` call it and nothing else. `diff-visit`, `workspace-list-visit` and `agent-sessions-visit` first work out their target from point (the view is still alive while questions are open), adopt the buffer they will show, call `exit_view`, and act when it returns `true`. The existing command names stay, so `where_is` hints and `M-x` keep working.

`C-g`: the quit commands first deactivate an active region and stop, as `diff_visit` does today. Keys: in `diff-view`, `C-g` becomes `diff-quit` and `C-c RET` is added as `diff-visit`; in `diff-list-mode`, `RET` becomes `diff-visit`; in `agent-sessions-mode`, `C-g` becomes `agent-sessions-quit`; `workspace-list-mode` already binds both. `bindings.rs` layers `diff-view` while `core.windows.kind == Diff` (still not in the minibuffer).

### Outside events reveal the buffer

`Core::reveal(buffer)` finds the owning workspace and switches to it when the event switches workspaces today. Then, if that workspace's active view is temporary and doesn't show the buffer, it activates the workspace's editing view, which suspends the temporary one. Callers: notification activation (`notifications.rs`), server edits opening and finishing (`edits.rs`, which also lets the `edits.rs:205` shortcut go), a session load or new session answering (`agents.rs:1014`, `1126`), and the sessions-list load answer when the list is no longer active. When the list is still active, the load answer exits it (no questions: the list owns no file buffers) and shows the session. Opening a view still sets `pending_visit = None`, so a visit started earlier can't land in it.

### Suspended views stay quiet

`sync_diff`, `diff_shown` and the diff decor look only at the active view (`core.windows.kind == Diff`), so a suspended diff does no work. Reactivating it calls `rediff(list)`, because a file the editing view shares with it may have changed. The sessions list's after-message rebuild keeps running for live buffers, active or not, as today.

### Every view is visited when windows are walked

`Windows::windows_mut` loses its `saved` chain. A free function `view::all_windows_mut(&mut windows, &mut workspaces)` (taking the fields, so callers can still borrow `buffers`) covers `core.windows`, each workspace's `windows` and each workspace's `views`, and replaces the hand-written chains in `kill_buffer` (`visiting.rs:614`), `render_diff_list` (`diff.rs:403`), `view_window` (`diff.rs:1086`) and `kill_workspace`.

### The lobby is a `Workspaces` view without a workspace

`show_lobby` builds a `Workspaces` view as `core.windows` with `buffers.workspace = None`. `exit_view` in the lobby returns `Ok(true)` without doing anything, keeping today's "q and C-g keep it". `show_workspace` leaving the lobby kills the buffers the lobby view owns, replacing the "kill every `workspace_list()` buffer of no workspace" special case.

## Risks / Trade-offs

- [The deny-list flag is missed on a future command] → the sweep test fails in CI, and release builds fall back to suspension rather than a broken view.
- [Re-running a command for each answer repeats its target lookup, and the list could change in between] → the view's buffers change only on their own refresh, and refresh keys can't run while the minibuffer is open.
- [Answering `yes` loses a buffer's unsaved edits] → that is the requested behaviour, with the same question `kill-buffer` asks. `diff-visit` adopts the shown buffer so the common path never asks.
- [A suspended view is invisible until its command runs again] → the user chose suspension, and reopening is the same key that opened it. A view switcher can come with more editing views.
- [The workspace list loses its in-split presentation (frame 13c) and its per-window refit tests] → the frame-width fitting stays. Tests for two windows on one list are deleted with the requirement.

## Migration Plan

This is internal to the core and ships in one change. Users see the behaviour changes the proposal marks **BREAKING**. `docs/editor.md` is rewritten for the diff view (#504 layout, #505 `C-g`, #545 audit), the workspace list and the lobby, with a new Views section under Workspaces. `CLAUDE.md` gets a note on frame 13c, the same way it marks frames 7 and 8. Rolling back means reverting the change.
