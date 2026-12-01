Scope: The whole project at `d3c9565` (`Performance benchmarks (#264)`), refreshing the scan made before #108 and M2; recorded on 2026-10-25, with the reported macOS/Linux grep comparison investigated through source inspection, targeted macOS measurements, profiling, and a temporary throughput prototype.

What this code does: aiditor is a keyboard-first Rust editor, with editor state in `aiditor-core`, filesystem/process work in `aiditor-services`, and a GPUI frontend in `aiditor`.

| # | Opportunity | Category | Where | Impact | Complexity | Fix |
|---|---|---|---|---|---|---|
| 1 | Normal shell exit leaves PTY handles and input threads alive until application shutdown. | Bug | [core/terminal.rs:716](../crates/aiditor-core/src/terminal.rs#L716), [services/terminal.rs:134](../crates/aiditor-services/src/terminal.rs#L134) | high | med | Send the existing terminal cleanup effect on exit and failed spawn before forgetting the terminal; verify resource release. |
| 2 | Recovery panics when the visited disk file has become binary/read-only. | Bug | [core/autosave.rs:60](../crates/aiditor-core/src/autosave.rs#L60) | high | med | Use the existing undoable `Buffer::replace` operation, which supports replacing read-only content, and cover recovery into a refused disk file. |
| 3 | Long-line redraw scans the hidden prefix and builds highlights outside the horizontal viewport. | Performance | [core/display.rs:154](../crates/aiditor-core/src/display.rs#L154), [core/display.rs:234](../crates/aiditor-core/src/display.rs#L234), [core/syntax.rs:209](../crates/aiditor-core/src/syntax.rs#L209) | high | med | Skip hidden prefixes directly where folds permit; limit highlight painting and conversion to the displayed ranges while retaining syntax context. |
| 4 | Terminal copy mode repeatedly counts an increasingly long soft-wrapped logical line. | Performance | [core/terminal.rs:296](../crates/aiditor-core/src/terminal.rs#L296) | high | med | Track the logical line's character count as rows are appended, resetting at a hard newline; preserve Unicode positions and colours. |
| 5 | Serial file opens dominate the roughly 960 ms complete grep on this Mac: opening alone takes about 844 ms. | Performance | [services/grep.rs:88](../crates/aiditor-services/src/grep.rs#L88), [services/files.rs:212](../crates/aiditor-services/src/files.rs#L212), [services bench:59](../crates/aiditor-services/benches/services.rs#L59) | high | high | Deferred to M5 in [#265](https://github.com/Root-man/aiditor/issues/265): add parallel file searches controlled by `grep_workers` in `settings.toml`, default `1`, preserving order, streaming, cancellation, and bounded queues. The prototype measured 439 ms with 4 workers and 380 ms with 8. |
| 6 | A failed replacement recovery write can be followed by deletion of the old recovery file. | Risk | [core/autosave.rs:25](../crates/aiditor-core/src/autosave.rs#L25), [core/autosave.rs:73](../crates/aiditor-core/src/autosave.rs#L73), [services/recovery.rs:21](../crates/aiditor-services/src/recovery.rs#L21) | high | high | Acknowledge successful persistence before marking a buffer tick auto-saved or deleting its previous recovery copy; retain the old copy and allow retry after failure. |
| 7 | `char_idx` walks the whole line just to inspect its final character. | Performance | [core/buffer.rs:639](../crates/aiditor-core/src/buffer.rs#L639) | low | low | Read the final character by index, handling an empty slice, instead of calling `chars().last()`. |

One smaller opportunity omitted: display construction collects all copy-mode properties before filtering to the viewport. File size alone was not treated as a finding.

#1: The core removes the terminal mapping before buffer cleanup, suppressing the cleanup effect. The service removes its retained handle only on `Kill` or `kill_all`; the input thread waits on a sender held by that handle. An earlier probe on this revision ran twelve `/bin/sh -c 'exit 0'` terminals: open descriptors rose from 9 to 33 and returned to 9 after `kill_all`.

#2: An earlier probe offered valid recovered text for a disk file containing bytes `[0, 1, 2]`. Opening it produced a read-only buffer; recovery's `insert(...).expect(...)` panicked with `ReadOnly`, leaving the buffer empty. `Buffer::replace` already has a test for an undoable replacement past read-only.

#3: Earlier optimized core-display probes, with parsing outside the timing, took about 41–44 ms per frame near the end of a 1 MB single line. The source walks each hidden prefix character; syntax also paints an array covering the requested whole lines. These are core display timings, not GPUI frame measurements.

#4: Earlier optimized copy-text probes with 120-column rows took about 5.5 ms for a logical line spanning 1,000 rows and 216–221 ms for 10,000 rows. Recounting the growing prefix on every wrapped row makes that part quadratic.

#6: An earlier probe forced the replacement write to fail by occupying its temporary-file path with a directory. The recovery worker logged the failure and processed the following deletion, leaving no old or replacement recovery copy. The recovered buffer still exists in memory, but a subsequent crash can lose its only remaining copy.

## Grep investigation (#5)

**Status:** Built in [#265 — Parallel project grep with configurable workers](https://github.com/Root-man/aiditor/issues/265): the opt-in `grep_workers` setting (default `1`) searches files on that many workers with ordered streaming delivery; see [Performance benchmarks](performance.md#grep-workers) for production measurements. The rest of this section records the original investigation.

**Measured conclusion:** opening files is the dominant bottleneck on this Mac. The original complete-search scenario reproduced at **965.7 ms median**. Instrumentation attributed **843.6 ms** to file opens out of a **959.8 ms** search; sampling located **91.6% of samples inside `__open`**. Reading bytes, regex work, traversal, and result handling are much smaller. This identifies the expensive operation; it does not identify which kernel component or security product makes that operation expensive.

A temporary parallel-file prototype reduced complete-search time from **933.4 ms with one worker to 379.6 ms with eight workers**, a **2.46× improvement**. Every ordered `Hit` matched production on this fixture. This supports bounded parallel file search as a refactor, but neither demonstrates a 10× improvement nor validates the production streaming/cancellation design.

### Environment and measurement boundaries

Measured on 2026-10-25 at `d3c9565`: Apple M5 Pro, 18 logical CPUs, ARM64, macOS 27.0.1 (26A434), Rust 1.99.0 (`b940084d7`), optimized release build with the repository's locked dependencies. Linux's approximately 95 ms remains the user's supplied comparison; no Linux execution or matching hardware/compiler comparison was performed here.

The temporary harness copied [the service benchmark](../crates/aiditor-services/benches/services.rs), retained its fixture and validation, and removed the **timed index and first-batch scenarios**. Production runs call the existing `grep::search`. All reported benchmark medians use [the existing helper](../benches/support.rs): warm-up followed by 21 batches. No unrelated benchmark was run. Temporary harnesses were built offline using installed dependencies; nothing was installed.

The fixture has two roots with 5,000 source files each, in 100 source directories total. Every source file is 1,063 bytes, with one Unicode hit after 50 ordinary lines. Including the two searched `.gitignore` files, the instrumented query read **10,630,018 bytes through 30,005 read calls**. Fixture construction and initial validation are outside timing, and the same files are reused across all repetitions within each invocation.

The timed search includes traversal, ignore rules, regex construction, file access, matching, result allocation, clock checks, and batch validation. It excludes prompt debounce, Tokio channel/task scheduling, and GUI rendering. The Python wrapper is outside the Rust operation timer.

### Reproduction and stage attribution

| Check | Median | Evidence / interpretation |
|---|---:|---|
| User's original macOS result | 999.674 ms | Supplied minimum 932.436 ms, maximum 1191.942 ms; Linux reported approximately 95 ms. |
| Isolated production scenario | 965.662 ms | Minimum 926.228 ms, maximum 1096.506 ms; reproduces the reported delay. |
| Production outside the execution sandbox, with sampling | 964.935 ms | Similar median; profiler overhead affects individual samples, so this is a control rather than the primary timing. |
| Production with fixture under `/private/tmp` | 912.757 ms | Minimum 879.069 ms, maximum 1014.202 ms; changing the default `/var/folders/...` location does not remove the large delay. |
| Instrumented production search | 959.906 ms | Similar to the uninstrumented baseline; component timings below include instrumentation overhead. |

The instrumented version kept the production walk and sink, splitting `search_path` into `File::open`, reader search, and explicit close. Its reader wrapper timed each read. With this configuration, locked `grep-searcher` 0.1.17 already uses reader search: mmap is disabled by default on both platforms. That dependency also declines mmap explicitly on macOS, so enabling it is not a fix here.

| Stage | Median per complete query | Interpretation |
|---|---:|---|
| File opens | 843.592 ms | About 88% of the instrumented query; roughly 84 µs per searched file. |
| File closes | 55.410 ms | About 6%. |
| Directory traversal and ignore processing | 27.838 ms | About 3%; parallelizing only the walker misses the dominant cost. |
| Search, including reads and result callbacks | 30.252 ms | About 3%. |
| Reads, included in the search row | 21.742 ms | Do not add this row again; only about 8.5 ms of the search row remains for decoding, matching, callbacks, and associated overhead. |

These are component medians over the 21 measured queries; they need not sum exactly to the median total. The uninstrumented eight-second `sample` profile recorded 5,370 main-thread samples: **4,920 in `__open` (91.6%)**, **201 in `close` (3.7%)**, and **72 in `read` (1.3%)**. The dominant call chain was `search_with_clock → Searcher::search_path → File::open → open → __open`. Sampling proportions are statistical evidence, not exact duration accounting.

### Security-software attribution

Read-only checks found active **Microsoft Defender Endpoint Security** and **Elastic Endpoint Security** extensions. Defender reported real-time protection enabled. This makes endpoint-security overhead a concrete hypothesis, but neither extension presence nor the `__open` stack attributes the measured latency to a particular product. There is no evidence specifically implicating XProtect.

Defender's scan-statistics query returned `No Data`. [Microsoft's diagnostic guide](https://learn.microsoft.com/en-ie/defender-endpoint/mac-support-perf) describes separately enabling scan statistics and notes their collection limits; no Defender diagnostic configuration, exclusion, or protection setting was changed. A deeper Instruments System Trace attempt timed out and produced no usable attribution; the successful application sampling remains the profiling evidence.

The repeated warmed measurements and the alternate temporary directory rule out neither ongoing security checks nor ordinary filesystem overhead. They do show that another ordinary invocation, or moving the fixture to `/private/tmp`, does not make this a Linux-speed search. Attribution to Defender versus Elastic versus another kernel/filesystem cost would require additional targeted telemetry or a separately approved controlled security-policy comparison. No protection was disabled.

### Parallel-search experiment

The diagnostic prototype enumerated the same ordered file set, distributed file searches across workers, reused one matcher/searcher per worker, and restored file order before delivering the results. Its single-worker control uses the same prototype path. Before timing each worker count, all fields of all 10,000 ordered hits were compared with production and matched.

| Workers | Median | Minimum | Maximum | Speedup over prototype with 1 worker |
|---|---:|---:|---:|---:|
| 1 | 933.371 ms | 909.003 ms | 949.731 ms | 1.00× |
| 2 | 565.392 ms | 542.680 ms | 650.487 ms | 1.65× |
| 4 | 439.049 ms | 372.427 ms | 506.944 ms | 2.13× |
| 8 | 379.555 ms | 359.662 ms | 403.987 ms | 2.46× |

This experiment measures **complete-search throughput only**. It buffers results until completion and does not implement production streaming, cancellation, or early global-limit termination. It is not a replacement implementation. The measurements were sequential on one machine, not randomized cross-platform trials; their large improvement supports the direction, while exact ratios can vary. The diminishing return above four workers also means worker count should remain bounded.

### Proposed change and acceptance criteria

Built in [#265](https://github.com/Root-man/aiditor/issues/265) as proposed below; the criteria are kept as the record of what it was built against. Expose the worker count as the positive integer `grep_workers` in `settings.toml`, with bundled default `1`. One worker preserves serial searching; a higher configured count bounds concurrent file searches. Use the existing settings validation and reload path, with changes applying to the next search and an active search retaining its captured count.

Keep the existing ordered, ignore-aware walk initially and overlap file searches within that configured bound. Retain a searcher per worker. A coordinator should own the public `cancelled` and `send` callbacks and deliver incremental chunks in current root/walk/line order. Bound in-flight files and result queues, and stop outstanding work when cancelled or when the ordered global cap is reached. The setting crosses the core configuration and service boundary, so this row's complexity is now high.

Locked `ignore` 0.4.33 ignores `sort_by_file_name` when using `build_parallel`, so a direct builder substitution would break [the specified order](editor.md#subsystems) and its test (`lists_roots_in_order_and_files_in_path_order` in `crates/aiditor-services/src/grep.rs`). The proposal needs parallel **file searching**, not just a parallel directory walk. Keeping every file open or caching all file contents would introduce descriptor limits or invalidation responsibilities; neither is needed for this refactor.

- **Given** `grep_workers` is omitted or set to `1`, **when** project grep runs, **then** it uses one file-search worker and preserves serial behavior.
- **Given** a valid `grep_workers = N` greater than one and enough files, **when** project grep runs, **then** file searches overlap with at most N workers and deliver the same ordered hits as a one-worker search.
- **Given** the worker setting changes and is reloaded, **when** the next search starts, **then** it uses the new count; an already-running search keeps its captured count.
- **Given** a zero, negative, or non-integer worker setting, **when** settings load or reload, **then** the existing error path reports it and retains the last valid settings, or bundled defaults at startup.
- **Given** files in several roots whose searches finish out of order, **when** results are delivered, **then** their root, walk, and line order matches today's service.
- **Given** one large matching file, **when** it is still being searched, **then** hits stream at the existing approximate 50 ms checks rather than waiting for file completion.
- **Given** a superseding query or cancellation, **when** workers and the coordinator observe it at their file/match/send checks, **then** they stop work and the coordinator emits no further results for that search.
- **Given** more than 10,000 hits, **when** the default search reaches its cap, **then** exactly the first 10,000 ordered hits and one final completion are delivered, and unnecessary work stops.
- [x] Preserve ignore rules, binary handling, Unicode columns, unreadable-file handling, and the existing callback API for production, headless, benchmark, and test callers (the cancel check is now `Sync`, as workers call it).
- [x] Bound worker count, queued work, and buffered results; cover cancellation while queues are full and an earlier file is slow.
- [x] Validate production streaming and cancellation through behavioral tests; the throughput prototype does not establish these properties.
- [ ] Repeat complete-search measurements after implementation; separately obtain approval before running other benchmark scenarios, including first-batch latency. Validate on Linux before treating this as a cross-platform improvement.

Temporary diagnostic artifacts are under `/private/tmp/aiditor-grep-investigation-20261025/`: `baseline.rs`, `src/main.rs`, `src/parallel.rs`, `src/instrumented.rs`, `src/stats.rs`, `baseline.sample.txt`, per-run TSV/log files, and `summary.json`. They are investigation artifacts, not repository implementation code. The table and component measurements above preserve the results if that temporary directory is later removed.

## Verification and limits

The earlier scan on this revision passed 570 Rust core/service tests with one ignored, plus 21 Python benchmark-reporting tests. Those tests and the earlier non-grep probes were not rerun for this investigation. The new work reproduced the authorized grep scenario, cross-checked application sampling against per-stage timing, changed fixture location, and compared the parallel prototype against every ordered production hit. The deferred task is recorded in `docs/roadmap.yaml` and GitHub issue #265. Repository implementation code is unchanged.

Start with: **1 and 2**, because existing cleanup/replacement operations address concrete bugs with limited changes. **6** also deserves early attention because failed recovery persistence can remove the remaining on-disk copy. **5 is deferred to M5 in [#265](https://github.com/Root-man/aiditor/issues/265)**, with configurable parallelism defaulting to one worker.

Not checked: GUI runtime behavior, Linux execution, other benchmark scenarios, or production parallel-search streaming/cancellation; the optional `ponytail-audit` skill was unavailable. File-open latency is measured, but attribution to a specific security product or kernel component remains unproven.

## M6 scan, 2026-11-09

Scope: the 52 commits after #404 (`34f6a0b..0f74a9b`): `aiditor-core`'s `agents/*`, `display.rs`, `frame.rs`, `buffer.rs`, `motion.rs`, `window.rs` and `workspace_list.rs`, `aiditor`'s `editor.rs` and `element.rs`, and `aiditor-services`' `agents.rs`, read against the [2026-11-08 full benchmark run](measurements/2026-11-08-full-benchmarks/README.md), with probes in a temporary worktree.

What this code does: M6 built the interactive agent session buffer: streamed markdown, tool-call blocks and groups, questions, chips and a prompt pane docked at the bottom. The fixes are the `fix-m6-refactor-scan-findings` change, measured in [2026-11-09-scan-fixes](measurements/2026-11-09-scan-fixes/README.md).

| # | Opportunity | Category | Where | Impact | Complexity | Status |
|---|---|---|---|---|---|---|
| 1 | Once one property is added out of order, the buffer never uses the sorted lookup again, so every later frame and line motion scans all of the transcript's properties. | Performance | `buffer.rs` (`add_property`, `stored_properties_near`) | high | med | Done: a sorted index (`by_start`, `reach`) beside the stored properties; layering order unchanged. |
| 2 | `display::build` scans the nearby properties for icons on every char. | Performance | `display.rs` (`build`) | med | low | Done: icons collected once, found with a moving cursor; line faces once per line. |
| 3 | An open tool call rebuilds its whole output on each chunk, though it shows 20 lines and a count. | Performance | `agents.rs` (`append_tool_output`, `show_tool`) | med | med | Done: open calls past the cut append and extend the `… N more lines` fold. |
| 4 | Workspace-list code lives inside the generic display (`build` and `mode_line`). | SOLID: open/closed | `display.rs`, `frame.rs` | med | med | Done: `Snapshot::decorate` in `workspace_list.rs`, called from `frame.rs`. |
| 5 | Each frame with new chunks re-parses and diffs the whole streamed message: 44 ms per frame for a 5,000-line reply. | Performance | `agents.rs` (`render_stream`), `agents/render.rs` | med | high | Done: only the last top-level block re-renders, checked against a full render in debug builds. |
| 6 | Session blocks keep a start marker plus a hand-kept length; RET and TAB each run a chain of "what's at point" probes. | SOLID: open/closed | `agents.rs`, `agents/groups.rs` | med | high | Done: end markers (an `Advance` start marker for the working line); TAB dispatches on `Session::block_at`. RET keeps its probes, whose tool and chip rules differ from TAB's. |
| 7 | `has_folds()` scans every property on each call. | Performance | `buffer.rs`, `motion.rs` | low | low | Done: a fold count. |
| 8 | "Find the session, then its buffer" repeated 7 times, plus 8 `expect("found above")` re-lookups. | Lean | `agents.rs` | low | low | Done: `Core::session_buffer`; 3 sites that also read `self.index` or `self.chips` keep the two lookups. |
| 9 | The whole `Theme` is cloned in `paint` on every frame. | Performance | `element.rs` | low | low | Done: decoration colours resolved in `prepaint`. |
| 10 | The mode-line name is built with `<workspace>` and cut off again in `frame.rs`. | Smell | `frame.rs` | low | low | Dropped: leaving the suffix out in `display::mode_line` adds a parameter to the 10-parameter `display::build` and deletes nothing. |
| 11 | `table_line`, `line_indent` and `unfolded_line` allocate a `Vec` of nearby properties per line. | Performance | `window.rs`, `buffer.rs` | low | med | Done: they iterate `stored_near`. |
| 12 | `echo_area` is one 200-line function. | Smell | `editor.rs` | low | med | Done: `completion_row`. |

Three smaller ones were left out: `terminal_tool` scans every tool per output chunk, `tool_update` clones the whole `ToolCall` on each update, and the agent tests take up 6,400 lines of `agents.rs`.

#1: 19 of 229 agent tests turned the sorted flag off, every question test among them and both tests with thoughts inside a tool group. A probe with the bench's 5,000-line session (10.5k properties) measured a clean frame at 0.21–0.31 ms sorted and 51–55 ms unsorted.

#2: copy mode measured 302 µs colored and 62 µs plain at `0f74a9b` (#404: 204 and 52). The colored scroll pair's remaining gap to #404 (4.17 against 3.12 ms) had another cause, not found.

#3: 14.7 ms per frame at 5 MB of open output and 3.3 ms at 500 KB, past a 120 Hz frame.

The 2026-11-08 report said "unchanged benchmark sources", but #457 (`3819d1f`) added a table to the `hot-stream` fixture, so its shown-clean, dirty and first-show comparisons aren't like-for-like.

Start with: **#1**, the biggest win (about 170× on long sessions after any question or grouped thought), inside `buffer.rs`; then **#2**, a small change with a measured gain.

Not checked: GPUI paint timing, Linux, and the cause of the remaining copy-mode scroll regression; `markdown.rs` tables, `questions.rs` and `services/files.rs` were not read in depth during the scan.

## Architecture review, 2026-11-12

The 2026-11-11 architectural review of the core, carried out as the `architecture-review-refactors` change in the order #4, #3, #2, #1, #5. Measured in [2026-11-12-architecture-review](measurements/2026-11-12-architecture-review/README.md) on one Linux host.

| # | Problem | Outcome |
| ---: | --- | --- |
| 1 | A session keeps seven parallel collections, each with its own markers. | Done: one ordered block list, each block with a start and end marker, written by one function and checked against a full render in debug builds. Dirty-stream and first-show frames 2.5 → 1.2 ms. |
| 2 | Parsing runs on the UI thread: about 21 ms per `/*` keystroke at 10k lines, 186–445 ms at 100k. | Done: buffers over 64 KiB parse in a service and draw with the shifted old tree until the new one arrives; the locals index is kept across rebuilds. The 100k-line `/*` pair 485 → 4.3 ms. |
| 3 | A buffer's kind is spread over flat fields and side maps polled after every message. | Done: `Buffer::kind` and `FileState`; every kill goes through one function that emits the terminal and agent effects, and the three sync passes stopped polling. |
| 4 | The effect runner is written four times. | Done: one runner in `aiditor-services`, used by the app, `tests/scenario.rs` and `tests/file_sync.rs`; `aiditor-headless` keeps its synchronous loop. |
| 5 | The 13 passes at the end of `Core::handle` run after every message. | Done: the watch set cost 1.05 ms per message with 200 file buffers, over the 20 µs threshold; it is now kept behind a `dirty` flag, 11.6 µs. |

Correction: the review said #1 would retire the `buffer.rs` marker shortcut. It does not reduce the marker count: properties, not block bookkeeping, hold most markers. Typing in a 5,000-line transcript's prompt meets **21,010 markers** before and after #1 (52.8 µs per keystroke), the input for a later decision on a faster marker store.

## Refactor scan, 2026-11-17

A scan of the whole repo found 20 problems, fixed as the `fix-2026-11-17-refactor-scan-findings` change. Timings are `hot_paths` medians on one macOS host, before and after each change.

| # | Problem | Outcome |
| ---: | --- | --- |
| 1 | Sending a big paste freezes: `user_lines` counts the text's chars once per line. | Done: counted once. |
| 2 | A stale `top_row` past the top line's wrapped rows panics redisplay every frame. | Done: clamped in `window_rows` and `Window::shown`. |
| 3 | Each prompt repaint removes properties over the transcript. | Done: removed only when the prompt holds some. The frame after a keystroke in the 5,000-line session 509 → 217–245 µs. |
| 4 | Session search sends whole JSONL lines to the core, which cuts them. | Done: `said` runs in the grep worker; hits arrive at most 500 chars, and lines without said text no longer count toward the limit. |
| 5 | `C-c C-k` answers the oldest request, not the one at point. | Done: the request at point first, as `C-c C-y`. |
| 6 | `revert-buffer`'s `RET` means Yes. | Done: `No` first. |
| 7 | `find-file` reads any file, however big. | Done: over 256 MiB, `files::read` fails with `<path>: file too large (<n> MiB)`. The check is in `files::read`, so revert, diff, the change check and the save's disk check refuse such files too. |
| 8 | A grep hit's label repeats its line's text. | Done: `<root>/<path>:<line>`. |
| 9 | The project file prompt builds its candidates twice. | Done: opened empty, its files passed to `add_candidates` once. |
| 10 | Two language tables: files and Markdown fences. | Done: one `syntax::language`; fences take full names and every extension. |
| 11 | After a resize the modeline keeps the old width until the next message. | Done: `request_animation_frame` after `Msg::Resize`; checked on macOS by maximising, full screen and drag-resizing. |
| 12 | Saving the same bytes twice before the first reply conflicts. | Done: bytes already on disk count as written. |
| 13 | `agents.rs` is 10,105 lines. | Done: moves only, into `agents/tests.rs`, `asks.rs`, `tools.rs` and `config.rs`; `agents.rs` is 1,718 lines. |
| 14 | A wrapped window lays out `rows` lines, not rows. | Done: `display::build` counts at least the visual rows each line takes. 600-char paragraphs in a 50-row window 1.38 ms → 224 µs. |
| 15 | The frontend re-parses the grep label for its line number. | Done: the core puts the range in `Minibuffer::syntax`; `numbered` is gone. |
| 16 | Grammars without locals record edited nodes. | Done: guarded by `grammar.locals`. |
| 17 | `*Messages*` grows without bound. | Done: it keeps its last 1,000 lines, without undo. |
| 18 | A grep match starting inside a char panics the worker. | Done: column 0. |
| 19 | `aiditor --wait +LINE` leaves point where it was in a window already showing the file. | Done: every window of the terminal's workspace showing it moves. |
| 20 | Rolling back a pinned session loses the pin. | Done: the pin moves to the fork. |

#14: under word wrap a row can hold one more char, in the marker's column, so the count uses `width + 1` there to stay a lower bound; the design's `ceil(chars / width)` could leave the last row blank.

Run: `cargo test --workspace` (core 1,052, services 121), `cargo clippy --workspace` clean, and `hot_paths` with the new `hot-display/wrapped-600-char-paragraphs-50-rows` case.

Not checked: Linux, and a 200 MiB file opening (#7's "just under the limit").

## Refactor scan, 2026-11-23

A scan of the whole repo found 10 problems, fixed as the `fix-2026-11-23-refactor-scan-findings` change. Only #1 changes behavior.

| # | Problem | Outcome |
| ---: | --- | --- |
| 1 | A second stage, unstage or discard in the diff view runs while git still runs the first, and the two collide on `index.lock`. | Done: `DiffList::updating` refuses them with `Git is still updating` until git fails or the refreshed list is taken. Three tests that chained updates now fail each one first. |
| 2 | `render_sessions` and `render_diff_list` repeat the point lookup, the line writer and the window loop. | Done: `Core::list_point`, `Buffer::set_lines` and `Core::place_list_point`. |
| 3 | `display::build`'s main loop and `rest` repeat the fold lookup. | Done: one `fold_at`; folds now win over an `AlignRight` inside one, and no test changed. |
| 4 | Git code fills half of `services/files.rs`. | Done: moves only, into `git.rs`. `terminal_git`, added after the scan, moved too. `files::read` stays `pub`, since the frontend and the integration tests use it. |
| 5 | Six hand-written walks over a layout's windows. | Done: `Windows::iter()`. |
| 6 | 37 core `pub fn`s no other crate uses. | Done: `pub(crate)`. `Ctx::start_timer`, `Ctx::cancel_timer`, `Core::this_command` and `Window::ring` were then only called by tests and became `#[cfg(test)]`; none was deleted or put back to `pub`. |
| 7 | A `row` closure in `Editor::render` copies the free `row`. | Done: deleted, with the same copy in the workspace modeline. |
| 8 | Four copies of "run git, answer stdout or stderr". | Done: `git_output`. `git_update`'s `Apply` step and `side_bytes` keep their own handling. |
| 9 | A stale doc line above `list_requests`. | Done: deleted. It's a private field, not a function. |
| 10 | `FrameElement::prepaint` holds the terminal paint and two copies of the cursor run. | Done: `terminal_paint` (seven parameters) and `cursor_run`. A terminal cursor replaces the text cursor and the char under it together. |

Run on Linux: `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` passes (core 1,144, services lib 154, frontend 64). `attachment_picker_keeps_the_session_visible_and_control_return_inserts_a_chip` failed once under the workspace run's load and passed alone and in the frontend run.

On macOS, CI's `macos-latest` job ran fmt, clippy and the tests after the rebase onto #555, and passed.

Checked by hand on macOS: with a terminal and a file buffer open, the block, beam and hollow cursors draw as before (#10).
