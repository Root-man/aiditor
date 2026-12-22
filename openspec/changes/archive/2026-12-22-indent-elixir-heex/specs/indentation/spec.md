# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
