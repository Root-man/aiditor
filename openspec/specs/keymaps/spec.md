# keymaps Specification

## Purpose
Resolves key sequences to commands through layered keymaps with prefix keys, so modes can add or shadow bindings and the user hears about keys that do nothing.

## Requirements

### Requirement: Key sequences resolve through prefix keys
A keymap SHALL bind a key sequence either to a command or as a prefix. After a prefix key the core SHALL wait for the next key and look up the longer sequence; when a sequence is bound to a command, that command SHALL run and the pending sequence SHALL be cleared.

#### Scenario: Two-level prefix
- **WHEN** a test binds `C-x 4 f` to a command and presses `C-x 4 f`
- **THEN** the command runs once and the next key starts a new sequence

#### Scenario: Existing bindings still work
- **WHEN** `C-x C-s` is pressed in a buffer visiting a file
- **THEN** the buffer is saved, as before

### Requirement: Keymaps are layered
The core SHALL look up the pending sequence in the transient map, then each minor-mode map of the current buffer in order, then its major-mode map, then the global map. The first map that binds the sequence, as a command or a prefix, SHALL decide it.

#### Scenario: A minor mode shadows a global binding
- **WHEN** the global map binds `C-c a` to one command, a minor mode of the current buffer binds it to another, and `C-c a` is pressed
- **THEN** the minor mode's command runs

#### Scenario: Removing the mode restores the global binding
- **WHEN** that minor mode is removed from the buffer and `C-c a` is pressed again
- **THEN** the global map's command runs

#### Scenario: A mode prefix does not hide other global keys under it
- **WHEN** a minor mode binds `C-x a` and `C-x C-s` is pressed
- **THEN** the global `C-x C-s` runs

#### Scenario: The major mode sits below minor modes and above global
- **WHEN** the global map, the major mode and a minor mode all bind one key, and the minor mode is then removed
- **THEN** the minor mode's command runs first, then the major mode's

#### Scenario: The transient map wins once
- **WHEN** a transient map binds a key that the global map also binds, and the key is pressed twice
- **THEN** the transient command runs the first time and the global one the second time

### Requirement: Undefined keys are reported
A sequence that no layer binds SHALL be dropped and the message line SHALL show it in `kbd` form followed by `is undefined`. A single key with neither Ctrl nor Meta that no layer binds SHALL instead keep its editing behavior (typing, `RET`, `DEL`, arrows); unbound `TAB` and `ESC` have none and are reported.

#### Scenario: Undefined after a prefix
- **WHEN** `C-x C-q` is pressed and nothing binds it
- **THEN** the buffer is unchanged and the message line shows `C-x C-q is undefined`

#### Scenario: Undefined modified key
- **WHEN** `M-z` is pressed and nothing binds it
- **THEN** the message line shows `M-z is undefined`

#### Scenario: Unbound TAB
- **WHEN** `TAB` is pressed and nothing binds it
- **THEN** the message line shows `TAB is undefined`

#### Scenario: Plain keys still type
- **WHEN** `ab` is typed
- **THEN** the text is `ab` and no message is shown

### Requirement: C-g quits
`C-g` after a prefix key SHALL cancel the pending sequence without running a command, and the message line SHALL show `Quit`. `C-g` with no pending prefix SHALL run the `keyboard-quit` command, which deactivates the mark and shows `Quit`.

#### Scenario: Cancel a prefix
- **WHEN** `C-x C-g` is pressed and then `C-s`
- **THEN** nothing is saved, the message line showed `Quit`, and `C-s` is looked up on its own

#### Scenario: C-g on its own
- **WHEN** `C-g` is pressed with no prefix pending
- **THEN** the message line shows `Quit`

#### Scenario: C-g clears the region
- **WHEN** `C-SPC C-f C-f` is pressed in `hello` and then `C-g`
- **THEN** the mark is still at 0, inactive, and the display shows no region

### Requirement: Default bindings come from a bundled keymap file
The editor SHALL ship a bundled keymap file holding one table per keymap name (`global` or a mode name), each mapping `kbd` key sequences to command names, and SHALL build its keymaps from it.

#### Scenario: Bundled defaults bind the existing keys
- **WHEN** no user keymap file exists and `C-x C-s` is pressed in a buffer visiting a file
- **THEN** the buffer is saved and no error is shown

### Requirement: The user keymap file overrides the bundled one
The editor SHALL read `keymap.toml` from the user's config dir and bind its entries after the bundled ones, so each user entry replaces whatever the bundled file bound at that sequence and every other bundled binding stays.

#### Scenario: User rebinds a key
- **WHEN** the user file binds `C-x u` to `undo-redo`
- **THEN** `C-x u` redoes and `C-/` still undoes

#### Scenario: User adds a mode binding
- **WHEN** the user file has a `[test-mode]` table binding `C-c a` and the current buffer has that minor mode
- **THEN** `C-c a` runs the command it names

### Requirement: Bad keymap entries are reported and skipped
An entry whose key sequence does not parse, whose command does not exist, or whose value is not a command name, and a top-level entry that is not a table, SHALL be skipped. The message line SHALL show `keymap:` followed by every skipped entry and why, and all other entries SHALL load.

#### Scenario: One bad entry among good ones
- **WHEN** the user file binds `C-c a` to `undo` and `C-c b` to `no-such-command`
- **THEN** `C-c a` undoes and the message line names `C-c b` and `no-such-command`

#### Scenario: Unparseable key
- **WHEN** the user file binds `C-xy` to `undo`
- **THEN** the message line names `C-xy` and the other bindings work

### Requirement: An unreadable keymap file keeps the keymaps in effect
A user keymap file that cannot be read or is not valid TOML SHALL be reported on the message line as a `keymap:` error, and the keymaps in effect before SHALL stay.

#### Scenario: Invalid TOML on reload
- **WHEN** the user file binds `C-c a` and is loaded, then is changed to invalid TOML and reloaded
- **THEN** a `keymap:` error is shown and `C-c a` still runs its command

### Requirement: C-x C-r reloads the keymaps
`C-x C-r` SHALL read the user keymap file again and rebuild the keymaps from the bundled file and it, without a restart.

#### Scenario: A changed binding takes effect
- **WHEN** the user file binds `C-c a` to one command, is loaded, then is changed to bind it to another and `C-x C-r` is pressed
- **THEN** `C-c a` runs the new command

#### Scenario: A removed binding reverts to the default
- **WHEN** the user file rebinds `C-x u`, is loaded, then is deleted and `C-x C-r` is pressed
- **THEN** `C-x u` undoes again

### Requirement: A hint follows a pending prefix
When a key leaves a prefix pending and no other key arrives for 1 s, the display SHALL show a hint: the pending keys in `kbd` form and, sorted by key, every key that can follow them with the command it runs, or `+<name>` when it leads to a named prefix keymap and `+prefix` when it leads to an unnamed one. Each key SHALL show the binding the layered lookup would use. The next key, `C-g` included, SHALL hide the hint.

#### Scenario: C-x lists its bindings after the delay
- **WHEN** `C-x` is pressed and 1 s passes
- **THEN** the display's hint lists `C-r reload-settings`, `C-s save-buffer` and `u undo` under `C-x`

#### Scenario: No hint before the delay
- **WHEN** `C-x` is pressed and less than 1 s passes
- **THEN** the display shows no hint

#### Scenario: A further prefix is marked
- **WHEN** a test binds `C-x 4 f`, presses `C-x` and waits 1 s
- **THEN** the hint shows `4` as `+prefix`

#### Scenario: A named prefix shows its name
- **WHEN** `C-x` is pressed and 1 s passes
- **THEN** the hint shows `p` as `+project-prefix` and `t` as `+workspace-prefix`

#### Scenario: A mode binding shadows the global one in the hint
- **WHEN** a minor mode of the current buffer binds `C-x u` to another command, `C-x` is pressed and 1 s passes
- **THEN** the hint shows the minor mode's command for `u` and still lists the global `C-s`

#### Scenario: The next key hides the hint
- **WHEN** the hint for `C-x` is shown and `C-g` is pressed
- **THEN** the display shows no hint, and pressing a further key and waiting starts no hint

### Requirement: Key sequences name the super modifier
A key sequence SHALL be able to name the super modifier, the Cmd key on macOS, as `s-` in `kbd` notation, written after `C-`, `M-` and `S-`, and a key with super held SHALL match only a binding that names it.

#### Scenario: Super parses and prints
- **WHEN** the sequence `C-s-a s-z` is parsed and written back
- **THEN** it reads `C-s-a s-z`, and its first key has Ctrl and super held

#### Scenario: Super keys are distinct
- **WHEN** `s-z` is pressed
- **THEN** it runs the command bound to `s-z`, not the one bound to `z`

### Requirement: The bundled keymap binds Cmd keys
The bundled global keymap SHALL bind `s-z` to `undo` and `s-s` to `save-buffer`.

#### Scenario: Cmd-Z undoes
- **WHEN** a char is typed and `s-z` is pressed
- **THEN** the char is undone

### Requirement: Key sequences name navigation and function keys
A key sequence SHALL be able to name Home, End, PageUp, PageDown, Delete and F1 to F12 as `<home>`, `<end>`, `<prior>`, `<next>`, `<delete>` and `<f1>` to `<f12>`, with modifiers as any key.

#### Scenario: Names parse and print
- **WHEN** `<home> <end> <prior> <next> <delete> <f1> C-<f12>` is parsed and written back
- **THEN** it reads the same

### Requirement: Clipboard keys follow the platform
The bundled keymaps SHALL bind copy, cut and paste to `s-c`, `s-x` and `s-v` on macOS, and to `C-S-c`, `C-S-x` and `C-S-v` on Linux, where the desktop takes Super keys; each platform SHALL leave the other's keys unbound. They SHALL live in a platform keymap file bound after the shared one, so the user keymap still overrides them.

#### Scenario: Paste on Linux
- **WHEN** on Linux text was copied and `C-S-v` is pressed in a text buffer
- **THEN** the text is yanked, and `s-v` is undefined

### Requirement: Keys can be bound to a named prefix keymap
A keymap file entry whose value names another table, and no command, SHALL bind its sequence as a prefix holding that table's bindings, from every keymap file, with entries bound directly under that sequence laid over them. A named prefix SHALL work under every sequence bound to it, in any keymap, and may itself bind named prefixes. A value naming neither a command nor a table, and a prefix that contains itself, SHALL be reported as a bad entry.

#### Scenario: The user moves the project prefix
- **WHEN** the user file binds `C-c p` to `project-prefix` and `C-x p` to `false`
- **THEN** `C-c p f` runs `project-find-file`, every project command is under `C-c p`, and `C-x p f` is undefined

#### Scenario: One prefix under two sequences
- **WHEN** the user file binds `C-c p` to `project-prefix` and keeps `C-x p`
- **THEN** `C-c p f` and `C-x p f` both run `project-find-file`

#### Scenario: Adding to a prefix reaches every sequence
- **WHEN** the user file binds `C-c p` to `project-prefix` and adds `z` to `[project-prefix]`
- **THEN** both `C-c p z` and `C-x p z` run it

#### Scenario: Unknown or cyclic prefix
- **WHEN** the user file binds `C-c q` to `no-such-prefix`, and `[loop]` binds `l` to `loop`
- **THEN** the message line names `no-such-prefix` and the cycle, and the other entries load

### Requirement: An entry can unbind a key
A keymap file entry whose value is `false` SHALL remove whatever its keymap binds at that sequence, so lower layers or nothing apply there.

#### Scenario: Unbind a bundled key
- **WHEN** the user file binds `C-x u` to `false`
- **THEN** `C-x u` is undefined and `C-/` still undoes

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
