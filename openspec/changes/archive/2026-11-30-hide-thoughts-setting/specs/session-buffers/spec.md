# Spec Delta

## ADDED Requirements

### Requirement: Hidden thoughts
While `hide_thoughts` is true, a session buffer SHALL NOT show an agent thought chunk, live or replayed: no thought block, no `Thought for <n>s` line and no thought row in a tool group. A hidden thought chunk SHALL still end the block being streamed, so a message chunk after it starts a new block even when it carries the same `messageId`, or none, as the message before it. A hidden thought SHALL NOT end a run of tool calls. Thoughts shown before `hide_thoughts` became true SHALL stay; a thought streaming when it becomes true SHALL end with the text it has.

#### Scenario: A thought is not shown
- **GIVEN** `hide_thoughts` is true
- **WHEN** the agent streams the thought chunk `hmm` and ends the turn
- **THEN** the transcript holds no block for it and no `Thought for` line

#### Scenario: Messages around a hidden thought stay apart
- **GIVEN** `hide_thoughts` is true
- **WHEN** the agent streams the message chunk `Hi` with no `messageId`, the thought chunk `hmm`, then the message chunk `there` with no `messageId`
- **THEN** the transcript holds the blocks `Hi` and `there`, each followed by a blank line

#### Scenario: A hidden thought inside a tool group
- **GIVEN** `hide_thoughts` is true
- **WHEN** the agent sends a tool call, the thought chunk `hmm`, then a second tool call
- **THEN** one group holds the two calls as its only rows

#### Scenario: A replayed thought is not shown
- **GIVEN** `hide_thoughts` is true
- **WHEN** a session is loaded whose history holds a thought chunk
- **THEN** the replayed transcript holds no block for it

#### Scenario: Shown thoughts stay after a reload
- **GIVEN** a thought `hmm` is shown
- **WHEN** `hide_thoughts = true` is set and the settings are reloaded
- **THEN** `hmm` is still shown, and a later thought chunk is not
