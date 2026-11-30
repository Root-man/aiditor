# Spec Delta

## MODIFIED Requirements

### Requirement: The sessions buffer
`agent-sessions` SHALL open the sessions list, a temporary view (see `views`) whose one window shows a buffer named `*Sessions*<<workspace>>`, made unique, read-only, owned by the current workspace and by the view, in `agent-sessions-mode`. Running `agent-sessions` in the open list SHALL rebuild that buffer, and running it while the workspace's list is suspended SHALL make the list active again and rebuild it. It SHALL have no header line: it SHALL start, for each agent in registry order that hasn't answered, with `Listing <agent>...` and for each agent whose answer is an error, with `<agent>: <error>` on one line, then a blank line when any such line was shown and a group follows, then the groups of session rows. When every agent answered and no session was listed, a `No sessions` line SHALL take the groups' place.

#### Scenario: Waiting for answers
- **WHEN** `agent-sessions` runs with agents `claude` and `codex` registered and no answer yet
- **THEN** the buffer reads `Listing claude...` and `Listing codex...`, and is read-only

#### Scenario: An error takes the place of the agent's rows
- **WHEN** `codex` answers with an error `codex can't list sessions` and `claude` with one session
- **THEN** the buffer shows `codex: codex can't list sessions`, a blank line and a group holding the `claude` session only

#### Scenario: Full frame from a split
- **GIVEN** the editing view has two windows
- **WHEN** `agent-sessions` runs and `q` is typed
- **THEN** the list took the whole frame, and the two windows are back as they were

### Requirement: Moving, switching and quitting
`n`, `C-n` and `<down>` SHALL move point to the next heading or session row and `p`, `C-p` and `<up>` to the previous one, staying on the last or first at the ends; with none they SHALL fail with `No sessions listed`. Point SHALL land, by a move or a rebuild, on a heading's name (column 2) or a row's title (column 4). Whenever point lands on the first heading or the first session row, by a move or a rebuild, the windows showing it SHALL show the buffer from its first line, so the lines above it are never out of reach. `RET` on the row of a session open in the editor SHALL exit the list as commands that exit and then act do, then show that session's buffer in the restored selected window, switching first to the workspace that owns it if it's another. `RET` on a row not open SHALL load its session with its agent into a new session buffer of the current workspace, keeping the list active; once loaded, the session SHALL be shown as `RET` on an open row shows it when the list is still active, or as an outside event (see `views`) otherwise. On a `○ loading` row `RET` SHALL echo `Loading <agent> session...` and do nothing else; elsewhere, headings included, it SHALL fail with `Select a session row`. `q` and `C-g` SHALL exit the list, killing the sessions buffer.

#### Scenario: RET on an open session
- **WHEN** point is on the row of a session open in the editor and `RET` is pressed
- **THEN** the list has exited and the restored selected window shows that session's buffer

#### Scenario: RET on a session not open
- **WHEN** point is on the `claude` row of session `c2`, which isn't open, and `RET` is pressed
- **THEN** `claude` is spawned to load `c2` in the project's primary repo, the sessions list stays active, the echo area shows `Loading claude session...`, and the `c2` row shows `○ loading` until the load answers; then the list exits and the selected window shows `c2`'s buffer

#### Scenario: RET again while loading
- **WHEN** `RET` is pressed on a `○ loading` row
- **THEN** the echo area shows `Loading claude session...`, the sessions buffer stays shown and nothing else is spawned

#### Scenario: The header shows again at the first row
- **WHEN** a 5-line window is scrolled down a long list, and then `p` is pressed until point is on the first heading, or `g` is pressed and the answers put point on the first session row
- **THEN** the window's first line is the buffer's first line

#### Scenario: Moving and quitting
- **WHEN** the list has a Today heading over two rows and a Yesterday heading over one, point is on the first row, and `n`, `n`, `n`, `n`, `p` are pressed, then `q`
- **THEN** point visits the second row's title, the Yesterday heading's name, the Yesterday row's title, stays there, and is on the Yesterday heading's name before `q`; after `q` the sessions buffer no longer exists
