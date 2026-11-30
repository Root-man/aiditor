# Design

## Context

All thought chunks, live or replayed from `session/load`, go through `Core::output(id, text, Chunk::Thought(_))` in `agents.rs`. That function either appends to the block being streamed, when it is the same `Chunk`, or calls `end_stream` and pushes a new block. Thought blocks inside a run become group rows when the run's group forms, and `end_run` stops tracking thoughts that no group kept. Stream equality compares `Chunk` values, so `Chunk::Message(None) == Chunk::Message(None)`.

## Goals / Non-Goals

**Goals:** don't show thoughts, with one check in one place, and keep messages and groups as they are.

**Non-Goals:** removing thoughts that are already shown when the setting changes; a per-session or interactive toggle; asking the agent to think less, which `agent-select` effort already does.

## Decisions

- **Check at the top of `Core::output`.** When the chunk is `Chunk::Thought(_)` and `self.settings.hide_thoughts` is true, call `self.end_stream(id)` and return. This one place covers live and replayed chunks. The alternative was to filter in the `SessionUpdate::AgentThoughtChunk` arm. That has the same cost, but `output` already knows about streams and is where `end_stream` belongs.
- **End the stream instead of ignoring the chunk.** Doing nothing would let messages on either side of a thought join when both have `messageId: None` (Codex). It also matches today's rule that a thought between messages splits them. If a thought is streaming when the setting turns on, `end_stream` also ends it cleanly with its header.
- **Tool groups need no change.** Thoughts never end a run (`end_run` is called only for chunks that aren't rows), and `forms_group` counts tool calls only. A dropped thought simply isn't pushed, so the run and its group form as before.
- **Forward-only reload**, as `table_width` and `paste_fold_lines` do. Thoughts already shown are text in the rope, and taking them out would need block surgery for no clear benefit.

## Risks / Trade-offs

- [A long thinking phase now shows nothing new in the buffer] → The turn's working timer and the mode line's activity still show the agent is busy.
- [Hidden thoughts can't be got back without a reload and a session reload] → This is accepted. The ACP transcript keeps them.
