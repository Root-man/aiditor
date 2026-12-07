## MODIFIED Requirements

### Requirement: Bundled prefixes are named
The bundled keymap SHALL hold the project commands in `project-prefix` on `C-x p`, the workspace commands in `workspace-prefix` on `C-x t`, the agent commands in `agent-prefix` on `C-x a`: `a` agent-start, `l` agent-sessions, `f` agent-fork-session, `r` agent-rollback-session, `m` agent-select-model, `e` agent-select-effort, and the commands that open a diff in `diff-prefix` on `C-x d`: `d` diff-status, `r` diff-revisions, `f` diff-buffer-with-file.

#### Scenario: Agent prefix
- **WHEN** `C-x a` is pressed and 1 s passes
- **THEN** the hint lists `a agent-start` and `l agent-sessions`

#### Scenario: Diff prefix
- **WHEN** `C-x d` is pressed and 1 s passes
- **THEN** the hint lists `d diff-status`, `r diff-revisions` and `f diff-buffer-with-file`

#### Scenario: Diff prefix opens the diff view
- **WHEN** `C-x d d` is pressed in a workspace
- **THEN** the diff view opens, as `M-x diff-status` does
