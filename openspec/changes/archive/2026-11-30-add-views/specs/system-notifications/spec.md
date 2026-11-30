# Spec Delta

## MODIFIED Requirements

### Requirement: Clicking a notification shows its buffer
Clicking a notification SHALL bring aiditor to the front and show the notification's buffer in the selected window, switching first to the workspace that owns the buffer when it isn't the current one, and then to that workspace's view holding the buffer, else its editing view, suspending a temporary view as `views` says. A buffer that no longer exists SHALL leave the workspace and windows unchanged. On Linux the frontend SHALL ask the window manager to raise the window, which a Wayland compositor may answer by only marking it as wanting attention.

#### Scenario: Buffer in another workspace
- **GIVEN** a notification for buffer `b` in workspace `one` while workspace `two` is current
- **WHEN** the notification is clicked
- **THEN** `one` is the current workspace and its selected window shows `b`

#### Scenario: Killed buffer
- **GIVEN** a notification for a buffer that has since been killed
- **WHEN** the notification is clicked
- **THEN** the workspace and windows are unchanged

#### Scenario: Over a temporary view
- **GIVEN** a notification for session buffer `s` of workspace `one`, whose diff view is active
- **WHEN** the notification is clicked
- **THEN** `one` is current with its editing view active, its selected window shows `s`, and the diff view is suspended
