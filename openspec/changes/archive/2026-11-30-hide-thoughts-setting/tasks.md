# Tasks

## 1. Setting

- [x] 1.1 Add `hide_thoughts = false` with a one-line comment to `crates/aiditor-core/settings.toml`, and a `pub hide_thoughts: bool` field to `Settings` in `settings.rs`. Check that the defaults test asserts `!s.hide_thoughts`.
- [x] 1.2 Add a settings test: `hide_thoughts = true` parses to true, and `hide_thoughts = "yes"` is rejected with an error naming `hide_thoughts`. Check with `cargo test -p aiditor-core settings`.

## 2. Hiding thoughts

- [x] 2.1 At the top of `Core::output` in `agents.rs`, when the chunk is `Chunk::Thought(_)` and `settings.hide_thoughts` is set, call `end_stream(id)` and return. Check with the tests in 2.2.
- [x] 2.2 Add tests in `agents/tests.rs`, using the `thought` helper and the existing thought tests as models. With the setting on: a thought adds no block or `Thought for` line; `Hi` / thought / `there` with no `messageId` gives two blocks; tool call / thought / tool call gives one group with two rows; a thought shown before the setting turned on stays after a reload while a later one is not shown. Check with `cargo test -p aiditor-core agents`.

## 3. Docs and checks

- [x] 3.1 Note `hide_thoughts` in the session-buffer section of `docs/editor.md`, next to the thought blocks text. Check by reading the paragraph back.
- [x] 3.2 Check that `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass.
