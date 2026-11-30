# Spec Delta

## ADDED Requirements

### Requirement: Hiding agent thoughts
Settings SHALL accept a boolean `hide_thoughts`, bundled as `false`. A value of the wrong type SHALL reject the settings file through the existing error flow, keeping the last valid settings, or the bundled defaults at startup. Reloading SHALL apply it to thought chunks that arrive afterwards.

#### Scenario: Thoughts show by default
- **WHEN** the settings file doesn't set `hide_thoughts`
- **THEN** `hide_thoughts` is `false`

#### Scenario: Turning thoughts off
- **WHEN** the settings file sets `hide_thoughts = true`
- **THEN** the settings load with `hide_thoughts` true

#### Scenario: A wrong type is rejected
- **WHEN** the settings file sets `hide_thoughts = "yes"`
- **THEN** an error naming `hide_thoughts` is shown and the previous settings stay
