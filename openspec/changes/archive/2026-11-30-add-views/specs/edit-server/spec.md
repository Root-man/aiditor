# Spec Delta

## MODIFIED Requirements

### Requirement: Where the files show
Once every file is open, the terminal's workspace SHALL make its editing view active, suspending a temporary view as `views` says, and the first file SHALL be shown in that view's window showing the terminal, selected when the workspace is current, or else in its selected window. A file with a line, and optionally a column, both from 1, SHALL have point there. When the terminal's workspace isn't current, the echo area SHALL say that an edit waits there.

#### Scenario: Another workspace
- **WHEN** a client's terminal belongs to a workspace that isn't current
- **THEN** the current windows don't change and the echo area names the file and the workspace

#### Scenario: Over a temporary view
- **GIVEN** the current workspace shows the diff view and its editing view has a window on the client's terminal
- **WHEN** a request for that terminal opens `COMMIT_EDITMSG`
- **THEN** the editing view is active, its terminal window shows `COMMIT_EDITMSG` selected, and the diff view is suspended
