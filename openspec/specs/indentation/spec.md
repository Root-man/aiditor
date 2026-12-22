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
A line that starts inside a string literal of a language with rules, other than a heredoc, SHALL be left as it is, and a newline typed in one SHALL be inserted alone. A line inside a block comment SHALL take the previous non-blank line's indentation, or stand one column past the comment's line when it begins with `*`. A line whose indentation counts from a string's later line SHALL count from the line the string starts on.

#### Scenario: In a string
- **WHEN** `RET` and then `TAB` are pressed in the middle of `"a b"`, between `a` and the space
- **THEN** the string is `"a\n b"`

#### Scenario: In a comment
- **GIVEN** `    /* a` is followed by the lines `* b`, `c` and `*/`
- **WHEN** `TAB` is pressed on each
- **THEN** each stands at column 5

### Requirement: Half-typed code falls back to the previous line
A Rust line whose surrounding code did not parse, because it is directly inside an `ERROR` node or follows code that is in one or misses its end, SHALL take the previous non-blank line's indentation, or its first line's when that line ends a statement or list item of several, and one level less when it starts with a closing bracket. After `=`, `=>` or `where` it SHALL be one level deeper.

#### Scenario: After a statement of several lines
- **GIVEN** a function without its `}` ends with `    let a =` and `        b;`
- **WHEN** `RET` is pressed after `b;`
- **THEN** the new line is level with `let`

#### Scenario: After an equals sign
- **WHEN** `RET` is pressed after `    let a =` in a function
- **THEN** the new line is one level past `let`

### Requirement: A line after an opening bracket is one level deeper
After a line whose last token, comments aside, opens a bracket, a line in Rust or Elixir SHALL be one level past that line, or past the column of the Elixir arguments without parentheses that hold the bracket, or level with it when it starts with a closing bracket, whether or not the code parses.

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

### Requirement: Elixir lines are indented as mix format lays them out
In an Elixir buffer, a line in a `do` block, a clause or brackets SHALL be one level past the line that opened it, and `end`, `else`, `rescue`, `catch`, `after` and closing brackets SHALL be level with that line. A pipeline's `|>` SHALL be level with the pipeline's start, and what follows another operator one level past the start of its expression. A comment line SHALL be indented as the code after it, unless that code closes its block.

#### Scenario: A stripped Elixir file is restored
- **GIVEN** a `mix format`-formatted Elixir sample with the indentation removed from every line
- **WHEN** `TAB` is pressed on each line that is not blank, top to bottom
- **THEN** the text is the formatted sample

#### Scenario: A word that starts like a closer
- **GIVEN** a function holds the lines `end_time = 1` and `else: 2`
- **WHEN** they are indented
- **THEN** neither is taken for an `end` or an `else`

### Requirement: Arguments without parentheses keep their column
Arguments of an Elixir call without parentheses SHALL stand in the column of the first, and what they hold SHALL count its levels from there. Keywords after other arguments SHALL be one level past the call, unless the call has a generator or a `when` on its own line. A last argument that ends with a closer of its own SHALL count from the call's line.

#### Scenario: with and use
- **WHEN** `RET` is pressed after `with {:ok, a} <- b,` and after `use Foo,`
- **THEN** the new line is in the column of `{:ok, a}`, and one level past `use`

#### Scenario: A call in an assertion
- **WHEN** `RET` is pressed after `assert foo(`
- **THEN** the new line is one level past the column of `foo`

### Requirement: Blank lines in clauses and pipelines
A blank Elixir line after the body of a `->` clause SHALL be level with that body, or with the clause when the two share a line. One after a line that starts with `|>` SHALL be level with that `|>`.

#### Scenario: Inside a pipeline
- **WHEN** `RET` is pressed after `|> a()`, whether or not more of the pipeline follows
- **THEN** the new line is level with that `|>`

#### Scenario: After a clause's body
- **WHEN** `RET` is pressed after `b`, on its own line below `:a ->`
- **THEN** the new line is level with `b`

### Requirement: Heredocs
A closing heredoc delimiter SHALL be level with the line the heredoc starts on, or stand in the column of the arguments without parentheses that hold it unless it is itself the last one. A line of its text SHALL be moved in to that indentation when short of it and left alone otherwise, and a new line SHALL be level with the text above it.

#### Scenario: Writing a doc
- **WHEN** `RET` is pressed after `  @doc """` and after a line of text four columns in, and `TAB` on the closing `"""`
- **THEN** the new lines are two and four columns in, and the `"""` two

#### Scenario: A heredoc in an assertion
- **GIVEN** `  assert a == """` and a line of text and `"""` after it
- **WHEN** `TAB` is pressed on both
- **THEN** both stand in the column of `a`

### Requirement: Half-typed Elixir and HEEx are indented by what is open
A line in Elixir or HEEx code that did not parse SHALL be one level past the line that holds the innermost bracket, `do`, `fn`, clause or tag still open before it, and level with that line when it starts with its closer. After an operator or a comma it SHALL be indented as the rest of that expression or call.

#### Scenario: do without end
- **WHEN** `RET` is pressed after `do` without its `end`, at the file's end, before other code, in a pipeline or in an unfinished `fn`
- **THEN** the new line is one level past the line the `do`'s call starts on

#### Scenario: A clause without end
- **WHEN** `RET` is pressed after `:a ->` in a `case` without its `end`, `b`, `RET`, `:b ->` and `TAB` are typed
- **THEN** `b` is one level past `:a` and `:b` is level with it

#### Scenario: An open tag
- **WHEN** `RET` is pressed after `<p>` without its end tag, or after `<p`
- **THEN** the new line is one level past the `<p`

### Requirement: HEEx lines are indented as mix format lays them out
In HEEx, what a tag, component or slot holds, and its attributes on lines of their own, SHALL be one level past the line it starts on; its `>`, `/>` and end tag SHALL be level with that line. What a directive with `do`, `fn` or `->` opens SHALL be one level past it, and its `else` and `end` level with it. Tags without end tags SHALL open nothing.

#### Scenario: A stripped HEEx file is restored
- **GIVEN** a `mix format`-formatted HEEx sample with the indentation removed from every line
- **WHEN** `TAB` is pressed on each line that is not blank, top to bottom
- **THEN** the text is the formatted sample

#### Scenario: Whitespace that is content
- **WHEN** `RET` and `TAB` are pressed inside `<pre>` or `<textarea>`
- **THEN** the newline goes in alone and `TAB` changes nothing

#### Scenario: Scripts and styles
- **WHEN** `RET` is pressed inside `<script>` or `<style>`
- **THEN** the new line is level with the text above it, or one level past the tag after the tag itself

### Requirement: Injected regions use their own language's rules
A line in a `~H` sigil SHALL be indented as HEEx, with the sigil's line as the start of the template, and a line in an expression or directive in HEEx as Elixir. The sigil MAY lack its closing delimiter. The width SHALL be the buffer's language's.

#### Scenario: A template in a function
- **GIVEN** `  ~H"""` in a function, closed or not
- **WHEN** `RET`, `<div>`, `RET`, `<p>a</p>`, `RET`, `</div>` and `TAB` are typed after it
- **THEN** the `<div>` and `</div>` are level with the `~H` and the `<p>` is one level past it

#### Scenario: A list in an attribute
- **GIVEN** `  <p class={[` in a template
- **WHEN** `"a"` and `]}>` are typed on the next lines
- **THEN** `"a"` is one level past the `<p` and `]}>` level with it

### Requirement: EditorConfig overrides the settings for a file
When a file is visited, the `.editorconfig` files in its directory and the ones above SHALL be read, and `indent_style`, `indent_size` and `tab_width` from the sections matching the file SHALL override the settings' style and width for that file, each on its own. What they leave out SHALL keep the settings' value. Other properties SHALL be ignored.

#### Scenario: Style and width
- **GIVEN** `.editorconfig` holds `[*.rs]` with `indent_style = tab` and `indent_size = 8`
- **WHEN** `a.rs` is visited
- **THEN** its indentation is 8 columns wide, with tabs

#### Scenario: One property
- **GIVEN** the matching section sets only `indent_style = tab`
- **WHEN** `a.rs` is visited
- **THEN** it indents with tabs and keeps the settings' width

#### Scenario: A wildcard directory
- **GIVEN** `.editorconfig` holds `[apps/*/lib/*.rs]` with `indent_size = 8`
- **WHEN** `apps/web/lib/a.rs` is visited
- **THEN** its indentation is 8 columns wide

#### Scenario: Alternatives with wildcards
- **GIVEN** `.editorconfig` holds `[{test*,spec*}.rs]` with `indent_size = 8`
- **WHEN** `test_a.rs` is visited
- **THEN** its indentation is 8 columns wide

#### Scenario: No section matches
- **GIVEN** `.editorconfig` holds only a `[*.py]` section
- **WHEN** `a.rs` is visited
- **THEN** it keeps the settings' width and style

### Requirement: The nearest EditorConfig value wins
For each property the value SHALL come from the nearest `.editorconfig` that sets it for the file, and within one file from the last matching section. Files above one with `root = true` SHALL NOT be read.

#### Scenario: Nearest file
- **GIVEN** `.editorconfig` sets `indent_size = 8` and `indent_style = tab` for `[*]`, and `src/.editorconfig` sets `indent_size = 3` for `[*]`
- **WHEN** `src/a.rs` is visited
- **THEN** its indentation is 3 columns wide, with tabs

#### Scenario: Last section
- **GIVEN** one file sets `indent_size = 8` for `[*]` and then `indent_size = 3` for `[*.rs]`
- **WHEN** `a.rs` is visited
- **THEN** its indentation is 3 columns wide

#### Scenario: Root
- **GIVEN** `src/.editorconfig` starts with `root = true` and the one above it sets `indent_size = 8`
- **WHEN** `src/a.rs` is visited
- **THEN** the outer value does not apply

### Requirement: EditorConfig tab and unset values
`indent_size = tab` SHALL take the value of `tab_width`, and so SHALL a missing `indent_size` when `indent_style = tab`. `tab_width` SHALL NOT set the width otherwise. `unset` SHALL remove a value set by an earlier section or an outer file.

#### Scenario: Size from the tab width
- **WHEN** the matching section sets `indent_size = tab` and `tab_width = 8`
- **THEN** the file's indentation is 8 columns wide

#### Scenario: Size tab without a tab width
- **WHEN** the matching section sets only `indent_size = tab`
- **THEN** the file keeps the settings' width

#### Scenario: Only a tab width
- **WHEN** the matching section sets only `tab_width = 8`
- **THEN** the file keeps the settings' width

#### Scenario: Unset
- **GIVEN** an outer file sets `indent_size = 8` and `indent_style = tab`
- **WHEN** the nearest file sets both to `unset` for the visited file
- **THEN** the file keeps the settings' width and style

### Requirement: Bad EditorConfig values are harmless
An `indent_style`, `indent_size` or `tab_width` with an invalid value, or a width outside 1 to 16, SHALL set nothing. It SHALL still replace the value of an earlier section or an outer file, as `unset` does.

#### Scenario: Oversized or invalid width
- **WHEN** the matching section sets `indent_size` to 0, -2, 17, 99999999999999999999 or `wide`
- **THEN** the file is visited and keeps the settings' width

### Requirement: An unreadable EditorConfig is noted and skipped
An `.editorconfig` that can't be read or parsed SHALL be noted in `*Messages*` with its path and the reason, without replacing the echo area's message. The visit SHALL go on, with the values of the other files.

#### Scenario: A broken file
- **GIVEN** `src/.editorconfig` has a line that is neither a section, a comment nor a `key = value` pair, and the one above it sets `indent_size = 8`
- **WHEN** `src/a.rs` is visited
- **THEN** `a.rs` is shown, `*Messages*` names `src/.editorconfig`, and the indentation is 8 columns wide

### Requirement: Reloading reads EditorConfig again
`C-x C-r` SHALL read the `.editorconfig` files again for every open file.

#### Scenario: A changed file
- **GIVEN** `a.rs` is open
- **WHEN** its `.editorconfig` changes `indent_size` and `C-x C-r` is pressed
- **THEN** `a.rs` indents by the new width
