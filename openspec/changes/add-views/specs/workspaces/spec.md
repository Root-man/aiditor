# Spec Delta

## MODIFIED Requirements

### Requirement: Every buffer belongs to one workspace
Every buffer made while a workspace is current SHALL belong to that workspace, and keep that owner for its lifetime. A buffer a temporary view makes or visits SHALL also belong to that view until the view exits or an act of the view takes it over (see `views`). `*Messages*` and the lobby's `*Workspaces*` SHALL belong to no workspace.

#### Scenario: A file buffer is owned by the current workspace
- **WHEN** a new workspace is made and a file is visited in it
- **THEN** the file's buffer belongs to the new workspace

#### Scenario: Messages is global
- **WHEN** a message is logged while any workspace is current, or in the lobby
- **THEN** `*Messages*` belongs to no workspace

#### Scenario: A view's list belongs to the view too
- **WHEN** `workspace-list` runs in workspace `a`
- **THEN** its `*Workspaces*` buffer belongs to `a` and to the workspace list view

### Requirement: Each workspace keeps its own window configuration
Each workspace SHALL have its own views (see `views`), each with its own window configuration: the split tree, each window's buffer, point, mark and scroll position, and the selected window, and which view is active. Switching to another workspace SHALL show that workspace's active view as it was when the workspace was last current. Changes made to windows while one workspace is current SHALL NOT change another workspace's configuration.

#### Scenario: Switching away and back restores the layout
- **WHEN** a workspace is split into two windows on different buffers with points moved, another workspace is switched to, and the first is switched back to
- **THEN** the first workspace shows the same two windows in the same split, each on its buffer at its point, with the same window selected

#### Scenario: Another workspace's splits are its own
- **WHEN** workspace `a` has two windows and workspace `b` three, and `C-x 1` is typed in `a`
- **THEN** switching to `b` shows its three windows, and switching back to `a` shows its one window

#### Scenario: Points follow edits made while away
- **WHEN** a workspace's window shows a buffer with point after some text, another workspace is switched to, and text is inserted before that point while the other workspace is current
- **THEN** switching back shows point after the same text, moved by the insertion

#### Scenario: A workspace's active view travels with it
- **WHEN** workspace `a` shows the diff view, `b` is switched to, and `a` is switched back to
- **THEN** `a` shows the diff view as it was

### Requirement: List the workspaces
`workspace-list` (`C-x t l`, also through `M-x`) SHALL open the workspace list, a temporary view (see `views`) whose one window shows a read-only `*Workspaces*` buffer the view owns, showing every project and live workspace in a project → workspace → buffers tree. Projects SHALL be grouped by identity, in order of their first workspace's creation, with workspaces in creation order within each group. Each project heading SHALL show its name and primary root, including when names are unique. Each workspace row SHALL show its name, with the current workspace marked `*`. Beneath each workspace, the tree SHALL show its owned file buffers, terminal buffers and registered agent-session buffers, sorted by buffer name, leaving out buffers owned by a view. Scratch, agent stderr, arbitrary fileless/internal buffers, workspace-list buffers themselves and the global `*Messages*` SHALL be omitted from the owned-buffer branches. Projects with no workspace SHALL follow populated projects, sorted by name, and show `no workspaces`.

The list SHALL be an on-demand snapshot, refreshed whenever `workspace-list` or `g` is run in it; running `workspace-list` while the workspace's list is suspended SHALL make it active again and refresh it. It SHALL be read-only, fileless and unmodified, and opening or refreshing it SHALL retain all user buffer contents. Initial opening SHALL place selection on the current workspace's row. Refresh SHALL preserve point by stable project, workspace or buffer identity. A missing or hidden target SHALL fall back to its visible owning workspace/project, then the current workspace or its project. Exact targets SHALL retain their character column, clamped to the new row, while fallback rows SHALL select their name. Existing scroll position SHALL remain until ordinary scrolling needs to expose point. Each snapshot row SHALL occupy one visual row before width fitting and scrolling, regardless of font size, window width or the ordinary buffer wrapping toggle. It SHALL use the ordinary buffer display, scrolling and read-only behavior.

#### Scenario: Two workspaces
- **GIVEN** workspaces `a` on `p` and `b` on `q` exist and `b` is current
- **WHEN** `C-x t l` is typed
- **THEN** the frame shows one window on the list, with `a` under `p` and `*b` under `q`, the current workspace's owned buffers beneath it and the other workspace folded

#### Scenario: Project, workspace and buffer hierarchy
- **GIVEN** workspaces `a` and `b` belong to project `p`, workspace `c` belongs to project `q`, each has a scratch buffer, and `b` also owns `notes.txt`
- **WHEN** `b` runs `C-x t l`
- **THEN** the selected read-only buffer shows project `p` with children `a` and `*b`, `notes.txt` under `b`, project `q` with child `c`, and no scratch rows

#### Scenario: Refresh an existing list
- **GIVEN** a workspace has opened its list and a buffer has since been opened or killed in another workspace
- **WHEN** `g` or `workspace-list` runs in the list
- **THEN** the same list buffer shows the current workspace and buffer inventory

#### Scenario: Separate projects with equal names
- **GIVEN** two distinct projects named `app` have different primary roots and each has a workspace
- **WHEN** the list is opened
- **THEN** separate `app` headings include their primary roots and each workspace appears under its actual project

#### Scenario: Buffer ownership remains clear
- **GIVEN** two workspaces visit the same file and `*Messages*` and a hidden preview buffer exist
- **WHEN** the list is opened and both workspaces are unfolded
- **THEN** each file buffer appears beneath its owner under its actual workspace, and the owned-buffer branches contain only listed workspace buffers other than the list itself

#### Scenario: Empty projects follow populated projects
- **GIVEN** projects `zeta` and `alpha` have no workspace and project `p` has one
- **WHEN** the list is opened
- **THEN** `p` appears first, followed by `alpha` and `zeta`, each showing its primary root and `no workspaces`

#### Scenario: Only user buffer kinds contribute to inventory
- **GIVEN** a workspace owns files, a terminal, registered sessions, scratch, agent stderr, arbitrary fileless buffers, a file buffer a suspended diff view visited, and Messages
- **WHEN** its list is opened or refreshed
- **THEN** only its files not owned by a view, its terminal and registered sessions appear and contribute to buffer/unsaved counts, using type and registered identity rather than names

#### Scenario: Refresh preserves each window's target
- **GIVEN** the list's point is on a project, workspace or buffer row and preceding rows are reordered or added
- **WHEN** `g` refreshes the snapshot
- **THEN** point keeps its target identity and column, folds remain, and new inventory is shown

#### Scenario: Removed selected buffer or workspace
- **GIVEN** a selected snapshot buffer or workspace no longer exists
- **WHEN** the list is refreshed
- **THEN** point falls back to its visible owning workspace/project, or the current workspace/project if those ancestors disappeared

#### Scenario: Fitted rows do not become wrapped fragments
- **GIVEN** a list with long project roots, names and statuses, with ordinary wrapping enabled or disabled
- **WHEN** the font size or frame width changes and point moves through a short viewport
- **THEN** every visible snapshot row has exactly one display row, displayed row numbers remain contiguous, point stays within the viewport, and ordinary file/session wrapping remains available

#### Scenario: Opened from a split
- **GIVEN** the editing view has three windows
- **WHEN** the list is opened and then dismissed with `q`
- **THEN** the list took the whole frame, and the three windows are back as they were

### Requirement: Only workspace rows activate in the workspace list
In the workspace list, `n`/`p`, `C-n`/`C-p` and the down/up arrows SHALL move selection among visible project and workspace rows, skipping hidden children, blank and buffer rows and stopping at the first or last selectable row. `RET` on a workspace row SHALL exit the list as commands that exit and then act do, then switch to that workspace using its active view. Choosing the current workspace SHALL simply exit the list. `RET` on a project row SHALL exit the list and run project-switch semantics for that project identity: show its most recently shown workspace, or create one when none exists. Buffer rows SHALL be informational: `RET` on one SHALL keep the list active and report `Select a project or workspace row`. Navigation from such a row SHALL select the next or previous selectable row in the requested direction, clamping to an end row when necessary. `q` or `C-g` SHALL exit the list, restoring the view it was opened from. The list SHALL NOT provide individual buffer activation or destructive workspace actions.

#### Scenario: Navigate only workspaces
- **GIVEN** two adjacent workspace rows within one project, separated by their buffer children
- **WHEN** the user moves forward from the first workspace or backward from the second with `n`/`p`, `C-n`/`C-p` or arrows
- **THEN** selection moves directly to the adjacent workspace, skipping its informational buffer rows

#### Scenario: Enter switches the entire workspace
- **GIVEN** workspace `a` shows the list and workspace `b` has a saved two-window layout
- **WHEN** the user selects `b` and presses `RET`
- **THEN** `b` becomes active with its saved layout, selected buffer and point, and `a`'s list has exited, so `a` shows its editing view when switched back to

#### Scenario: An informational row cannot activate
- **GIVEN** ordinary point movement has placed point on a buffer row
- **WHEN** the user presses `RET`
- **THEN** the current workspace and list stay visible and the echo area says `Select a project or workspace row`

#### Scenario: Dismiss or choose the current workspace
- **GIVEN** the current workspace's editing view has two windows and the list is open
- **WHEN** the user presses `q`, `C-g`, or `RET` on the current workspace row
- **THEN** the list buffer is gone and the editing view's two windows are back as they were

#### Scenario: A workspace disappeared after the snapshot
- **GIVEN** a list contains a workspace that has since been killed
- **WHEN** that stale row is activated
- **THEN** the editor reports `No such workspace` and leaves the current workspace and list available

#### Scenario: Navigate projects and workspaces
- **GIVEN** a tree with several project headings, workspace rows and buffer children
- **WHEN** the user presses `n`, `p`, `C-n`, `C-p` or the arrow keys
- **THEN** selection moves between visible project and workspace rows, skipping hidden children, blank and buffer rows and stopping at either end

#### Scenario: Project activation reuses its most recent workspace
- **GIVEN** project `p` has workspaces `a` and `b`, `a` was most recently shown, and another project is current
- **WHEN** the user selects project `p` and presses `RET`
- **THEN** `a` is shown with its saved layout and the invoking list has exited

#### Scenario: Project activation creates its first workspace
- **GIVEN** a listed project has no workspace
- **WHEN** the user selects that project and presses `RET`
- **THEN** a new workspace bound to that project is shown with its scratch buffer and the invoking list has exited

### Requirement: Workspace list fits each window
The workspace list SHALL fit its rows to its window's current text width, which is the frame's. Narrow frames SHALL omit workspace and buffer where columns before shortening names, collapse state words to glyphs in the same status faces, and retain project primary roots. Long names SHALL end in `…`; project roots SHALL lose their start to `…`, sharing available room with their names by the shared mode-line fitting rule. Existing fold markers, indentation, current marker and selected-row decoration SHALL remain. At extreme widths all row text SHALL stay within the available columns.

The list mode line SHALL omit inventory counts as a whole before shortening its name, retaining the selectable position using the shared mode-line fitting rules. Widening SHALL restore omitted details. Fitting SHALL run on width changes without refreshing inventory, state or folds, mutating snapshot text, or changing navigation/activation identities.

#### Scenario: Half of a 900px frame
- **GIVEN** a workspace list in a frame 450px wide, half of 900px, containing project roots, a long current workspace name and active states
- **WHEN** its window is drawn
- **THEN** it shows project roots, names ending in ellipsis when needed, state glyphs, selected/current decoration and a mode line with its name and selectable position

#### Scenario: Resize a retained snapshot
- **GIVEN** a list with folded rows, a selected workspace and metadata captured before an underlying buffer changes
- **WHEN** the frame narrows and widens without refreshing
- **THEN** rows refit and restore details from the same snapshot while folds, selection and inventory remain unchanged

#### Scenario: Different widths for the same list
- **GIVEN** the same list snapshot
- **WHEN** it is drawn in a 1440px frame and then in a 450px frame
- **THEN** each width fits its own rows and mode line, and the snapshot text and selection are unchanged

#### Scenario: Very small widths
- **GIVEN** long Unicode names, project roots and multiple buffer states
- **WHEN** the list is rendered at several widths down to zero columns
- **THEN** each row fits its columns, shortening names at the end and roots at the start wherever room permits

### Requirement: The lobby has no workspace
The lobby SHALL be the state with no workspace. It SHALL show a workspace-list view (see `views`) owned by no workspace, whose one window shows a read-only, fileless `*Workspaces*` list. The workspace modeline SHALL show no workspace, and the mode line SHALL show no project or `[unwatched]` label. Leaving the lobby by making a workspace SHALL kill the lobby list and show the new workspace's editing view. Returning to the lobby SHALL show a fresh list. `*Messages*` SHALL be kept in both directions.

#### Scenario: Leaving the lobby
- **GIVEN** the lobby and a saved project `app`
- **WHEN** `C-x p p app RET` is typed
- **THEN** a workspace on `app` is current, showing its `*scratch*` in one window, and no `*Workspaces*` buffer exists

#### Scenario: Messages survives the lobby
- **GIVEN** a message was logged in the lobby
- **WHEN** a workspace is made and later killed as the last one
- **THEN** `*Messages*` holds the message both times
