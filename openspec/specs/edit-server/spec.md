# edit-server Specification

## Purpose
Lets a program running in a terminal buffer, such as git, hand files to the running editor and block until the editor answers, with `aiditor --wait` as the client.

## Requirements

### Requirement: The editor's socket
Each editor process SHALL listen on a Unix socket at `aiditor/<pid>.sock` under `$XDG_RUNTIME_DIR` on Linux and the per-user temporary directory (`$TMPDIR`) on macOS. The directory SHALL be mode 0700 and the socket 0600. A stale socket at that path SHALL be replaced. On quit the socket SHALL be removed. On Linux without `$XDG_RUNTIME_DIR`, or when listening fails, the editor SHALL run without a socket and log a warning.

#### Scenario: Permissions
- **WHEN** the editor starts listening
- **THEN** the socket file is mode 0600 and its directory is mode 0700

#### Scenario: Gone after quit
- **WHEN** the editor quits
- **THEN** the socket file no longer exists

### Requirement: The client
`aiditor --wait [+LINE[:COL]] FILE...` SHALL run as the client, before any window opens. It SHALL send one request line with its working directory, the terminal id from `AIDITOR_TERMINAL` and its arguments to the socket in `AIDITOR_SOCKET`, then block for one reply line and exit with that reply's code, printing the reply's error, if any, to stderr.

#### Scenario: A successful reply
- **WHEN** the client runs and the editor replies with code 0
- **THEN** the client exits 0

#### Scenario: A refusal
- **WHEN** the client runs and the editor replies with code 1 and an error
- **THEN** the client prints the error to stderr and exits 1

### Requirement: The client without an editor
The client SHALL exit 2 with the reason on stderr when `AIDITOR_SOCKET` or `AIDITOR_TERMINAL` is unset or invalid, or when it cannot connect. It SHALL exit 1 with a message on stderr when the connection closes before a reply arrives.

#### Scenario: No socket variable
- **WHEN** the client runs without `AIDITOR_SOCKET`
- **THEN** it prints an error and exits 2

#### Scenario: A dead socket
- **WHEN** `AIDITOR_SOCKET` names a path nothing listens on
- **THEN** the client prints an error and exits 2

#### Scenario: The editor goes away
- **WHEN** the connection closes before a reply
- **THEN** the client prints an error and exits 1

### Requirement: Requests reach the core
The server SHALL turn a well-formed request into one message to the core. The message SHALL carry a request number, the terminal id, and each file as an absolute path, resolving relative paths against the client's working directory, with the line and column from a `+LINE` or `+LINE:COL` argument just before it. The core's reply for that request number SHALL be written back on the same connection.

#### Scenario: A request with a position
- **WHEN** a client in `/tmp/w` sends `+3:5 a.txt b.txt` for terminal 7
- **THEN** the core gets a request for terminal 7 with `/tmp/w/a.txt` at line 3, column 5 and `/tmp/w/b.txt` with no position

#### Scenario: The reply goes back
- **WHEN** the core replies to a request
- **THEN** that request's client receives the reply and exits with its code

### Requirement: Requests are untrusted
The server SHALL refuse, with code 1 and an error, a request line that is not valid JSON, is longer than its limit, has a relative working directory, or names no file. It SHALL refuse it without messaging the core and without affecting other connections. The core SHALL refuse a request for a terminal it does not know.

#### Scenario: Malformed request
- **WHEN** a client sends `not json`
- **THEN** it gets code 1 with an error, the core gets no message, and the server still answers later requests

#### Scenario: Unknown terminal
- **WHEN** the core gets a request for a terminal id it has no terminal for
- **THEN** it replies code 1 with an error naming the terminal

### Requirement: Requests open their files
A request for a live terminal SHALL open each of its files in that terminal's workspace. It SHALL reuse that workspace's buffer visiting the file, or else read the file into a new buffer, empty when there is no file. Each buffer SHALL get the `server-edit` minor mode. A file that can't be read, or isn't text, SHALL abort the client with the reason.

#### Scenario: git commit opens COMMIT_EDITMSG
- **WHEN** a terminal's client asks to edit `/r/.git/COMMIT_EDITMSG`, and the window showing the terminal is selected
- **THEN** that window shows a buffer visiting the file, with `server-edit` on

#### Scenario: An open buffer is reused
- **WHEN** a client asks to edit a file that a buffer of the terminal's workspace already visits
- **THEN** that buffer is shown, with `server-edit` on, and no second buffer is made

#### Scenario: A position
- **WHEN** a client asks to edit a file at line 2, column 3
- **THEN** point is on its second line, after two characters

#### Scenario: An unreadable file
- **WHEN** a requested file can't be read
- **THEN** the client gets code 1 with the read error

### Requirement: Where the files show
Once every file is open, the terminal's workspace SHALL make its editing view active, suspending a temporary view as `views` says, and the first file SHALL be shown in that view's window showing the terminal, selected when the workspace is current, or else in its selected window. A file with a line, and optionally a column, both from 1, SHALL have point there. When the terminal's workspace isn't current, the echo area SHALL say that an edit waits there.

#### Scenario: Another workspace
- **WHEN** a client's terminal belongs to a workspace that isn't current
- **THEN** the current windows don't change and the echo area names the file and the workspace

#### Scenario: Over a temporary view
- **GIVEN** the current workspace shows the diff view and its editing view has a window on the client's terminal
- **WHEN** a request for that terminal opens `COMMIT_EDITMSG`
- **THEN** the editing view is active, its terminal window shows `COMMIT_EDITMSG` selected, and the diff view is suspended

### Requirement: Finishing an edit
`server-edit`, bound to `C-c C-c` and `C-x #` in `server-edit`, SHALL finish the current buffer's edit. A modified buffer SHALL be saved first, and the edit finishes only once that save succeeds; a failed save SHALL leave the edit waiting. A finished buffer SHALL lose `server-edit`. When every file of a client is finished, the client SHALL get code 0.

#### Scenario: Finishing commits
- **WHEN** the user edits a waiting COMMIT_EDITMSG and presses `C-c C-c`
- **THEN** the buffer is saved, and once the save succeeds the client gets code 0

#### Scenario: A failed save
- **WHEN** the save started by `C-c C-c` fails
- **THEN** the client gets no reply and the buffer keeps `server-edit`

#### Scenario: Two files
- **WHEN** a client waits on two files and the first is finished
- **THEN** the client gets no reply and the window shows the second, until that one is finished too

### Requirement: Aborting an edit
`server-edit-abort`, bound to `C-c C-k` in `server-edit`, SHALL give the current buffer's client code 1 with the error `Edit aborted` without saving. Killing a buffer the client waits on, or its terminal's buffer, SHALL give the client code 1 too. So SHALL killing the workspace, which kills both. Quitting SHALL close the connection, so the client exits 1. Its other buffers SHALL lose `server-edit`.

#### Scenario: Aborting leaves no commit
- **WHEN** the user presses `C-c C-k` in a waiting COMMIT_EDITMSG
- **THEN** the client gets code 1, and nothing is saved

#### Scenario: Killing the buffer
- **WHEN** the user kills a buffer a client waits on
- **THEN** the client gets code 1

#### Scenario: Killing the terminal
- **WHEN** the user kills the terminal buffer whose client waits
- **THEN** the client gets code 1

#### Scenario: Quitting
- **WHEN** the user quits while a client waits
- **THEN** the quit asks first, since the terminal is a live process, and the client exits 1 once the editor has gone

### Requirement: After an edit
After a buffer's edit is finished or aborted, the window that showed it SHALL show the client's next waiting file, or else the terminal. A buffer opened for the edit SHALL be killed; one that was already open SHALL stay.

#### Scenario: Back to the terminal
- **WHEN** the edit of a file opened for it is finished
- **THEN** the window shows the terminal and the file's buffer is gone

#### Scenario: A buffer that was open stays
- **WHEN** the edit of a file that was already open is aborted
- **THEN** the window shows the terminal and the buffer is still there, without `server-edit`

### Requirement: A client that goes away
When a client's connection closes before its reply, the server SHALL tell the core. The core SHALL drop the client, and its buffers SHALL lose `server-edit`. A buffer opened for the edit SHALL be killed, its windows showing the terminal, unless it has unsaved edits. A buffer with unsaved edits stays, and the echo area says its client went away.

#### Scenario: ^C in the terminal
- **WHEN** the client is interrupted while its unmodified file is open
- **THEN** the buffer is killed and the window shows the terminal

#### Scenario: ^C with unsaved edits
- **WHEN** the client is interrupted after the user typed in its file
- **THEN** the buffer stays, with `server-edit` off
