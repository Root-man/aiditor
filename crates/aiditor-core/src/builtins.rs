//! The built-in commands.

use agent_client_protocol_schema::v1::SessionConfigOptionCategory::{Model, ThoughtLevel};

use crate::Core;
use crate::command::{ArgSpec, Args, Command, Prefix, Preview};
use crate::key::{Key, KeyCode};
use crate::settings::LineNumbers;

/// Completes the first prompt over the projects' names and leaves the others free.
fn projects_then_free(core: &Core, args: &Args) -> Vec<String> {
    match args.strings.len() {
        0 => core.project_names(false),
        _ => Vec::new(),
    }
}

fn projects_then_agents(core: &Core, args: &Args) -> Vec<String> {
    match args.strings.len() {
        0 => core.project_names(false),
        _ => (core.project_arg(args).ok())
            .map_or_else(Vec::new, |i| core.enabled_agents(&core.projects[i].project)),
    }
}

/// The file a file prompt's candidate names; a directory gives none.
fn preview_file(core: &Core, candidate: &str) -> Option<Preview> {
    let base = core.prompts.completion_base()?;
    (!candidate.ends_with('/')).then(|| Preview::File(base.join(candidate)))
}

/// The built-in commands, each with its spec.
pub(crate) fn builtins() -> Vec<Command> {
    vec![
        Command {
            name: "self-insert-command",
            spec: ArgSpec::default(),
            handler: |ctx, args| {
                let c = match ctx.core.this_keys.last().map(|key| key.code) {
                    Some(KeyCode::Char(c)) => c,
                    _ => return Err("self-insert-command must be run by a character key".into()),
                };
                // Typed in a session's read-only transcript, it goes to the prompt area.
                if ctx.core.current().prompt().is_some() && ctx.prompt_line().is_none() {
                    let at = ctx.drafting_point();
                    ctx.goto(at)?;
                }
                ctx.insert_n(c.encode_utf8(&mut [0; 4]), args.count(), false)
            },
        },
        Command {
            name: "newline",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.newline(args.count()),
        },
        Command {
            name: "electric-newline-and-maybe-indent",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.newline(args.count()),
        },
        Command {
            name: "indent-for-tab-command",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.indent_for_tab(),
        },
        Command {
            name: "open-line",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.insert_n("\n", args.count(), true),
        },
        Command {
            name: "delete-char",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.delete_char(args.prefix.is_none(), args.count()),
        },
        Command {
            name: "delete-backward-char",
            spec: ArgSpec::default(),
            handler: |ctx, args| {
                ctx.delete_char(args.prefix.is_none(), args.count().saturating_neg())
            },
        },
        Command {
            name: "minibuffer-directory-delete-char",
            spec: ArgSpec::default(),
            handler: |ctx, args| match ctx.core.component_start() {
                Some(start) if args.prefix.is_none() && !ctx.core.windows.window.active() => {
                    ctx.delete_to(start)
                }
                _ => ctx.delete_char(args.prefix.is_none(), args.count().saturating_neg()),
            },
        },
        Command {
            name: "kill-word",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.kill_to(ctx.word_end(args.count())),
        },
        Command {
            name: "backward-kill-word",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.kill_to(ctx.word_end(args.count().saturating_neg())),
        },
        Command {
            name: "kill-line",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.kill_line(args.prefix),
        },
        Command {
            name: "kill-region",
            spec: ArgSpec {
                region: true,
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.kill_region(args.region, false),
        },
        Command {
            name: "kill-ring-save",
            spec: ArgSpec {
                region: true,
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.kill_region(args.region, true),
        },
        Command {
            name: "copy-relative-path",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.copy_path(true),
        },
        Command {
            name: "copy-absolute-path",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.copy_path(false),
        },
        Command {
            name: "yank",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.yank(args.prefix),
        },
        Command {
            name: "yank-pop",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.yank_pop(args.count()),
        },
        Command {
            name: "forward-char",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.forward_char(args.count()),
        },
        Command {
            name: "backward-char",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.forward_char(args.count().saturating_neg()),
        },
        Command {
            name: "next-line",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.next_line(args.count()),
        },
        Command {
            name: "previous-line",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.next_line(args.count().saturating_neg()),
        },
        Command {
            name: "forward-word",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.forward_word(args.count()),
        },
        Command {
            name: "backward-word",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.forward_word(args.count().saturating_neg()),
        },
        Command {
            name: "move-beginning-of-line",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.line_end(args.count(), false),
        },
        Command {
            name: "move-end-of-line",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.line_end(args.count(), true),
        },
        Command {
            name: "beginning-of-buffer",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.buffer_end(args.prefix, false),
        },
        Command {
            name: "end-of-buffer",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.buffer_end(args.prefix, true),
        },
        Command {
            name: "scroll-up-command",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.scroll_command(args.prefix, 1),
        },
        Command {
            name: "scroll-down-command",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.scroll_command(args.prefix, -1),
        },
        Command {
            name: "toggle-truncate-lines",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                let buffer = ctx.core.current_mut();
                buffer.truncate_lines = !buffer.truncate_lines;
                let state = if buffer.truncate_lines {
                    "enabled"
                } else {
                    "disabled"
                };
                ctx.core.echo(format!("Truncate long lines {state}"));
                Ok(())
            },
        },
        Command {
            name: "display-line-numbers-mode",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                let setting = ctx.core.settings().line_numbers;
                let buffer = ctx.core.current_mut();
                if !buffer.numbered() {
                    return Err("No line numbers in this buffer".into());
                }
                let hidden = buffer.line_numbers(setting) == LineNumbers::Off;
                buffer.line_numbers = Some(hidden);
                let state = if hidden { "enabled" } else { "disabled" };
                ctx.core.echo(format!(
                    "Display-Line-Numbers mode {state} in current buffer"
                ));
                Ok(())
            },
        },
        Command {
            name: "recenter-top-bottom",
            spec: ArgSpec::default(),
            handler: |ctx, args| {
                ctx.recenter(args.prefix);
                Ok(())
            },
        },
        Command {
            name: "undo",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                ctx.undo(false);
                Ok(())
            },
        },
        Command {
            name: "undo-redo",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                ctx.undo(true);
                Ok(())
            },
        },
        Command {
            name: "save-buffer",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.resolve_conflict("save-buffer", args),
        },
        Command {
            name: "save-buffers-kill-terminal",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.save_buffers_kill_terminal(args),
        },
        Command {
            name: "find-file",
            spec: ArgSpec {
                navigates: true,
                unselected: true,
                prompts: &["Find file: "],
                files: Some(0),
                preview: Some(preview_file),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.find_file(&args.strings[0]),
        },
        Command {
            name: "project-create",
            spec: ArgSpec {
                prompts: &["Project name: ", "Primary root: "],
                files: Some(1),
                directories: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.create_project(&args.strings[0], &args.strings[1]),
        },
        Command {
            name: "project-save",
            spec: ArgSpec {
                project: true,
                prompts: &["Save project: "],
                completion: Some(|core, _| core.project_names(true)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.save_project(&args),
        },
        Command {
            name: "project-add-root",
            spec: ArgSpec {
                project: true,
                prompts: &["Project: ", "Add root: "],
                completion: Some(projects_then_free),
                files: Some(1),
                directories: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.add_root(&args),
        },
        Command {
            name: "project-remove-root",
            spec: ArgSpec {
                project: true,
                prompts: &["Project: ", "Remove root: "],
                completion: Some(|core, args| match args.strings.len() {
                    0 => core.project_names(false),
                    _ => core.root_paths(args),
                }),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.remove_root(&args),
        },
        Command {
            name: "project-set-default-agent",
            spec: ArgSpec {
                project: true,
                prompts: &["Project: ", "Default agent: "],
                completion: Some(projects_then_agents),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.set_default_agent(&args),
        },
        Command {
            name: "project-set-watch",
            spec: ArgSpec {
                project: true,
                prompts: &["Project: ", "Watch: "],
                completion: Some(|core, args| match args.strings.len() {
                    0 => core.project_names(false),
                    _ => vec!["true".into(), "false".into()],
                }),
                preselect: Some(|core, args| {
                    core.project_arg(args)
                        .ok()
                        .map_or(0, |i| usize::from(!core.projects[i].project.watch))
                }),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.set_watch(&args),
        },
        Command {
            name: "project-open-file",
            spec: ArgSpec {
                navigates: true,
                project: true,
                prompts: &["Project: "],
                completion: Some(projects_then_free),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.open_project_file(&args),
        },
        Command {
            name: "project-switch",
            spec: ArgSpec {
                project: true,
                prompts: &["Switch to project: "],
                completion: Some(projects_then_free),
                ..ArgSpec::default()
            },
            handler: |ctx, args| {
                ctx.core
                    .switch_project(args.project.expect("project argument"))
            },
        },
        Command {
            name: "project-index",
            spec: ArgSpec {
                project: true,
                prompts: &["Project: "],
                completion: Some(projects_then_free),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.index_project(args.project.expect("project argument"), false),
        },
        Command {
            name: "project-capture-environment",
            spec: ArgSpec {
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.recapture_environment(),
        },
        Command {
            name: "getenv",
            spec: ArgSpec {
                workspace: true,
                prompts: &["Get value of environment variable: "],
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.getenv(args),
        },
        Command {
            name: "project-find-file",
            // Asks its own question, so it can start indexing before the prompt opens.
            spec: ArgSpec {
                navigates: true,
                workspace: true,
                unselected: true,
                preview: Some(|core, c| {
                    let finder = core.prompts.minibuffer.as_ref()?.finder.as_ref()?;
                    Some(Preview::File(finder.path(c)))
                }),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.project_find_file(args),
        },
        Command {
            name: "project-grep",
            // Asks its own question, which names the project; the hits are matched already.
            spec: ArgSpec {
                navigates: true,
                workspace: true,
                grep_hits: true,
                filter: Some(crate::command::Filter::Items(|_, items| {
                    (0..items.len()).collect()
                })),
                preview: Some(crate::grep::preview),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.project_grep(args),
        },
        Command {
            name: "workspace-new",
            spec: ArgSpec {
                project_candidates: true,
                project: true,
                prompts: &["New workspace for project: ", "Workspace name: "],
                completion: Some(projects_then_free),
                preselect: Some(|core, args| {
                    if args.strings.is_empty() {
                        core.projects
                            .iter()
                            .position(|p| core.current_workspace().is_ok_and(|w| w.project == p.id))
                            .unwrap_or(0)
                    } else {
                        0
                    }
                }),
                ..ArgSpec::default()
            },
            handler: |ctx, args| {
                ctx.core
                    .workspace_for(args.project.expect("project argument"), &args.strings[1])
            },
        },
        Command {
            name: "workspace-switch",
            spec: ArgSpec {
                workspace: true,
                prompts: &["Switch to workspace: "],
                completion: Some(|core, _| core.workspace_names(false)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.core.switch_to_workspace(&args.strings[0]),
        },
        Command {
            name: "workspace-next",
            spec: ArgSpec {
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.core.cycle_workspace(args.count()),
        },
        Command {
            name: "workspace-previous",
            spec: ArgSpec {
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.core.cycle_workspace(args.count().saturating_neg()),
        },
        Command {
            name: "workspace-left",
            spec: ArgSpec {
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.core.move_workspace(args.count().saturating_neg()),
        },
        Command {
            name: "workspace-right",
            spec: ArgSpec {
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.core.move_workspace(args.count()),
        },
        Command {
            name: "workspace-rename",
            spec: ArgSpec {
                workspace: true,
                prompts: &["Rename workspace to: "],
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.core.rename_workspace(&args.strings[0]),
        },
        Command {
            name: "workspace-kill",
            spec: ArgSpec {
                workspace: true,
                prompts: &["Kill workspace: "],
                completion: Some(|core, _| core.workspace_names(true)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.kill_workspace(args),
        },
        Command {
            name: "workspace-kill-current",
            spec: ArgSpec {
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| {
                let strings = vec![ctx.core.current_workspace()?.name.clone()];
                ctx.call("workspace-kill", Args { strings, ..args });
                Ok(())
            },
        },
        Command {
            name: "workspace-list",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.list_workspaces(),
        },
        Command {
            name: "workspace-list-next",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.workspace_list_move(true),
        },
        Command {
            name: "workspace-list-previous",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.workspace_list_move(false),
        },
        Command {
            name: "workspace-list-visit",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.workspace_list_visit(args),
        },
        Command {
            name: "workspace-list-toggle",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.workspace_list_toggle(),
        },
        Command {
            name: "workspace-list-quit",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.workspace_list_quit(&args),
        },
        Command {
            name: "reload-settings",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                ctx.reload_configuration();
                Ok(())
            },
        },
        Command {
            name: "universal-argument",
            spec: ArgSpec::default(),
            handler: |ctx, args| {
                let prefix = match args.prefix {
                    None => Prefix::Universal(4),
                    Some(Prefix::Universal(n)) => Prefix::Universal(n.saturating_mul(4)),
                    Some(Prefix::Minus) => Prefix::Universal(-4),
                    // After digits C-u ends the number, so the next digit is not part of it.
                    number @ Some(Prefix::Number(_)) => {
                        ctx.core.prefix_arg = number;
                        return Ok(());
                    }
                };
                ctx.set_prefix(prefix);
                Ok(())
            },
        },
        Command {
            name: "digit-argument",
            spec: ArgSpec::default(),
            handler: |ctx, args| {
                let digit = match ctx.core.this_keys.last().map(|key| key.code) {
                    Some(KeyCode::Char(c)) => c.to_digit(10),
                    _ => None,
                }
                .ok_or("digit-argument must be run by a digit key")?;
                let digit = i64::from(digit);
                let prefix = match args.prefix {
                    Some(Prefix::Number(n)) => {
                        let digit = if n < 0 { -digit } else { digit };
                        Prefix::Number(n.saturating_mul(10).saturating_add(digit))
                    }
                    Some(Prefix::Minus) if digit == 0 => Prefix::Minus,
                    Some(Prefix::Minus) => Prefix::Number(-digit),
                    _ => Prefix::Number(digit),
                };
                ctx.set_prefix(prefix);
                Ok(())
            },
        },
        Command {
            name: "negative-argument",
            spec: ArgSpec::default(),
            handler: |ctx, args| {
                match args.prefix {
                    Some(Prefix::Number(n)) => ctx.set_prefix(Prefix::Number(n.saturating_neg())),
                    Some(Prefix::Minus) => {}
                    _ => ctx.set_prefix(Prefix::Minus),
                }
                Ok(())
            },
        },
        Command {
            name: "text-scale-increase",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                ctx.core.settings.zoom(1.);
                Ok(())
            },
        },
        Command {
            name: "text-scale-decrease",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                ctx.core.settings.zoom(-1.);
                Ok(())
            },
        },
        Command {
            name: "text-scale-reset",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                let settings = &mut ctx.core.settings;
                settings.font_size = settings.default_font_size;
                Ok(())
            },
        },
        Command {
            name: "set-mark-command",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.set_mark_command(args.prefix),
        },
        Command {
            name: "exchange-point-and-mark",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.exchange_point_and_mark(),
        },
        Command {
            name: "split-window-below",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.split_window(false),
        },
        Command {
            name: "split-window-right",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.split_window(true),
        },
        Command {
            name: "other-window",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.other_window(args.count()),
        },
        Command {
            name: "delete-window",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.delete_window(),
        },
        Command {
            name: "delete-other-windows",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.delete_other_windows(),
        },
        Command {
            name: "xref-go-back",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.core.xref_go(false),
        },
        Command {
            name: "xref-go-forward",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.core.xref_go(true),
        },
        Command {
            name: "switch-to-buffer",
            spec: ArgSpec {
                navigates: true,
                prompts: &["Switch to buffer: "],
                completion: Some(|core, _| core.buffer_names(false)),
                preview: Some(|core, name| core.buffers.find_here(name).map(Preview::Buffer)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| {
                ctx.core.switch_to_name(&args.strings[0]);
                Ok(())
            },
        },
        Command {
            name: "switch-to-buffer-other-window",
            spec: ArgSpec {
                navigates: true,
                prompts: &["Switch to buffer in other window: "],
                completion: Some(|core, _| core.buffer_names(false)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| {
                if ctx.core.windows.tree.leaves().len() == 1 {
                    ctx.split_window(false)?;
                }
                ctx.other_window(1)?;
                ctx.core.switch_to_name(&args.strings[0]);
                Ok(())
            },
        },
        Command {
            name: "previous-buffer",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.cycle_buffer(false),
        },
        Command {
            name: "next-buffer",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.cycle_buffer(true),
        },
        Command {
            name: "kill-buffer",
            spec: ArgSpec {
                navigates: true,
                prompts: &["Kill buffer: "],
                completion: Some(|core, _| core.buffer_names(true)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.kill_buffer(args),
        },
        Command {
            name: "agent-start",
            spec: ArgSpec {
                navigates: true,
                workspace: true,
                prompts: &["Agent: "],
                completion: Some(|core, _| core.agent_names()),
                preselect: Some(|core, _| core.default_agent_index()),
                single: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.agent_start(args),
        },
        Command {
            name: "agent-sessions",
            spec: ArgSpec {
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.agent_sessions(),
        },
        Command {
            name: "agent-sessions-next",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.sessions_move(true),
        },
        Command {
            name: "agent-sessions-previous",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.sessions_move(false),
        },
        Command {
            name: "agent-sessions-visit",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.sessions_visit(&args),
        },
        Command {
            name: "agent-sessions-toggle",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.sessions_toggle(),
        },
        Command {
            name: "agent-sessions-pin",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.sessions_pin(),
        },
        Command {
            name: "agent-sessions-archive",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.sessions_archive(),
        },
        Command {
            name: "agent-sessions-search",
            // Asks its own question, which names the project; the hits are matched already.
            spec: ArgSpec {
                workspace: true,
                grep_hits: true,
                filter: Some(crate::command::Filter::Items(|_, items| {
                    (0..items.len()).collect()
                })),
                preview: Some(crate::sessions::search_preview),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.sessions_search(args),
        },
        Command {
            name: "diff-status",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_status(),
        },
        Command {
            name: "diff-revisions",
            // Asks its own questions; `RET` on an empty prompt answers empty.
            spec: ArgSpec {
                workspace: true,
                unselected: true,
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.diff_revisions(args),
        },
        Command {
            name: "diff-stage",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.diff_update(crate::diff::Action::Stage, args),
        },
        Command {
            name: "diff-unstage",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.diff_update(crate::diff::Action::Unstage, args),
        },
        Command {
            name: "diff-discard",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.diff_update(crate::diff::Action::Discard, args),
        },
        Command {
            name: "diff-refresh",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_refresh(),
        },
        Command {
            name: "diff-quit",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.diff_quit(&args),
        },
        Command {
            name: "diff-next-change",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_change(true),
        },
        Command {
            name: "diff-previous-change",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_change(false),
        },
        Command {
            name: "diff-next-file",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_file(true),
        },
        Command {
            name: "diff-previous-file",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_file(false),
        },
        Command {
            name: "diff-copy-removed",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_copy_removed(),
        },
        Command {
            name: "diff-toggle",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.diff_toggle(),
        },
        Command {
            name: "diff-visit",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.diff_visit(args),
        },
        Command {
            name: "agent-sessions-quit",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.sessions_quit(&args),
        },
        Command {
            name: "agent-send-input",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_send_input(),
        },
        Command {
            name: "agent-toggle-prompt",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_toggle_prompt(),
        },
        Command {
            name: "agent-toggle-tool-call",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_toggle_tool_call(),
        },
        Command {
            name: "agent-cancel",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_cancel(),
        },
        Command {
            name: "agent-cycle-mode",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_cycle_mode(),
        },
        Command {
            name: "agent-select-model",
            spec: ArgSpec {
                annotation: Some(|core, name| core.value_note(Model, name)),
                preselect: Some(|core, _| core.value_at(Model)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.agent_select(args, Model, "model"),
        },
        Command {
            name: "agent-select-effort",
            spec: ArgSpec {
                annotation: Some(|core, name| core.value_note(ThoughtLevel, name)),
                preselect: Some(|core, _| core.value_at(ThoughtLevel)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.agent_select(args, ThoughtLevel, "effort"),
        },
        Command {
            name: "agent-command",
            spec: ArgSpec {
                prompts: &["Command: "],
                completion: Some(|core, _| {
                    (core.session_commands().iter())
                        .map(|c| c.name.clone())
                        .collect()
                }),
                annotation: Some(|core, name| core.command_note(name)),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.agent_command(&args.strings[0]),
        },
        Command {
            name: "agent-attach-file",
            spec: ArgSpec {
                unselected: true,
                files: Some(0),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.agent_attach_file(args),
        },
        Command {
            name: "agent-reference",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.agent_reference(args),
        },
        Command {
            name: "agent-slash",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.agent_slash(args),
        },
        Command {
            name: "agent-fork-session",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_fork_session(),
        },
        Command {
            name: "agent-rollback-session",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.agent_rollback_session(args),
        },
        Command {
            name: "agent-previous-message",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.agent_next_message(args.count().saturating_neg()),
        },
        Command {
            name: "agent-next-message",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.agent_next_message(args.count()),
        },
        Command {
            name: "agent-allow-once",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_allow_once(),
        },
        Command {
            name: "agent-reject-once",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_reject_once(),
        },
        Command {
            name: "agent-goto-question",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.agent_goto_question(),
        },
        Command {
            name: "agent-question-key",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.agent_question_key(args),
        },
        Command {
            name: "agent-answer-own",
            spec: ArgSpec {
                prompts: &["Own answer: "],
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.agent_answer_own(&args.strings[0]),
        },
        Command {
            name: "vterm",
            spec: ArgSpec {
                navigates: true,
                workspace: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.vterm(),
        },
        Command {
            name: "vterm-send-C-c",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.vterm_send_c_c(),
        },
        Command {
            name: "vterm-yank",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.vterm_yank(),
        },
        Command {
            name: "vterm-copy-mode",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.vterm_copy_mode(),
        },
        Command {
            name: "vterm-previous-prompt",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.vterm_next_prompt(args.count().saturating_neg()),
        },
        Command {
            name: "vterm-next-prompt",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.vterm_next_prompt(args.count()),
        },
        Command {
            name: "vterm-mark-output",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.vterm_mark_output(),
        },
        Command {
            name: "vterm-copy-mode-done",
            spec: ArgSpec {
                clipboard: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.vterm_copy_mode_done(),
        },
        Command {
            name: "server-edit",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.server_edit(),
        },
        Command {
            name: "server-edit-abort",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.server_edit_abort(),
        },
        Command {
            name: "revert-buffer",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.revert_buffer(args),
        },
        Command {
            name: "resolve-conflict",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.resolve_conflict("resolve-conflict", args),
        },
        Command {
            name: "diff-buffer-with-file",
            spec: ArgSpec {
                navigates: true,
                ..ArgSpec::default()
            },
            handler: |ctx, _| ctx.diff_buffer_with_file(),
        },
        Command {
            name: "recover-buffers",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.recover_buffers(args),
        },
        Command {
            name: "exit-minibuffer",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.exit_minibuffer(false, true),
        },
        Command {
            name: "minibuffer-exit-input",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.exit_minibuffer(true, true),
        },
        Command {
            name: "minibuffer-attach-file",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.exit_minibuffer(false, false),
        },
        Command {
            name: "abort-minibuffers",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                ctx.core.close_minibuffer().ok_or("Not in a minibuffer")?;
                ctx.core.echo("Quit".into());
                Ok(())
            },
        },
        Command {
            name: "minibuffer-next-completion",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.next_completion(args.count()),
        },
        Command {
            name: "minibuffer-previous-completion",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.next_completion(args.count().saturating_neg()),
        },
        Command {
            name: "minibuffer-complete",
            spec: ArgSpec::default(),
            handler: |ctx, _| ctx.complete(),
        },
        Command {
            name: "swiper",
            spec: ArgSpec {
                prompts: &["Swiper: "],
                filter: Some(crate::command::Filter::Swiper),
                preselect: Some(crate::swiper::preselect),
                preview: Some(crate::swiper::preview),
                ..ArgSpec::default()
            },
            handler: |ctx, args| ctx.swiper(&args.strings[0]),
        },
        Command {
            name: "swiper-C-s",
            spec: ArgSpec::default(),
            handler: |ctx, args| match ctx.core.text().is_empty() {
                true => ctx.history_element(1),
                false => ctx.next_completion(args.count()),
            },
        },
        Command {
            name: "previous-history-element",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.history_element(args.count()),
        },
        Command {
            name: "next-history-element",
            spec: ArgSpec::default(),
            handler: |ctx, args| ctx.history_element(args.count().saturating_neg()),
        },
        Command {
            name: "execute-extended-command",
            spec: ArgSpec {
                prompts: &["M-x "],
                completion: Some(|core, _| {
                    let mut names: Vec<String> =
                        core.commands.keys().map(|n| n.to_string()).collect();
                    names.sort();
                    names
                }),
                // shortcut: where_is walks every keymap per command, commands × bindings per M-x; invert into one walk when M-x opens noticeably slower.
                annotation: Some(|core, name| {
                    let keys = core.where_is(name)?;
                    Some(
                        keys.iter()
                            .map(Key::to_string)
                            .collect::<Vec<_>>()
                            .join(" "),
                    )
                }),
                ..ArgSpec::default()
            },
            handler: |ctx, args| {
                let name = (ctx.core.commands.get_key_value(args.strings[0].as_str()))
                    .map(|(name, _)| *name)
                    .ok_or_else(|| format!("No command named {}", args.strings[0]))?;
                ctx.core.this_command = Some(name);
                let args = Args {
                    prefix: args.prefix,
                    ..Args::default()
                };
                ctx.call(name, args);
                Ok(())
            },
        },
        Command {
            name: "keyboard-quit",
            spec: ArgSpec::default(),
            handler: |ctx, _| {
                ctx.core.windows.window.set_active(false);
                ctx.core.echo("Quit".into());
                Ok(())
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use crate::command::Args;
    use crate::harness::Harness;

    #[test]
    fn builtins_are_callable_by_name() {
        let mut h = Harness::new(&[("a.txt", ""), ("settings.toml", "font_size = 18")]);
        h.open("a.txt");
        h.save_reply("ab\n");
        h.keys("ab");
        h.call("undo", Args::default());
        assert_eq!(h.text(), "");
        h.call("undo-redo", Args::default());
        assert_eq!(h.text(), "ab");
        h.call("save-buffer", Args::default());
        assert_eq!(h.submitted("a.txt"), "ab\n");
        h.call("reload-settings", Args::default());
        assert_eq!(h.core.settings().font_size, 18.0);
    }

    fn size(h: &Harness) -> f32 {
        h.core.settings().font_size
    }

    #[test]
    fn text_scale_steps_stay_in_range_and_reset_to_the_settings_size() {
        let mut h = Harness::new(&[("settings.toml", "font_size = 18")]);
        h.call("reload-settings", Args::default());
        h.call("text-scale-increase", Args::default());
        h.call("text-scale-increase", Args::default());
        h.call("text-scale-decrease", Args::default());
        assert_eq!(size(&h), 19.);
        assert_eq!(h.core.settings().line_height(), 19. * 1.4);
        h.call("text-scale-reset", Args::default());
        assert_eq!(size(&h), 18.);
        for _ in 0..70 {
            h.call("text-scale-increase", Args::default());
        }
        assert_eq!(size(&h), 72.);
        for _ in 0..70 {
            h.call("text-scale-decrease", Args::default());
        }
        assert_eq!(size(&h), 6.);
    }

    #[test]
    fn text_scale_survives_a_reload() {
        let mut h = Harness::new(&[("settings.toml", "font_size = 18")]);
        h.call("text-scale-increase", Args::default());
        h.call("text-scale-increase", Args::default());
        assert_eq!(size(&h), 16.);
        h.call("reload-settings", Args::default());
        assert_eq!(size(&h), 20.);
        h.call("text-scale-reset", Args::default());
        assert_eq!(size(&h), 18.);
    }

    #[test]
    fn the_platforms_keys_scale_text() {
        let keys = if cfg!(target_os = "macos") {
            ["s-=", "s-+", "s--", "s-0"]
        } else {
            ["C-=", "C-+", "C--", "C-0"]
        };
        let mut h = Harness::new(&[]);
        let mut pressed = |key| {
            h.keys(key);
            size(&h)
        };
        assert_eq!(keys.map(&mut pressed), [15., 16., 15., 14.]);
    }
}
