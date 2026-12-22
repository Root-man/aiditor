# Design

## Context

`Core::indent(&buffer)` answers width and tabs from the settings in effect, per property. File I/O runs in the file service on a blocking thread, one `FileOp` to one `Msg`. The core already asks for facts about visited files after the visit (`Head`, `LanguageVersion`): `Core::handle` looks for files not asked about yet and sends an operation.

## Goals / Non-Goals

**Goals:** a project's file can neither fail nor delay a visit.

**Non-Goals:** watching `.editorconfig`, drawing tabs at a given width, a tab width apart from the level width.

## Decisions

- **Its own operation, not part of `Open`.** `FileOp::EditorConfig { request, paths }` is sent when a file has not been asked about, and answered by `Msg::EditorConfig`. A slow or panicking read then can't affect the visit. Until the answer the settings apply; it arrives before a person can type. Reading inside `Open` would tie the two together.
- **`request` marks the files asked about.** Each file keeps the number of the request it waits for, 0 for none yet. A reload sets them to 0 and the same message asks again, all files in one operation. An answer to an older request is dropped, since blocking threads can finish out of order.
- **Values kept as `settings::Language`.** It already is an optional width and an optional style, so `Core::indent` puts it before the language's table. #563 goes in front of it.
- **Walk the directories here, parse with `ec4rs`.** `ec4rs::ConfigFiles::open` silently skips a file it can't open, and would block on a FIFO. The service's own `read` reports errors and refuses special files, and `ConfigParser` takes the text, decoded lossily so that a comment in another encoding does no harm. Files are applied outermost first, each into its own `Properties`, so one that fails to parse contributes nothing. `ec4rs` stops at the first bad line, so the whole file is skipped. Its `root = true` still counts, unless the bad line comes before the first section.
- **Resolve the three properties here, not with `use_fallbacks`.** That gives `indent_size` the value of `tab_width` even for files indented with spaces. The spec defaults `indent_size` to `tab` only when `indent_style = tab`, and `indent_size = tab` to `tab_width`. An `unset` value replaces an outer one in `ec4rs` and fails to parse as a value, so it ends up as not set.
- **Match section headers ourselves.** `ec4rs` 1.2.0 misses common globs: a wildcard ending a directory's name (`[apps/*/lib/*.ex]`), alternatives holding wildcards (`[{test*,spec*}.rs]`), `[app*/**]`; its 2.0 release candidate does too. Marking where directory names end fixed the first and broke `[apps/*/**.ex]`. So each header becomes a regex, run by the `grep-regex` the grep service already uses, and is rewritten to one that surely matches or doesn't before `ec4rs` parses the file. The regex runs in linear time, and a header over 1024 bytes, the length the spec asks for, matches nothing, so one hostile glob can't hang.
- **The width limit is the settings' own**, 16, applied to both `indent_size` and `tab_width`. A value out of range is dropped silently, as the spec asks for unsupported values.
- **Errors travel in the reply** and are logged by the core without echoing, so the visit's or reload's own message stays. Files in one request share a note.

## Risks / Trade-offs

- [A file with thousands of hostile headers still takes long, up to 0.15 s each] → It holds one background thread, no visit waits for it, and the files it answers for keep their values.
- [A backslash inside brackets, or before a brace inside braces, doesn't escape] → A `shortcut:` comment says so; 128 of the 130 official glob tests pass, the other two test this.
- [Of a numeric range over 1000 long, `{1..5000}`, only the first 1000 numbers match] → A `shortcut:` comment says so.
- [`indent_style = tab` with `indent_size` 4 and `tab_width` 8 means tabs mixed with spaces, which `Indent` can't express] → One tab per level, 4 columns wide.
- [`[*] indent_style = tab` reaches YAML and Elixir, whose bundled settings force spaces] → The decided order; projects that do this set a section for them.
