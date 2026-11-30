# Proposal

## Why

Agent thinking fills a session's transcript with dim blocks the user often doesn't read. A setting lets the user turn them off. Thoughts stay shown by default.

## What Changes

- New setting `hide_thoughts`, a boolean, bundled as `false`.
- When it is `true`, a session buffer doesn't show `agent_thought_chunk` updates, whether live or replayed. There is no block, no `Thought for <n>s` header and no row in a tool group.
- A hidden thought still ends the block that is streaming. Without that, messages before and after it could join into one block, because Codex's messages have no `messageId`.
- A reload (`C-x C-r`) applies the setting to thoughts that arrive afterwards. Thoughts already shown stay, and a thought that is streaming ends.
- ACP transcripts and the session's kept updates are unchanged. The setting only affects what is shown.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings`: adds the `hide_thoughts` boolean, its bundled default and how a reload applies it.
- `session-buffers`: thought chunks are not shown while `hide_thoughts` is true, and a hidden thought ends the block being streamed.

## Impact

- `crates/aiditor-core/settings.toml`: the bundled `hide_thoughts = false`, with a comment.
- `crates/aiditor-core/src/settings.rs`: the `Settings` field and a parse test.
- `crates/aiditor-core/src/agents.rs`: a check in `Core::output` for `Chunk::Thought`.
- `docs/editor.md`: note the setting in the session-buffer section.
- No dependencies and no ACP protocol changes.
