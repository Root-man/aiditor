# views Specification

## Purpose
Views are the window layouts of a workspace: its editing layout and the temporary full-frame views (diff, workspace list, sessions list) that take over the frame until they are exited, with fixed rules for what may happen inside them.

## Requirements

### Requirement: A workspace has views and one active view
Every workspace SHALL have an editing view, made with the workspace and never closed, and SHALL have exactly one active view at all times. Each view SHALL have its own windows: split tree, selected window, each window's buffer, point, mark, scroll and buffer history. The frame SHALL show the current workspace's active view. Changes to one view's windows SHALL NOT change another view's.

#### Scenario: A new workspace shows its editing view
- **WHEN** a workspace is made
- **THEN** its active view is its editing view, showing its `*scratch*` in one window

#### Scenario: A temporary view leaves the editing view untouched
- **GIVEN** the editing view is split into three windows with points moved
- **WHEN** a temporary view opens and is exited
- **THEN** the three windows are back with their buffers, points, scroll and selected window

### Requirement: Temporary views take the whole frame
A temporary view SHALL open as the active view of the current workspace with its own layout covering the whole frame, whatever the layout of the view it was opened from. Its windows SHALL start with no buffer history of the view it was opened from. The diff view, the workspace list and the sessions list SHALL be temporary views. A temporary view SHALL be opened only from an editing view and only outside the minibuffer.

#### Scenario: Opened from a split
- **GIVEN** the editing view has three windows
- **WHEN** `workspace-list` runs
- **THEN** the frame shows one window on `*Workspaces*`

#### Scenario: No history from the editing view
- **GIVEN** the diff view is open after `a.txt` and `b.txt` were shown in the editing view
- **WHEN** `previous-buffer` runs in a window of the view
- **THEN** neither `a.txt` nor `b.txt` is shown

### Requirement: Commands that would leave a temporary view are refused
While a temporary view is active, a command that would show a buffer the view does not show, show a buffer in another window, or split or delete a window SHALL fail with `Quit the <view name> first (<exit key>)` before asking or doing anything. This SHALL cover `C-x b`, `C-x 4 b`, `C-x k`, `C-x C-f`, `C-x p f`, project grep, following a link or chip, jumps back and forward to another buffer, new sessions and terminals, opening another temporary view, and `C-x 2`, `C-x 3`, `C-x 0`, `C-x 1`.

#### Scenario: Visiting a file in the diff view
- **GIVEN** the diff view is open
- **WHEN** `C-x C-f` is typed
- **THEN** no prompt opens, the echo area says `Quit the diff view first (q)`, and the view's windows and buffers are unchanged

#### Scenario: Changing the window tree
- **GIVEN** a temporary view is open
- **WHEN** `C-x 0`, `C-x 1`, `C-x 2` or `C-x 3` is typed
- **THEN** the command fails with the view's message and the view's layout is unchanged

#### Scenario: Through M-x
- **GIVEN** the sessions list is open
- **WHEN** `M-x switch-to-buffer` is run
- **THEN** it fails with `Quit the sessions list first (q)` before asking for a buffer

### Requirement: Work inside a temporary view
While a temporary view is active, `C-x o` SHALL move between the view's own windows, and editing, undo, saving, motion, in-buffer search, `M-x` for permitted commands, the minibuffer, switching workspace and the view's own commands SHALL work as usual and leave the view active.

#### Scenario: Editing in the diff view
- **GIVEN** the diff view shows a file's diff
- **WHEN** the file is edited and saved, `C-x o` moves between the two windows, and `C-s` searches the file
- **THEN** the view stays active with its two windows

### Requirement: Buffers a temporary view owns
A buffer made by a temporary view, or visited by it because it was not open, SHALL be owned by that view as well as by the view's workspace, and SHALL be left out of buffer completion and of the workspace list. A buffer that was already open SHALL NOT become owned by a view that shows it. Visiting a file whose buffer a suspended view owns SHALL reuse that buffer, which SHALL stop being owned by the view.

#### Scenario: A file the diff view visited
- **GIVEN** `b.rs` is not open and the diff view shows its diff
- **WHEN** the view is exited
- **THEN** no buffer visits `b.rs`

#### Scenario: A file that was already open
- **GIVEN** `a.rs` is open in the editing view and the diff view shows its diff
- **WHEN** the view is exited
- **THEN** `a.rs`'s buffer is still open

#### Scenario: Visiting a file a suspended view owns
- **GIVEN** a suspended diff view visited `b.rs`
- **WHEN** `C-x C-f b.rs` is typed in the editing view and the diff view is later exited
- **THEN** the editing view shows the same `b.rs` buffer, nothing is asked about it, and it stays open

### Requirement: Exiting a temporary view
Exiting a temporary view SHALL, for each modified owned buffer visiting a file, ask `Buffer <name> modified; kill anyway? ` completing over `no` then `yes`, one buffer at a time; any answer but `yes`, or aborting, SHALL leave the view active and the buffer unchanged. Once every question is answered `yes`, the owned buffers SHALL be killed and the view it was opened from SHALL be active again exactly as it was. `q` (or the view's quit key) SHALL exit.

#### Scenario: Exit with an edited owned buffer, declined
- **GIVEN** the diff view visited `b.rs` and it has unsaved edits
- **WHEN** `q` is typed and `Buffer b.rs modified; kill anyway? ` answered `no`
- **THEN** the view is still active and `b.rs` still has its edits

#### Scenario: Exit with an edited owned buffer, confirmed
- **GIVEN** the diff view visited `b.rs` and it has unsaved edits
- **WHEN** `q` is typed and `yes` answered
- **THEN** the editing view is back as it was and no buffer visits `b.rs`

### Requirement: C-g exits a temporary view
Outside the minibuffer, `C-g` in a temporary view SHALL exit it as `q` does when no region is active; with a region active, it SHALL only deactivate the region.

#### Scenario: C-g with a region
- **GIVEN** a temporary view with an active region
- **WHEN** `C-g` is typed twice
- **THEN** the first deactivates the region and the second exits the view

### Requirement: Commands that exit and then act
A temporary view's command that leads somewhere (switching workspace from the workspace list, showing a session from the sessions list, visiting the diff's file) SHALL exit the view first, asking about modified owned buffers, and act only once the exit completes. The exit SHALL neither ask about nor kill a buffer the act shows, which SHALL stop being owned by the view once the exit completes; a declined exit SHALL leave it owned.

#### Scenario: Visiting a file the diff view opened
- **GIVEN** the diff view visited `b.rs`, which has unsaved edits
- **WHEN** the file at point is visited
- **THEN** the editing view is back, its selected window shows `b.rs` with its edits at point's line, and nothing was asked

### Requirement: Switching workspace keeps a temporary view
Switching workspace while a temporary view is active SHALL keep the view active in its workspace. Showing that workspace again SHALL show the view as it was.

#### Scenario: Away and back
- **GIVEN** workspace `a` shows the diff view
- **WHEN** workspace `b` is switched to, then `a`
- **THEN** `a` shows the diff view with its windows and point

### Requirement: Outside events take precedence
When a notification is clicked, a server edit opens its file, or an answer to something started before the active temporary view opened shows a buffer, the workspace SHALL be switched to as before, and its view holding that buffer, else its editing view, SHALL become active before the buffer is shown. A temporary view left this way SHALL be suspended: kept with its windows, owned buffers and state, and not shown.

#### Scenario: A notification from another workspace
- **GIVEN** workspace `b` shows the diff view and `a` is current
- **WHEN** a notification for `b`'s session buffer is clicked
- **THEN** `b` is current, its editing view is active showing the session, and `b`'s diff view is suspended with its owned buffers

### Requirement: A suspended view comes back
Running the opening command of a workspace's suspended temporary view (`diff-status`, `workspace-list`, `agent-sessions`) SHALL make that view active again with its windows and point instead of making a new one; the view SHALL then refresh as the command does when run inside it. A workspace SHALL hold at most one temporary view of each kind. Killing a workspace SHALL kill its views and their owned buffers, as it kills its other buffers.

#### Scenario: Back to a suspended diff view
- **GIVEN** a notification suspended the diff view with point on `c.rs`'s row
- **WHEN** `diff-status` runs
- **THEN** the diff view is active again with point on `c.rs`'s row

### Requirement: The lobby is a workspace-list view
With no workspace, the frame SHALL show the lobby: a workspace-list view owned by no workspace, with no view to return to. Exiting it SHALL do nothing. The commands that make a workspace from the lobby SHALL NOT be refused there; they SHALL replace the lobby with the new workspace's editing view and kill its list.

#### Scenario: Quit keeps the lobby
- **GIVEN** the lobby
- **WHEN** `q` or `C-g` is typed
- **THEN** the lobby list is still shown and no workspace exists

#### Scenario: find-file leaves the lobby
- **GIVEN** the lobby
- **WHEN** `C-x C-f` visits a file
- **THEN** a workspace is current, its editing view shows the file, and no `*Workspaces*` buffer exists
