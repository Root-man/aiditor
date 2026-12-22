# Design

## Context

`Syntax` keeps a buffer's tree in step with its edits: `reparse` parses text up to 64 KiB, larger text is parsed by a `Parse` effect while its edited tree stands in. Each `Grammar` holds a language's queries, and injections hold their own grammar and tree. A command's edits are one undo group already.

## Goals / Non-Goals

**Goals:** one walk over the tree that any language's table can drive; correct on complete code and usable on half-typed code.

**Non-Goals:** tables for other languages (#560, #561), looking inside injections (#561), indenting the region, reindenting as a closer is typed.

## Decisions

- **The rules sit on `Grammar`** as an optional `&'static Rules`: the ordered table, the openers and closers, and the kinds of strings and block comments. A buffer and an injection both reach theirs through the grammar they already hold, so #561 needs no second lookup.
- **What a rule matches.** Take the last token before the line, skipping comments, and climb to the first node that also covers the line: the *container*. The *node* is the container's child that starts the line. A rule names container kinds, node kinds (empty matches any), an anchor and levels. The container always starts on an earlier line, so the default "one level past the line the container starts on" covers brackets, continuations and blocks alike, and the Rust table lists only the exceptions. A list of every indenting kind was the alternative; it is longer and misses kinds.
- **`RET` asks before it edits.** The indentation of what follows point is worked out on the text and tree before the newline goes in, since tree-sitter grows a node over text inserted at its end, which would put the line after a `}` inside the block in a large buffer's edited tree.
- **Two anchors**: the line the container starts on, and *receiver*, for method chains, where the levels only apply when the container's first child is on one line, and that child's last line is the anchor when it closes a bracket or continues the chain. The second is rustfmt's chain layout.
- **Openers and closers are matched as text, before the table.** The text is right even when the tree is stale or broken. This makes `RET` after an unclosed `{` and `TAB` on its `}` work without a parse.
- **The fallback applies when the container is an `ERROR`, or the climb passes one or a node whose last child is `MISSING`.** An `ERROR` further out does not count: tree-sitter wraps large valid parts in one, and their own nodes still indent them. A closer goes one level less than the previous line, which the decision in `docs/editor.md` left open. A previous line that ends a statement or list item of several lines gives way to the line that starts it, as the walk already passed that node (or the separator's previous sibling, when the list is still open; a `where` clause ends with its last predicate, so it never counts, and a `{` after it is level with it), and `=`, `=>` and `where` put the next line a level deeper. Other half-typed ends, such as a trailing operator or `.`, are left level: rustfmt starts lines with those.
- **Indentation is text, not a column**: the anchor line's own leading whitespace plus one unit per level. Copies stay exact and nothing converts between tabs and spaces.
- **Inside token trees** (macro arguments) the tree is flat, so a line that starts with `.` or a binary operator is one level past the previous line, or level with it when that line is such a continuation too.
- **`TAB` in a minibuffer** reports `TAB is undefined`, as before, instead of inserting.
- **`indent_width` is at most 16**, checked where the other ranges are.

## Risks / Trade-offs

- [rustfmt has layouts the table misses: closure parameters aligned to their bar, a chain after a multi-line string, some operators in macros] → The rules are checked against real rustfmt-formatted sources during development, and the sample test holds every layout the table names.
- [A large buffer's tree is stale until its parse lands] → Openers and closers are read from the text; the next `TAB` corrects the rest.
