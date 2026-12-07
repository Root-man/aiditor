# Spec Delta

## ADDED Requirements

### Requirement: Left and right workspace
`workspace-left` (`C-x t <left>`) SHALL show the workspace left of the current one in the workspace modeline, which is creation order, and `workspace-right` (`C-x t <right>`) the one to its right. Neither SHALL wrap: when no workspace is left of the current one, `workspace-left` SHALL fail with `No workspace to the left`, and when none is to its right, `workspace-right` SHALL fail with `No workspace to the right`. A prefix argument SHALL move that many, the other way when negative; a count that goes past an end SHALL fail with that end's message. A failure SHALL change nothing.

#### Scenario: Moving right
- **GIVEN** workspaces `a`, `b`, `c` exist in that order and `a` is current
- **WHEN** `C-x t <right>` is typed
- **THEN** `b` is current, and `C-x t <left>` makes `a` current again

#### Scenario: Stopping at the right end
- **GIVEN** workspaces `a`, `b`, `c` exist in that order and `c` is current
- **WHEN** `C-x t <right>` is typed
- **THEN** `c` is still current and the echo area says `No workspace to the right`

#### Scenario: Stopping at the left end
- **GIVEN** workspaces `a`, `b`, `c` exist in that order and `a` is current
- **WHEN** `C-x t <left>` is typed
- **THEN** `a` is still current and the echo area says `No workspace to the left`

#### Scenario: A single workspace
- **GIVEN** one workspace exists
- **WHEN** `C-x t <left>` or `C-x t <right>` is typed
- **THEN** it stays current and the echo area says that direction's message

#### Scenario: A count
- **GIVEN** workspaces `a`, `b`, `c` exist in that order and `a` is current
- **WHEN** `C-u 2 C-x t <right>` is typed
- **THEN** `c` is current, and `C-u 3 C-x t <left>` leaves `c` current and says `No workspace to the left`

## MODIFIED Requirements

### Requirement: Workspace commands are keys and M-x commands
The editor SHALL provide `workspace-new`, `workspace-switch`, `workspace-next`, `workspace-previous`, `workspace-left`, `workspace-right`, `workspace-rename`, `workspace-kill`, `workspace-kill-current` and `workspace-list`, each runnable through `M-x` and bound under the `C-x t` prefix.

#### Scenario: Keys
- **WHEN** `C-x t` is pressed and the prefix hint shows
- **THEN** it lists a key for each of the ten workspace commands

### Requirement: Commands that need a workspace fail in the lobby
In the lobby, every command that acts on the current workspace or its project SHALL fail with `No workspace` and change nothing. This includes `project-find-file`, `project-grep`, `vterm`, `agent-start`, `agent-sessions`, `workspace-switch`, `workspace-next`, `workspace-previous`, `workspace-left`, `workspace-right`, `workspace-rename`, `workspace-kill` and `workspace-kill-current`. `workspace-list` SHALL refresh the lobby list.

#### Scenario: Grep in the lobby
- **GIVEN** the lobby
- **WHEN** `project-grep` is run through `M-x`
- **THEN** the echo area says `No workspace` and the lobby list is still shown

#### Scenario: Terminal in the lobby
- **GIVEN** the lobby
- **WHEN** `M-x vterm RET` is typed
- **THEN** the echo area says `No workspace` and no terminal is started
