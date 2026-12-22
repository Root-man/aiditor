# Design

## Context

`Settings::parse` merges the user's file over the bundled one key by key, deserializes with `deny_unknown_fields`, then checks ranges and names. A buffer's language is the display name its syntax gives (`Rust`, `HEEx`, or `Fundamental` for none). The layers and their order are decided in `docs/editor.md` (Indentation, Width and tabs); this change builds the lowest one.

## Goals / Non-Goals

**Goals:** one place that answers a buffer's indentation, computed when asked.

**Non-Goals:** using the answer (#559), any layer above `settings.toml`, other per-language settings, drawing tab chars at a given width.

## Decisions

- **`Core::indent(&self, &Buffer) -> Indent { width, tabs }`.** It takes the buffer, not a language name, because later layers depend on the file's path and project, and lives on `Core`, which knows both. Nothing is cached, so a reload needs no code. It is public because its first caller comes with #559.
- **Optional keys in language tables.** `languages` is a map of tables with two optional keys, and the answer falls back per key. The existing merge already lets a user table change one key of a bundled one.
- **Names are the language names in lower case**, as the `mode-line-<language>` faces are. The list sits beside `syntax::language` as a const, since asking that function for a name compiles its grammar's queries. Names are checked in `Settings::parse` after deserializing, as agents are, so the error can name the table. A test keeps the list, the languages and the bundled tables in step. The alternative, an enum of languages, would need a second mapping from the display name.
- **Bundled values.** Rust 4 as rustfmt; the others 2, as Prettier, `mix format` and Taplo. `indent_tabs = false` only for YAML, which forbids tabs, and Elixir and HEEx, whose formatter never writes them; the rest follow the top-level key.
- **`NonZeroUsize` for the width**, as `grep_workers`, so the type rejects 0 and negatives.

## Risks / Trade-offs

- [A user's top-level `indent_width` doesn't change a highlighted language, since bundled tables win] → This is the decided order; the bundled file's comment and `docs/configuration.md` say so.
