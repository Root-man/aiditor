# diff-view Specification

## Purpose
The diff view: a temporary full-frame layout of the current workspace listing the changed files of every root beside a window for their diff.

## Requirements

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

### Requirement: The list shows each root's staged and unstaged files
The list SHALL ask git status for every root of the workspace's project, in the project's order, and show `Reading status...` until the answer. Each git root SHALL be a bold heading with its directory's name and `⎇ <branch>` in the branch face, after a fold mark (`▾` open, `▸` folded) when it has files, followed by a `Staged` group (files with a staged change) and a `Changes` group (files with an unstaged change, untracked included), each heading a fold mark, the name in the group face and its count right-aligned in a column 3 digits wide, so that counts line up, and each file a row with its status letter in the change's face and its path relative to the root, its directory part dim. A file staged and changed again SHALL be listed in both groups. A group without files SHALL be left out; a root with no changes SHALL say `No changes`, a root outside a repository `not a git repository`, and a git failure its error on one line. Roots SHALL be separated by a blank line. The list SHALL never wrap: a file row wider than its window SHALL have its path cut from the left, starting with `…`. The row of point SHALL be in `hl-line` whether or not the list's window is selected.

#### Scenario: Two roots on different branches
- **GIVEN** a project whose two roots are repositories on branches `main` and `topic`, each with a changed file
- **WHEN** the answer arrives
- **THEN** each file is listed under its own root's heading, which names that root's branch

#### Scenario: Staged and changed again
- **WHEN** a file's change is staged and it is changed again
- **THEN** it is listed under both `Staged` and `Changes`

#### Scenario: Clean and non-git roots
- **WHEN** one root has no changes and another is not a repository
- **THEN** the first says `No changes` and the second `not a git repository`, and neither has a fold mark

#### Scenario: A long path
- **WHEN** a file's row is wider than the list's window
- **THEN** its path starts with `…` and ends with the file's name, and the row fills the window

#### Scenario: The shown file stays marked
- **WHEN** the diff window is selected
- **THEN** the shown file's row in the list is in `hl-line`

#### Scenario: Counts line up
- **GIVEN** a `Staged` group of 1 file and a `Changes` group of 120 files
- **WHEN** the list is shown
- **THEN** the last digit of both counts is in the same column

### Requirement: The list changes only on refresh
The list's rows SHALL change only when refreshed with `g` in the list or `C-c g` in either window, when `TAB` folds or unfolds a root or a group, or when a stage, unstage or discard from the list succeeds, which refreshes it; changes on disk SHALL NOT change it. A refresh SHALL keep point on the row of the file (or heading) it was on when that row is still listed, else on the nearest file that was listed after it and still is, else the nearest before it, else the first file. A refresh SHALL ask the shown diff again. Motion, search and copying SHALL work as in any read-only buffer.

#### Scenario: Refresh keeps point on its file
- **GIVEN** point on a file's row and a new file changed that sorts before it
- **WHEN** the list is refreshed
- **THEN** point is on the same file's row, one line lower

#### Scenario: No refresh, no change
- **WHEN** a file changes on disk and the list is not refreshed
- **THEN** the list's text is unchanged

#### Scenario: A row that left
- **GIVEN** point on the first of two files under `Changes`
- **WHEN** the list is refreshed and that file is no longer under `Changes`
- **THEN** point is on the second file's row

### Requirement: One mode line under both windows
The list's window SHALL draw no mode line, and the diff window's mode line SHALL span from the list's left edge to its own right edge, drawn active while either window is selected.

#### Scenario: One mode line
- **WHEN** the view is open
- **THEN** the frame draws one mode line, starting at the frame's left edge, for the right window's buffer

### Requirement: The file at point is shown as an inline diff
While the view is open, when point in the list rests on a file's row, the right window SHALL show that file's diff. For a file under `Changes` the old side SHALL be the index and the new side the file's own buffer, visited if it isn't open, editable and saved as anywhere else. For a file under `Staged` the old side SHALL be `HEAD` and the new side a read-only buffer holding the index text. The new side's lines SHALL be the buffer's; each run of removed lines SHALL be drawn as rows above the line that replaced them (after the last line when they ended the file), on the removed face's background with no line number. Added and changed lines SHALL be drawn on the added face's background. The gutter SHALL number the new side, the index text's buffer included, and SHALL have a sign column between the numbers and the text: `+` in the added face on an added line's first row, `-` in the removed face on a removed row's first row, blank elsewhere. When a file's diff first arrives, point in the diff window SHALL go to the start of its first change, its line centred only if it isn't shown; later re-diffs SHALL leave point where it is. Moving point onto another file SHALL show that file's diff; a row that is not a file SHALL leave the shown diff. An untracked file SHALL show as all added and a deleted one as all removed. A binary, non-UTF-8 or unreadable file SHALL show a one-line reason instead.

#### Scenario: A changed file
- **GIVEN** a file whose index text is `a b c` (one per line) and whose working tree is `a B c d`
- **WHEN** point moves onto it under `Changes`
- **THEN** the right window shows the file's buffer with a removed row `b` signed `-` and unnumbered above `B`, and `B` and `d` signed `+` on the added background

#### Scenario: Staged and unstaged are two diffs
- **GIVEN** a file staged and changed again
- **WHEN** point moves from its `Staged` row to its `Changes` row
- **THEN** the first shows `HEAD` → index over a read-only buffer and the second index → working tree over the file's buffer

#### Scenario: A binary file
- **WHEN** point moves onto a binary file
- **THEN** the right window shows why it has no diff, on one line

#### Scenario: Opening on the first change
- **GIVEN** a file whose first change is on line 40
- **WHEN** its diff is shown
- **THEN** point in the diff window is on line 40, and typing elsewhere afterwards does not move it back

#### Scenario: Point on an added line
- **WHEN** point is on an added line
- **THEN** the line keeps the added background over `hl-line`

### Requirement: The diff follows edits of its buffer
The view SHALL hold the old side's text. 50 ms after the last edit or revert of the shown buffer, the diff SHALL be worked out again off the core thread and the rows and marks redrawn; an answer for an earlier text SHALL be dropped. Typing in a `Changes` diff SHALL edit the file's buffer, and a `Staged` diff SHALL refuse edits as read-only. Quitting the view SHALL leave the file's buffer open with its edits, modified if unsaved. A file changed on disk while its unmodified buffer is shown SHALL revert as any buffer does, and the diff SHALL follow.

#### Scenario: Typing
- **WHEN** a line is typed into a `Changes` diff and 50 ms pass
- **THEN** the new line is marked added and the rows sit where the diff puts them

#### Scenario: A stale answer
- **WHEN** an answer arrives for a text that has since been edited again
- **THEN** it is dropped and the next answer is drawn

### Requirement: Moving between changes and files
`C-c n` and `C-c p` in the diff window, and `n` and `p` in the list, SHALL move point in the diff window to the start of the next or previous change; at the last or first change they SHALL say `No next change` or `No previous change` and not move. `C-c f` and `C-c b` in the diff window, and `f` and `b` in the list, SHALL move the list's point to the next or previous file, showing its diff, and say `No next file` or `No previous file` at the ends.

#### Scenario: Stepping through changes
- **GIVEN** a diff with two changes and point above both
- **WHEN** next change runs three times
- **THEN** point stops at the first change, then the second, then says `No next change`

### Requirement: Copying a change's removed lines
`C-c w` in the diff window, and `w` in the list, SHALL put the removed lines of the change point is in on the kill ring, each ending in a newline; a change point is in includes the line its removed rows sit above. With no removed lines there it SHALL say `No removed lines here`.

#### Scenario: Copying
- **WHEN** point is on a changed line whose old text was `b`
- **THEN** copying puts `b` and a newline on the kill ring

### Requirement: The diff's mode line
The mode line under the view, while the diff window shows the shown diff's buffer, SHALL show what the buffer's mode line shows (the file, its root when the project has several, the modified mark), then the added and removed line counts as `+<added> −<removed>` and the sides compared (`HEAD → index` or `index → working tree`); on its right, after the branch (named for a `Staged` diff's index text too, which has no file) and before point's position, `change <i>/<n>` when point is in a change, else `<n> changes` (`1 change` for one).

#### Scenario: Counts and position
- **GIVEN** a diff adding 2 lines and removing 1 in two changes, point in the second
- **THEN** the mode line shows `+2 −1`, `index → working tree` and `change 2/2`, the last just before point's line and column

### Requirement: The diff is highlighted as the file is
The diff view SHALL highlight code as the file's own buffer would. Unchanged and added lines SHALL carry the faces the new side's buffer gives them; the read-only buffer holding a `Staged` diff's index text SHALL take the file's grammar. Removed rows SHALL take their faces from a parse of the whole old text with the file's grammar, so a removed line inside a multi-line string or comment is coloured as one; old text over the size limit SHALL be parsed off the core thread, its rows plain until the parse arrives. Rows SHALL follow a theme change. A file in a language without a grammar SHALL show plain text on the diff backgrounds.

#### Scenario: Old and new tokenise differently
- **GIVEN** a Rust file whose old text opens a block comment that the new text deleted
- **WHEN** its diff is shown
- **THEN** a removed line from inside the old comment has the comment face, and the same text on the new side has code faces

#### Scenario: A staged diff
- **WHEN** a Rust file's `Staged` diff is shown
- **THEN** its index buffer's keywords have the keyword face

#### Scenario: A large old side
- **GIVEN** old text over the size limit
- **WHEN** its diff is shown
- **THEN** its removed rows are plain until the parse arrives, then coloured

#### Scenario: No grammar
- **WHEN** the diff of a file with no known language is shown
- **THEN** removed rows are plain text on the removed background

### Requirement: Folding a root
`TAB` in the list on a root's heading SHALL fold that root, hiding its groups and files and showing `▸`, or unfold it, with point staying on the heading. A refresh SHALL keep the folded roots folded. A root without files SHALL not fold.

#### Scenario: Fold and refresh
- **GIVEN** point on a root's heading
- **WHEN** `TAB` is pressed and the list is refreshed
- **THEN** the root's heading shows `▸`, its groups and files are hidden, and point is on the heading

### Requirement: Key hints in either window
The echo line SHALL show the view's key hints while the list or the diff window is selected and no message or minibuffer is showing, with the keys bound in that window; two keys sharing a prefix SHALL read as one, `C-c n/p`.

#### Scenario: Hints in the diff window
- **WHEN** the diff window is selected
- **THEN** the echo line shows `C-c n/p` for changes, `C-c RET` for visit and `C-c q` for quit

#### Scenario: Hints in the list
- **WHEN** the list is selected
- **THEN** the echo line shows `RET` for visit and `q` for quit

### Requirement: Folding a group
`TAB` in the list on a `Staged` or `Changes` heading, or on a file under it, SHALL fold that group, hiding its files and showing `▸` before its name with its count kept, or unfold it, and SHALL move point to the group's heading. The other group SHALL stay as it was. A refresh SHALL keep folded groups folded; a folded group whose root is folded SHALL be folded again when the root unfolds.

#### Scenario: Fold one group
- **GIVEN** a root with `Staged` and `Changes` files and point on a file under `Changes`
- **WHEN** `TAB` is pressed
- **THEN** `Changes` shows `▸` and its count, its files are hidden, `Staged` and its files are still shown, and point is on the `Changes` heading

#### Scenario: Group fold survives a refresh
- **GIVEN** a folded `Changes` group
- **WHEN** the list is refreshed
- **THEN** `Changes` is still folded

### Requirement: Staging, unstaging and discarding from the list
In the list, `s` (`diff-stage`) SHALL stage, `u` (`diff-unstage`) SHALL unstage and `k` (`diff-discard`) SHALL discard what point is on: a file's row acts on that file in its group, a `Staged` or `Changes` heading on every file under it, and a root heading on every file of the root. Staging SHALL take the `Changes` files, unstaging the `Staged` files and their renames' old paths, and discarding SHALL restore each `Changes` file to the index's text, delete each untracked one, and unstage each `Staged` file, restoring before unstaging so a staged change is kept in the working tree. Before discarding any `Changes` file the view SHALL ask, answering `No` or `Yes`, a question naming the file, or the count, whose changes are lost and the untracked files deleted; only `Yes` goes ahead. Staging or discarding a `Changes` file whose buffer has unsaved edits SHALL be refused, echoing `Save <path> first` or `<path> has unsaved edits`, with git not run. An action with nothing to act on SHALL echo `Nothing to stage`, `Nothing to unstage` or `Nothing to discard`. When git succeeds the list SHALL be refreshed; when it fails its message SHALL be echoed and the list left as it was. The list's key hints SHALL include `s/u` for stage/unstage and `k` for discard.

#### Scenario: Staging and unstaging a file
- **GIVEN** point on a modified file under `Changes`
- **WHEN** `s` is pressed and git succeeds
- **THEN** the list is refreshed and the file is listed under `Staged`; `u` on that row returns it to `Changes`

#### Scenario: A heading acts on every file under it
- **WHEN** `s` is pressed on a `Changes` heading with a modified, a deleted and an untracked file
- **THEN** all three are staged in one git run

#### Scenario: A staged rename unstages both paths
- **WHEN** `u` is pressed on a renamed file under `Staged`
- **THEN** git unstages its new and its old path

#### Scenario: Discard asks first
- **WHEN** `k` is pressed on a modified file under `Changes`
- **THEN** the minibuffer asks `Discard changes to <path>? `, and git runs only after `Yes`

#### Scenario: Discarding an untracked file says it is deleted
- **WHEN** `k` is pressed on an untracked file
- **THEN** the question is `Delete untracked <path>? `

#### Scenario: Discarding a staged file unstages it
- **WHEN** `k` is pressed on a file under `Staged`
- **THEN** it is unstaged without a question

#### Scenario: Discarding a root keeps its staged changes
- **GIVEN** a root with a file staged and changed again
- **WHEN** `k` is pressed on the root heading and answered `Yes`
- **THEN** git restores the file and then unstages it, leaving the staged text in the working tree

#### Scenario: Unsaved edits refuse
- **GIVEN** the buffer of a file under `Changes` has unsaved edits
- **WHEN** `s` is pressed on its row
- **THEN** `Save <path> first` is echoed and git is not run

#### Scenario: A failure leaves the list
- **WHEN** git fails with a message
- **THEN** the message is echoed and the list's text is unchanged

#### Scenario: The hints
- **WHEN** the list is selected
- **THEN** the echo line shows `s/u stage/unstage` and `k discard`

### Requirement: Staging, unstaging and discarding a change
In the diff window `C-c s` (`diff-stage`), `C-c u` (`diff-unstage`) and `C-c k` (`diff-discard`) SHALL act on the change at point, its new lines or the line its removed rows sit on; with the region active they SHALL act on the region's lines instead: the added lines it covers, a region ending at a line's start leaving that line out, and the removed rows of every change it touches. In the list window the same keys SHALL act on files as `s`, `u` and `k` do. Staging SHALL be refused in a `Staged` diff echoing `Already staged`, and unstaging in a `Changes` diff echoing `Not staged`; discarding in a `Staged` diff SHALL unstage. Staging SHALL put the chosen lines in the index and nothing else, and unstaging SHALL take them out of it, the working tree left as it is. A file added, deleted, untracked, renamed or copied on the diff's sides SHALL be staged or unstaged whole. Staging while the file's buffer has unsaved edits SHALL be refused, echoing `Save <path> first`, with git not run. Discarding in a `Changes` diff SHALL edit the file's buffer and not the disk: the chosen added lines SHALL go and the touched changes' removed lines SHALL come back, as one undo group, without a question, the buffer left unsaved. Point away from any change with no region SHALL echo `No change here`. The region SHALL be deactivated after the action. When git succeeds the list SHALL be refreshed; when it fails its message SHALL be echoed.

#### Scenario: Staging one change of several
- **GIVEN** a `Changes` diff with two changes
- **WHEN** `C-c s` is pressed on the first
- **THEN** the patch applied to the index holds the first change alone

#### Scenario: A region inside a change
- **GIVEN** a change adding three lines in place of one
- **WHEN** a region over the second added line is staged
- **THEN** the index takes the removed line out and that added line in, and not the other two

#### Scenario: Unstaging a change
- **WHEN** `C-c u` is pressed on a change in a `Staged` diff
- **THEN** the patch applied to the index puts that change back to `HEAD`'s text

#### Scenario: Discarding edits the buffer
- **WHEN** `C-c k` is pressed on a change in a `Changes` diff
- **THEN** the buffer holds the old side's text there, is unsaved, nothing runs git, and `C-/` brings the change back

#### Scenario: Unsaved edits refuse staging
- **GIVEN** the file's buffer has unsaved edits
- **WHEN** `C-c s` is pressed
- **THEN** `Save <path> first` is echoed and git is not run

#### Scenario: The wrong action for the diff
- **WHEN** `C-c s` is pressed in a `Staged` diff
- **THEN** `Already staged` is echoed

#### Scenario: An untracked file stages whole
- **WHEN** `C-c s` is pressed in an untracked file's diff
- **THEN** the file is staged as `s` in the list stages it

### Requirement: Point in the diff kept across a refresh
When the list is refreshed and point's row is still listed, point in the diff window SHALL stay on its line and column, clamped to the new text, instead of going to the first change.

#### Scenario: Staging keeps point near the change
- **GIVEN** point on the second of three changes of a `Changes` diff
- **WHEN** it is staged and the list refreshes with the file still changed
- **THEN** point is on the same line, not on the first change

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

### Requirement: One git update at a time
After `diff-stage`, `diff-unstage` or `diff-discard` sends git a step, from the list or from the diff window, the view SHALL be updating until git fails or the refreshed list arrives. While it is updating, these three commands SHALL do nothing but echo `Git is still updating`, in either window and for files or changes alike. A discard of a change, which edits the buffer and runs no git, SHALL be refused the same way. A failed update SHALL end the wait with git's message echoed, so the next command runs. A refresh with `g` SHALL NOT start the wait, and a refresh that brings the list in SHALL end it.

#### Scenario: A second stage while git runs
- **GIVEN** `s` was pressed on a file and git hasn't answered
- **WHEN** `s` is pressed on another file
- **THEN** `Git is still updating` is echoed and no second git step is sent

#### Scenario: Waiting for the refreshed list
- **GIVEN** git answered a stage with success and the refreshed status hasn't arrived
- **WHEN** `C-c s` is pressed on a change in the diff window
- **THEN** `Git is still updating` is echoed and no patch is built

#### Scenario: The refreshed list ends the wait
- **GIVEN** a stage succeeded
- **WHEN** the refreshed list arrives and `s` is pressed on another file
- **THEN** git is sent that file's stage

#### Scenario: A failure ends the wait
- **WHEN** git fails a stage with a message
- **THEN** the message is echoed and the next `s` sends git a step

#### Scenario: A refresh alone doesn't wait
- **GIVEN** `g` was pressed and its status hasn't arrived
- **WHEN** `s` is pressed on a file
- **THEN** git is sent that file's stage
