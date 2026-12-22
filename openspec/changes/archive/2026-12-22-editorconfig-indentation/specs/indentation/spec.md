# Spec Delta

## ADDED Requirements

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
