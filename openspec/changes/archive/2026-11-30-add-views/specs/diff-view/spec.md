# Spec Delta

## MODIFIED Requirements

### Requirement: The view replaces and restores the workspace's layout
`diff-status` SHALL open the diff view, a temporary view (see `views`), with two side-by-side windows: the workspace's changed-file list on the left, about a third of the frame wide and selected, and a window on the right that shows no buffer of the editing view until a file's diff is shown there. Exiting the view (`q` in the list, `C-c q` in either window, `C-g`) SHALL exit it as a temporary view exits, killing the list, the buffers holding an index text or why a file has no diff, and the file buffers the view visited; file buffers that were open before SHALL stay. Running `diff-status` while the view is open SHALL select the list's window; while it is suspended, it SHALL make it active again. `diff-status` over a revisions diff, and `diff-revisions` over a status diff, SHALL replace the list inside the same view rather than exit it. The command SHALL refuse in the minibuffer and in the lobby.

#### Scenario: Whatever the layout was
- **GIVEN** a workspace split into three windows
- **WHEN** `diff-status` runs
- **THEN** the frame shows two windows, the list left and selected

#### Scenario: Quitting restores the layout
- **WHEN** the view is quit from either window
- **THEN** the three windows come back with their buffers and the selected window, the list buffer is gone and every buffer open before the view stays open

#### Scenario: Running it again selects the list
- **GIVEN** the view is open with the right window selected
- **WHEN** `diff-status` runs again
- **THEN** the list's window is selected and the layout is unchanged

#### Scenario: The other diff replaces the list
- **GIVEN** the view shows the status diff
- **WHEN** `diff-revisions` runs and is answered
- **THEN** the same view shows the revisions list in the list's window, the status list is gone and nothing was asked about modified files

### Requirement: One mode line under both windows
The list's window SHALL draw no mode line, and the diff window's mode line SHALL span from the list's left edge to its own right edge, drawn active while either window is selected.

#### Scenario: One mode line
- **WHEN** the view is open
- **THEN** the frame draws one mode line, starting at the frame's left edge, for the right window's buffer

### Requirement: Key hints in either window
The echo line SHALL show the view's key hints while the list or the diff window is selected and no message or minibuffer is showing, with the keys bound in that window; two keys sharing a prefix SHALL read as one, `C-c n/p`.

#### Scenario: Hints in the diff window
- **WHEN** the diff window is selected
- **THEN** the echo line shows `C-c n/p` for changes, `C-c RET` for visit and `C-c q` for quit

#### Scenario: Hints in the list
- **WHEN** the list is selected
- **THEN** the echo line shows `RET` for visit and `q` for quit

## ADDED Requirements

### Requirement: Visiting the file at point
`RET` in the list and `C-c RET` in the diff window (`diff-visit`) SHALL exit the view as commands that exit and then act do, then show the shown diff's file in the restored selected window with point where it was in the diff window; for a `Staged` diff the file is visited and point goes to the same line and column. A file buffer the view visited SHALL stay open with its edits. With no diff shown, `diff-visit` SHALL only exit the view.

#### Scenario: Visit with unsaved edits
- **GIVEN** an edited, unsaved `Changes` diff of a file the view visited, with point on line 3
- **WHEN** `C-c RET` is pressed
- **THEN** the layout is restored, its selected window shows the file's buffer with point on line 3, the buffer is still modified, and nothing was asked

#### Scenario: C-g no longer visits
- **GIVEN** a `Changes` diff is shown with the diff window selected
- **WHEN** `C-g` is pressed with no region active
- **THEN** the layout is restored with the buffer it had selected, not the diff's file

## REMOVED Requirements

### Requirement: Quitting to the file
**Reason**: `C-g` now exits and restores the layout, as it does in every temporary view.
**Migration**: Use `RET` in the list or `C-c RET` in the diff window to visit the file at point; see "Visiting the file at point".

### Requirement: Other commands leave the view first
**Reason**: A temporary view refuses commands that would show another buffer or change its window tree instead of quitting first (see `views`).
**Migration**: Exit the view with `q` or `C-g`, then run the command; outside events suspend the view as `views` says.
