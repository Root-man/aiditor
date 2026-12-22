# indentation Specification

## Purpose
How a line's indentation is worked out, by a language's rules over the syntax tree, from the line above, or by indent stops, and the command that applies it to the current line.

## Requirements

### Requirement: TAB indents the current line
`TAB` SHALL run `indent-for-tab-command`. In a language with rules it SHALL give point's line the indentation the rules answer, changing nothing when the line already has it. With point in the line's indentation, point SHALL end on the first non-blank char, or at the end of a blank line; elsewhere point SHALL stay with its text.

#### Scenario: Point in the indentation
- **GIVEN** `a.rs` holds `fn f() {\nx();\n}` with point at the start of `x();`
- **WHEN** `TAB` is pressed
- **THEN** the line is `    x();` with point before `x`

#### Scenario: Point in the text
- **GIVEN** the same file with point after `x`
- **WHEN** `TAB` is pressed
- **THEN** the line is `    x();` with point after `x`

#### Scenario: A line already indented
- **WHEN** `TAB` is pressed on a line that has its indentation
- **THEN** the buffer is not modified

### Requirement: Other buffers keep their TAB
Keymaps that bind `TAB` SHALL keep their command. In a minibuffer without one `TAB` SHALL change nothing and report `TAB is undefined`.

#### Scenario: Prompts, terminals and lists
- **WHEN** `TAB` is pressed in a session prompt, a minibuffer, a terminal or a list buffer
- **THEN** it does what it did there before, and no indentation is inserted

### Requirement: Rust lines are indented as rustfmt lays them out
In a Rust buffer, a line's place in the syntax tree SHALL decide its indentation: the first rule that matches gives an anchor line and a number of indent levels past it. A line that closes a bracket SHALL align with the line that opened it, and one inside brackets SHALL be one level past it. A `where`, an `else` and a body's `{` on its own line SHALL align with what they belong to. Other continuations SHALL be one level past the line their expression or statement starts on.

#### Scenario: A stripped file is restored
- **GIVEN** a rustfmt-formatted Rust sample with the indentation removed from every line outside string literals
- **WHEN** `TAB` is pressed on each line that is not blank, top to bottom
- **THEN** the text is the formatted sample

#### Scenario: Tabs and width
- **GIVEN** Rust's settings are `indent_tabs = true`, or `indent_width = 2`
- **WHEN** a line one level inside a block is indented
- **THEN** it starts with one tab, or with two spaces

### Requirement: Method chains and macro arguments
A Rust method chain's lines SHALL be one level past the line its receiver starts on, or none when the receiver has several lines; when the receiver's last line closes a bracket or continues the chain, they SHALL be level with that line. A macro's arguments have no expressions in the tree, so a line there that starts with `.` or a binary operator SHALL be one level past the line above, or level with it when that line continues the same way.

#### Scenario: A receiver over several lines
- **GIVEN** a `match` or a call spans several lines and ends with its closing bracket on its own line
- **WHEN** `TAB` is pressed on a line after it that starts with `.`
- **THEN** the line is level with that closing bracket

#### Scenario: A condition in assert!
- **GIVEN** `assert!(` is followed by the lines `a`, `&& b` and `.c()`
- **WHEN** `TAB` is pressed on each
- **THEN** each stands one level past the line above it

### Requirement: Strings and block comments
A line that starts inside a string literal of a language with rules SHALL be left as it is, and a newline typed in one SHALL be inserted alone. A line inside a block comment SHALL take the previous non-blank line's indentation, or stand one column past the comment's line when it begins with `*`. A line whose indentation counts from a string's later line SHALL count from the line the string starts on.

#### Scenario: In a string
- **WHEN** `RET` and then `TAB` are pressed in the middle of `"a b"`, between `a` and the space
- **THEN** the string is `"a\n b"`

#### Scenario: In a comment
- **GIVEN** `    /* a` is followed by the lines `* b`, `c` and `*/`
- **WHEN** `TAB` is pressed on each
- **THEN** each stands at column 5

### Requirement: Half-typed code falls back to the previous line
A line whose surrounding code did not parse, because it is directly inside an `ERROR` node or follows code that is in one or misses its end, SHALL take the previous non-blank line's indentation, or its first line's when that line ends a statement or list item of several, and one level less when it starts with a closing bracket. After `=`, `=>` or `where` it SHALL be one level deeper.

#### Scenario: After a statement of several lines
- **GIVEN** a function without its `}` ends with `    let a =` and `        b;`
- **WHEN** `RET` is pressed after `b;`
- **THEN** the new line is level with `let`

#### Scenario: After an equals sign
- **WHEN** `RET` is pressed after `    let a =` in a function
- **THEN** the new line is one level past `let`

### Requirement: A line after an opening bracket is one level deeper
After a line whose last token, comments aside, opens a bracket, a line in a language with rules SHALL be one level past that line, or level with it when it starts with a closing bracket, whether or not the code parses.

#### Scenario: Typing a function
- **WHEN** `fn f() {`, `RET`, `let x = 1;`, `RET`, `}` and `TAB` are typed in an empty `a.rs`
- **THEN** the text is `fn f() {\n    let x = 1;\n}`

#### Scenario: Inside an unclosed item
- **WHEN** the same is typed after `impl A {`, whose `}` is missing
- **THEN** the function's lines stand one level further in, its `}` level with its `fn`

#### Scenario: A bracket in a comment
- **WHEN** `RET` is pressed after `x(); // {` in a function
- **THEN** the new line is level with `x();`

### Requirement: Languages without rules
In a buffer whose language has no rules, or that has no language, `TAB` SHALL insert an indent up to the next indent stop: spaces to the next multiple of the width counted from the line's start, or one tab when indentation uses tabs. With point in the line's indentation it SHALL insert before the first non-blank char and leave point on it; elsewhere it SHALL insert at point.

#### Scenario: Next stop
- **GIVEN** `a.yaml`, `a.md`, `a.toml` and `a.txt` each hold ` a` with point at 0
- **WHEN** `TAB` is pressed
- **THEN** `a` stands at column 2 in the first three and at column 4 in `a.txt`, with point on it

### Requirement: Large buffers indent from their last tree
Indenting SHALL reparse a buffer of at most 64 KiB first. A larger one SHALL use its last tree, moved by the edits since, and SHALL NOT be parsed on the core thread.

#### Scenario: A large file
- **GIVEN** a Rust file over 64 KiB whose tree has arrived
- **WHEN** `RET` is pressed after a `{` and `TAB` on a line inside a block
- **THEN** both lines are indented, and the only parse is the one asked of a service
