# Spec Delta

## ADDED Requirements

### Requirement: Indentation width and style
Settings SHALL accept a positive integer `indent_width`, bundled as 4, the columns of one indent level, and a boolean `indent_tabs`, bundled as `false`, whether indentation uses tabs. They SHALL apply to a buffer whose language has no value of its own, including one with no language. Reloading SHALL apply a change to open buffers.

#### Scenario: A file with no language
- **GIVEN** the settings file sets `indent_width = 3` and `indent_tabs = true`
- **WHEN** `a.txt` is visited
- **THEN** its indentation is 3 columns wide, with tabs

#### Scenario: Reloading with files open
- **GIVEN** `a.rs` and `a.txt` are open
- **WHEN** the settings file changes `indent_width` and Rust's `indent_width` and `C-x C-r` reloads it
- **THEN** each open buffer's indentation has its new width

### Requirement: Indentation per language
Settings SHALL accept `[languages.<name>]` tables holding `indent_width`, `indent_tabs` or both, each overriding the top-level value for buffers in that language; a key a table leaves out SHALL take the top-level value. The names SHALL be `javascript`, `typescript`, `tsx`, `rust`, `elixir`, `heex`, `yaml`, `markdown` and `toml`. A user table SHALL change single keys of the bundled one.

#### Scenario: Bundled widths
- **WHEN** no user settings file exists
- **THEN** Rust indents by 4 spaces and every other named language by 2 spaces

#### Scenario: A language's value wins over the top-level one
- **WHEN** the settings file sets only `indent_width = 8`
- **THEN** Rust keeps its bundled width of 4 and a file with no language uses 8

#### Scenario: One key of a bundled table
- **WHEN** the settings file sets `[languages.rust] indent_tabs = true`
- **THEN** Rust indents with tabs and keeps its bundled width of 4

#### Scenario: A key the table leaves out
- **WHEN** the settings file sets only the top-level `indent_tabs = true`
- **THEN** Rust, whose bundled table sets no `indent_tabs`, indents with tabs, and YAML, whose table sets it to `false`, with spaces

### Requirement: Bad indentation settings are rejected
A width that is not a positive integer, an `indent_tabs` that is not a boolean, an unknown key in a language's table or an unknown language name SHALL reject the settings file through the existing error flow, with an error naming the key, keeping the last valid settings, or the bundled defaults at startup.

#### Scenario: Bad width or type
- **WHEN** the settings file sets `indent_width` to 0, -2 or `"wide"`, or `indent_tabs` to `"yes"`, at the top level or in a language's table
- **THEN** the settings error names the key and the previous settings stay

#### Scenario: Unknown language
- **WHEN** the settings file has a `[languages.rsut]` table
- **THEN** the settings error names `languages.rsut` and the previous settings stay
