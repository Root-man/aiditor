# Spec Delta

## ADDED Requirements

### Requirement: RET and C-j indent the line they start
In a buffer visiting a file, `newline` and `electric-newline-and-maybe-indent` SHALL indent the last line they start, by the language's rules or else by copying the previous non-blank line's indentation, and leave point after that indentation. It all SHALL undo as one step. Buffers not visiting a file SHALL get plain newlines.

#### Scenario: After an unclosed brace
- **GIVEN** an empty `a.rs`
- **WHEN** `fn f() { RET` is typed
- **THEN** the text is `fn f() {\n    ` with point at the end

#### Scenario: Copying
- **GIVEN** `a.yaml`, `a.md`, `a.toml` or `a.txt` holds `  a` with point at its end
- **WHEN** `RET b` or `C-j b` is pressed
- **THEN** the text is `  a\n  b`

#### Scenario: Session prompts
- **WHEN** `S-RET` or `C-j` is pressed after `  a` in a session's prompt
- **THEN** a plain newline is inserted

### Requirement: RET leaves no blank whitespace and keeps pushed-down text
When a newline that indents leaves only whitespace before the first new line, it SHALL remove that whitespace. In a language without rules, text it pushes down from its line's indentation SHALL keep the indentation it had.

#### Scenario: One undo step, no trailing whitespace
- **GIVEN** point is at the end of `  a`
- **WHEN** `RET RET` is pressed, then `C-/` twice
- **THEN** the text is `  a\n\n  `, then `  a\n  `, then `  a`

#### Scenario: A blank line above a nested one
- **GIVEN** `a.yaml` holds `a:\n  b: 1` with point at the start of the second line
- **WHEN** `RET` is pressed
- **THEN** the text is `a:\n\n  b: 1`

## MODIFIED Requirements

### Requirement: Typing inserts at point
A printable key without Ctrl or Meta that no keymap binds SHALL run `self-insert-command`, which inserts its character at point the prefix argument's value times (1 without one) and moves point after the inserted text. A count of 0 SHALL insert nothing. A negative count SHALL insert nothing and report `Negative repetition argument N`. `RET` SHALL run `newline`, which inserts newlines the same way and, in a buffer visiting a file, indents.

#### Scenario: Type two lines
- **WHEN** the keys `ab RET c` are pressed in an empty buffer
- **THEN** the text is `ab\nc` and point is at the end

#### Scenario: C-u 3 a
- **WHEN** `C-u 3 a` is pressed in an empty buffer
- **THEN** the text is `aaa`, point is 3 and the command run is `self-insert-command`

#### Scenario: C-u alone repeats four times
- **WHEN** `C-u RET` is pressed in an empty buffer
- **THEN** the text is four newlines and point is 4

#### Scenario: Negative count
- **WHEN** `M-- a` is pressed in an empty buffer
- **THEN** the text is empty and the message is `Negative repetition argument -1`

### Requirement: C-j inserts a newline
`C-j` SHALL run `electric-newline-and-maybe-indent`, which does what `newline` does.

#### Scenario: C-u 2 C-j
- **WHEN** `a C-u 2 C-j` is pressed in an empty buffer
- **THEN** the text is `a\n\n` and point is 3
