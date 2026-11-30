//! Views: a workspace's window layouts. The editing view is the workspace's own; a temporary
//! view (the diff view, the workspace list, the sessions list) takes the whole frame until it is
//! exited, or is suspended while another view is active.

use crate::buffer::BufferId;
use crate::command::Args;
use crate::key::{Key, KeyCode};
use crate::keymap::{Binding, Keymap};
use crate::window::{Window, WindowId};
use crate::workspace::{Windows, Workspace};
use crate::{Core, Ctx};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct ViewId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViewKind {
    Editing,
    Diff,
    Workspaces,
    Sessions,
}

impl ViewKind {
    pub(crate) fn temporary(self) -> bool {
        self != ViewKind::Editing
    }

    /// Its name in messages.
    pub(crate) fn name(self) -> &'static str {
        match self {
            ViewKind::Editing => "editing view",
            ViewKind::Diff => "diff view",
            ViewKind::Workspaces => "workspace list",
            ViewKind::Sessions => "sessions list",
        }
    }

    /// The keymap layers its own commands are bound in, which run inside it whatever they do.
    fn layers(self) -> &'static [&'static str] {
        match self {
            ViewKind::Editing => &[],
            ViewKind::Diff => &["diff-view", "diff-list-mode"],
            ViewKind::Workspaces => &["workspace-list-mode"],
            ViewKind::Sessions => &["agent-sessions-mode"],
        }
    }

    /// The command that exits it.
    fn quit(self) -> Option<&'static str> {
        match self {
            ViewKind::Editing => None,
            ViewKind::Diff => Some("diff-quit"),
            ViewKind::Workspaces => Some("workspace-list-quit"),
            ViewKind::Sessions => Some("agent-sessions-quit"),
        }
    }
}

/// How `open_view` made its view active.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Opened {
    /// A new view.
    Made,
    /// The workspace's suspended view of that kind.
    Back,
    /// It was the active view already.
    Already,
}

fn binds(map: &Keymap, command: &str) -> bool {
    map.bindings().any(|(_, binding)| match binding {
        Binding::Command(name) => *name == command,
        Binding::Prefix(map) => binds(map, command),
    })
}

/// Every view: `windows` on screen, then each workspace's others. Takes the fields rather than
/// `Core` so callers can still borrow its buffers.
pub(crate) fn all_windows_mut<'a>(
    windows: &'a mut Windows,
    workspaces: &'a mut [Workspace],
) -> impl Iterator<Item = &'a mut Windows> {
    std::iter::once(windows).chain(workspaces.iter_mut().flat_map(Workspace::views_mut))
}

impl Core {
    /// A new view of `kind` with one window on `buffer` and no history.
    pub(crate) fn new_view(&mut self, kind: ViewKind, buffer: BufferId) -> Windows {
        let selected = WindowId(self.next_window);
        self.next_window += 1;
        self.next_view += 1;
        let window = Window::new(&mut self.buffers, buffer);
        Windows::new(window, selected, ViewId(self.next_view), kind)
    }

    /// Makes the current workspace's temporary view of `kind` active: the active one, else its
    /// suspended one, else a new one showing `buffer(self)`, which the view owns. Refused while a
    /// temporary view of another kind is active.
    pub(crate) fn open_view(
        &mut self,
        kind: ViewKind,
        buffer: impl FnOnce(&mut Core) -> BufferId,
    ) -> Result<Opened, String> {
        debug_assert!(
            kind.temporary(),
            "the editing view is made with its workspace"
        );
        self.may_open(kind)?;
        if self.windows.kind == kind {
            return Ok(Opened::Already);
        }
        let current = self.current_workspace()?.id;
        let at = (self.workspaces.iter().position(|w| w.id == current)).expect("current is live");
        let suspended = self.workspaces[at].views.iter().find(|v| v.kind == kind);
        let (id, opened) = match suspended.map(|v| v.id) {
            Some(id) => (id, Opened::Back),
            None => {
                let buffer = buffer(self);
                let view = self.new_view(kind, buffer);
                let id = view.id;
                self.buffers.get_mut(buffer).expect("made live").view = Some(id);
                self.workspaces[at].views.push(view);
                (id, Opened::Made)
            }
        };
        self.activate_view(id);
        Ok(opened)
    }

    /// Refuses opening a view of `kind` while a temporary view of another kind is active.
    pub(crate) fn may_open(&self, kind: ViewKind) -> Result<(), String> {
        match self.in_view() && self.windows.kind != kind {
            true => Err(self.quit_first()),
            false => Ok(()),
        }
    }

    /// Makes the current workspace's view `id` active, keeping the one it replaces among the
    /// workspace's views.
    // shortcut: an open prompt is cancelled, as when switching workspace.
    pub(crate) fn activate_view(&mut self, id: ViewId) {
        if self.windows.id == id {
            return;
        }
        self.close_minibuffer();
        let current = self.buffers.workspace;
        let workspace = (self.workspaces.iter_mut().find(|w| Some(w.id) == current))
            .expect("only a workspace has other views");
        let at = (workspace.views.iter().position(|v| v.id == id)).expect("a view of it");
        let view = workspace.views.swap_remove(at);
        workspace
            .views
            .push(std::mem::replace(&mut self.windows, view));
        self.pending_visit = None;
        self.buffers.raise(self.windows.window.buffer());
    }

    /// Makes the current workspace's editing view active, suspending the temporary view.
    pub(crate) fn suspend_view(&mut self) {
        let current = self.buffers.workspace;
        let editing = (self.workspaces.iter().find(|w| Some(w.id) == current))
            .and_then(|w| w.views.iter().find(|v| v.kind == ViewKind::Editing))
            .map(|v| v.id);
        if let Some(editing) = editing {
            self.activate_view(editing);
        }
    }

    /// Showing buffer `id` would leave the current workspace's active temporary view, which
    /// neither owns nor shows it.
    pub(crate) fn leaves_view(&self, id: BufferId) -> bool {
        let windows = &self.windows;
        let shown = std::iter::once(&windows.window).chain(windows.others.values());
        self.in_view()
            && (self.buffers.get(id)).is_some_and(|b| b.view != Some(windows.id))
            && !shown.into_iter().any(|w| w.buffer() == id)
    }

    /// A temporary view of a workspace is active; the lobby is none.
    fn in_view(&self) -> bool {
        self.windows.kind.temporary() && self.workspace().is_some()
    }

    /// Command `name` is refused here because it would leave the active temporary view.
    pub(crate) fn refuses(&self, name: &str) -> bool {
        let layers = self.windows.kind.layers().iter();
        self.in_view()
            && !layers
                .filter_map(|l| self.keymaps.get(*l))
                .any(|m| binds(m, name))
    }

    /// The backstop under the gate, for a command that shows `buffer` (or changes the window tree,
    /// `None`) without declaring `navigates`: a debug build fails, and a release one suspends the
    /// view as an outside event does.
    pub(crate) fn backstop(&mut self, buffer: Option<BufferId>) {
        let leaves = match buffer {
            Some(id) => self.leaves_view(id),
            None => self.in_view(),
        };
        let kind = self.windows.kind.name();
        debug_assert!(
            !leaves,
            "a command left the {kind} without declaring `navigates`"
        );
        if leaves {
            self.suspend_view();
        }
    }

    /// Makes the view an outside event shows `buffer` in active: switches to the workspace that
    /// owns it, then suspends a temporary view there that doesn't show it, keeping its buffers.
    pub(crate) fn reveal(&mut self, buffer: BufferId) {
        let owner = self.buffers.get(buffer).and_then(|b| b.workspace);
        if let Some(owner) = owner.filter(|&w| Some(w) != self.workspace()) {
            self.switch_workspace(owner)
                .expect("a buffer's workspace is live");
        }
        if self.leaves_view(buffer) {
            self.suspend_view();
        }
    }

    /// `Quit the <view> first (<key>)`, for the active temporary view.
    pub(crate) fn quit_first(&self) -> String {
        let kind = self.windows.kind;
        let key = (kind.quit().and_then(|quit| self.where_is(quit))).map(|keys| {
            let keys: Vec<_> = keys.iter().map(Key::to_string).collect();
            format!(" ({})", keys.join(" "))
        });
        format!("Quit the {} first{}", kind.name(), key.unwrap_or_default())
    }
}

impl Ctx<'_> {
    /// Exits the active temporary view for the editing view, killing the buffers it owns once
    /// `Buffer <name> modified; kill anyway? ` is answered `yes` for each modified file one, by
    /// name. The answers are `args.strings`; each question runs `command` again with its answer
    /// appended. `keep`, the buffer the command acts on next, is neither asked about nor killed:
    /// the view gives it up once it exits. False while a question is open or after a `no`, and
    /// when `C-g` only deactivates the region. Does nothing in the lobby.
    pub(crate) fn exit_view(
        &mut self,
        command: &'static str,
        args: &Args,
        keep: Option<BufferId>,
    ) -> Result<bool, String> {
        let core = &mut *self.core;
        if !core.in_view() {
            return Ok(true);
        }
        let c_g = (core.this_keys.last()).is_some_and(|k| k.ctrl && k.code == KeyCode::Char('g'));
        if c_g && core.windows.window.active() {
            core.windows.window.set_active(false);
            return Ok(false);
        }
        let view = core.windows.id;
        let mut modified: Vec<_> = (core.buffers.recent())
            .filter(|&(id, b)| {
                Some(id) != keep && b.view == Some(view) && b.file.is_some() && b.modified()
            })
            .map(|(_, b)| b.name.clone())
            .collect();
        modified.sort();
        for (at, name) in modified.iter().enumerate() {
            match args.strings.get(at).map(String::as_str) {
                None => {
                    let prompt = format!("Buffer {name} modified; kill anyway? ");
                    let command = self.core.commands[command];
                    self.read_string(command, args.clone(), prompt, Some(&["no", "yes"]))?;
                    return Ok(false);
                }
                Some("yes") => {}
                Some(_) => return Ok(false),
            }
        }
        if let Some(buffer) = keep.and_then(|b| self.core.buffers.get_mut(b)) {
            buffer.view = None;
        }
        self.core.close_view();
        Ok(true)
    }
}

impl Core {
    /// Exits the active temporary view for the editing view without asking, killing the buffers
    /// it owns.
    pub(crate) fn close_view(&mut self) {
        let view = self.windows.id;
        let owned: Vec<_> = (self.buffers.recent())
            .filter(|(_, b)| b.view == Some(view))
            .map(|(id, _)| id)
            .collect();
        self.suspend_view();
        let current = self.buffers.workspace;
        let workspace = (self.workspaces.iter_mut().find(|w| Some(w.id) == current))
            .expect("a view's workspace is current");
        let at = (workspace.views.iter().position(|v| v.id == view)).expect("just suspended");
        let mut exited = workspace.views.swap_remove(at);
        for window in exited.windows_mut() {
            window.release(&mut self.buffers);
        }
        for buffer in owned {
            self.kill_buffer(buffer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Opened, ViewKind};
    use crate::buffer::BufferId;
    use crate::command::{Args, Command};
    use crate::harness::{Harness, bind_mode};
    use std::panic::{AssertUnwindSafe, catch_unwind};

    /// A window's id, buffer, point and top line.
    type Shown = (usize, BufferId, usize, (usize, usize));

    /// The active view's tree and windows, the selected first.
    fn layout(h: &Harness) -> (String, Vec<Shown>) {
        let windows = &h.core.windows;
        let mut all: Vec<_> = std::iter::once((&windows.selected, &windows.window))
            .chain(windows.others.iter())
            .map(|(id, w)| (id.0, w.buffer(), w.point(&h.core.buffers), w.top()))
            .collect();
        all[1..].sort();
        (format!("{:?}", windows.tree), all)
    }

    /// The active view's tree and each window's buffer.
    fn tree(h: &Harness) -> (String, Vec<(usize, BufferId)>) {
        let (tree, all) = layout(h);
        (tree, all.into_iter().map(|(id, b, ..)| (id, b)).collect())
    }

    /// Opens a view of `kind` on `*List*`, in the major mode whose keymap quits it with `q`.
    fn list(h: &mut Harness, kind: ViewKind) -> Opened {
        let mode = match kind {
            ViewKind::Diff => "diff-list-mode",
            ViewKind::Workspaces => "workspace-list-mode",
            _ => "agent-sessions-mode",
        };
        let opened = h.core.open_view(kind, |core| {
            let list = core.buffers.create("*List*");
            core.buffers.get_mut(list).unwrap().major_mode = mode;
            list
        });
        opened.unwrap()
    }

    /// A buffer visiting `name` that the active view made and shows.
    fn owned_file(h: &mut Harness, name: &str) -> BufferId {
        let path = h.path(name);
        let id = h
            .core
            .file_buffer(&path, Some((b"b".to_vec(), 0)), false)
            .unwrap();
        h.core.buffers.get_mut(id).unwrap().view = Some(h.core.windows.id);
        h.core.show_buffer(id);
        id
    }

    /// `C-c x` and `C-g` exit the view with `test-exit`.
    fn bind_exit(h: &mut Harness) {
        h.core.register(Command {
            name: "test-exit",
            spec: Default::default(),
            handler: |ctx, args| ctx.exit_view("test-exit", &args, None).map(drop),
        });
        bind_mode(h, "global", "C-c x", "test-exit");
        bind_mode(h, "global", "C-g", "test-exit");
    }

    fn prompt(h: &mut Harness) -> Option<String> {
        h.core.minibuffer().map(|m| m.prompt.clone())
    }

    #[test]
    fn a_temporary_view_leaves_the_editing_view_untouched() {
        let mut h = Harness::new(&[("a", "one\ntwo\nthree\n")]);
        h.open("a").keys("C-x 2 C-x 3 C-n C-x o C-n C-n");
        let before = layout(&h);
        let editing = h.core.windows.id;
        assert_eq!(list(&mut h, ViewKind::Workspaces), Opened::Made);
        assert_eq!(h.core.windows.others.len(), 0, "one window");
        assert_eq!(h.core.current().name, "*List*");
        assert_eq!(list(&mut h, ViewKind::Workspaces), Opened::Already);
        h.core.activate_view(editing);
        assert_eq!(layout(&h), before);
        assert_eq!(list(&mut h, ViewKind::Workspaces), Opened::Back);
        bind_exit(&mut h);
        h.keys("C-c x");
        assert_eq!(layout(&h), before, "exited");
        assert!(h.core.buffers.find("*List*").is_none());
    }

    #[test]
    fn no_history_from_the_editing_view() {
        let mut h = Harness::new(&[("a.txt", "a"), ("b.txt", "b")]);
        h.open("a.txt").open("b.txt");
        list(&mut h, ViewKind::Diff);
        assert_eq!(h.core.windows.window.prev, []);
        h.keys("C-x <left>");
        assert_eq!(h.core.current().name, "*List*");
    }

    #[test]
    fn another_kind_is_refused() {
        let mut h = Harness::new(&[]);
        list(&mut h, ViewKind::Sessions);
        let err = h.core.open_view(ViewKind::Diff, |_| unreachable!());
        assert_eq!(err, Err("Quit the sessions list first (q)".into()));
        assert_eq!(h.core.windows.kind, ViewKind::Sessions);
    }

    #[test]
    fn away_and_back() {
        let mut h = Harness::new(&[("a", "one\ntwo\n")]);
        let a = h.core.workspace().unwrap();
        list(&mut h, ViewKind::Diff);
        let shown = layout(&h);
        let b = h.new_workspace("b", "p");
        assert_eq!(h.core.windows.kind, ViewKind::Editing);
        h.core.switch_workspace(a).unwrap();
        assert_eq!((h.core.windows.kind, layout(&h)), (ViewKind::Diff, shown));
        h.core.switch_workspace(b).unwrap();
        let made = list(&mut h, ViewKind::Diff);
        assert_eq!(made, Opened::Made, "one per workspace");
    }

    #[test]
    fn killing_a_buffer_replaces_it_in_an_inactive_view() {
        let mut h = Harness::new(&[("a", "a"), ("b", "b")]);
        h.open("a").open("b");
        let (editing, b) = (h.core.windows.id, h.core.windows.window.buffer());
        list(&mut h, ViewKind::Diff);
        h.core.kill_buffer(b);
        h.core.activate_view(editing);
        assert_eq!(h.core.current().name, "a");
    }

    /// The diff view, suspended, owning `*List*` and `b.rs`, which it showed.
    fn suspended_diff(h: &mut Harness) -> BufferId {
        let editing = h.core.windows.id;
        list(h, ViewKind::Diff);
        let b = owned_file(h, "b.rs");
        h.core.activate_view(editing);
        b
    }

    #[test]
    fn a_suspended_views_buffers_are_not_listed() {
        let mut h = Harness::new(&[]);
        suspended_diff(&mut h);
        let names = h.core.buffer_names(true);
        let shown = names.iter().any(|n| n == "*List*" || n == "b.rs");
        assert!(!shown, "{names:?}");
    }

    #[test]
    fn a_views_buffer_is_not_killed_by_name() {
        let mut h = Harness::new(&[]);
        suspended_diff(&mut h);
        h.keys("C-x k *List* RET");
        assert_eq!(h.core.message(), Some("No such buffer *List*"));
        assert!(h.core.buffers.find("*List*").is_some());
    }

    #[test]
    fn visiting_a_file_a_suspended_view_owns() {
        let mut h = Harness::new(&[]);
        let b = suspended_diff(&mut h);
        let path = h.path("b.rs");
        h.ctx().find_path(path);
        assert_eq!(h.core.windows.window.buffer(), b);
        assert_eq!(h.core.current().view, None, "adopted");
        h.core.activate_view(h.core.workspaces[0].views[0].id);
        bind_exit(&mut h);
        h.keys("C-c x");
        assert_eq!(prompt(&mut h).as_deref(), None, "nothing asked");
        assert_eq!(h.core.buffers.get(b).map(|b| b.name.as_str()), Some("b.rs"));
    }

    /// The diff view, open over a split, owning an edited `b.rs`; and the split's layout.
    fn edited_in_view(h: &mut Harness) -> (String, Vec<Shown>) {
        h.open("a").keys("C-x 2");
        let before = layout(h);
        list(h, ViewKind::Diff);
        owned_file(h, "b.rs");
        h.keys("x");
        bind_exit(h);
        h.keys("C-c x");
        assert_eq!(
            prompt(h).as_deref(),
            Some("Buffer b.rs modified; kill anyway? ")
        );
        before
    }

    #[test]
    fn exit_with_an_edited_owned_buffer_declined() {
        let mut h = Harness::new(&[("a", "a")]);
        edited_in_view(&mut h);
        h.keys("no RET");
        assert_eq!(h.core.windows.kind, ViewKind::Diff);
        assert_eq!(
            (h.core.current().name.as_str(), h.text()),
            ("b.rs", "xb".into())
        );
    }

    #[test]
    fn exit_with_an_edited_owned_buffer_confirmed() {
        let mut h = Harness::new(&[("a", "a")]);
        let before = edited_in_view(&mut h);
        h.keys("yes RET");
        assert_eq!(layout(&h), before);
        assert_eq!(h.core.buffers.visiting(&h.path("b.rs")), None);
    }

    #[test]
    fn a_declined_exit_keeps_the_acted_on_buffer_owned() {
        let mut h = Harness::new(&[]);
        list(&mut h, ViewKind::Diff);
        let b = owned_file(&mut h, "b.rs");
        h.keys("x");
        let c = owned_file(&mut h, "c.rs");
        h.keys("x");
        h.core.register(Command {
            name: "test-visit",
            spec: Default::default(),
            handler: |ctx, args| {
                let keep = Some(ctx.core.windows.window.buffer());
                ctx.exit_view("test-visit", &args, keep).map(drop)
            },
        });
        bind_mode(&mut h, "global", "C-c v", "test-visit");
        h.keys("C-c v");
        assert_eq!(
            prompt(&mut h).as_deref(),
            Some("Buffer b.rs modified; kill anyway? ")
        );
        h.keys("no RET");
        assert_eq!(h.core.buffers.get(c).unwrap().view, Some(h.core.windows.id));
        h.keys("C-c v yes RET");
        assert_eq!(h.core.windows.kind, ViewKind::Editing);
        assert!(h.core.buffers.get(b).is_none());
        assert_eq!(
            h.core.buffers.get(c).unwrap().view,
            None,
            "given up, not killed"
        );
    }

    #[test]
    fn c_g_with_a_region() {
        let mut h = Harness::new(&[]);
        list(&mut h, ViewKind::Diff);
        bind_exit(&mut h);
        h.keys("C-SPC C-g");
        assert_eq!(h.core.windows.kind, ViewKind::Diff);
        assert!(!h.core.windows.window.active());
        h.keys("C-g");
        assert_eq!(h.core.windows.kind, ViewKind::Editing);
    }

    #[test]
    fn visiting_a_file_in_the_diff_view() {
        let mut h = Harness::new(&[]);
        list(&mut h, ViewKind::Diff);
        let before = layout(&h);
        h.keys("C-x C-f");
        assert_eq!(prompt(&mut h).as_deref(), None);
        assert_eq!(h.core.message(), Some("Quit the diff view first (q)"));
        assert_eq!(layout(&h), before);
    }

    #[test]
    fn changing_the_window_tree() {
        let mut h = Harness::new(&[]);
        list(&mut h, ViewKind::Workspaces);
        let before = layout(&h);
        for keys in ["C-x 0", "C-x 1", "C-x 2", "C-x 3"] {
            h.keys(keys);
            let message = h.core.message();
            assert_eq!(message, Some("Quit the workspace list first (q)"), "{keys}");
            assert_eq!(layout(&h), before, "{keys}");
        }
    }

    #[test]
    fn through_m_x() {
        let mut h = Harness::new(&[]);
        list(&mut h, ViewKind::Sessions);
        h.keys("M-x switch-to-buffer RET");
        assert_eq!(prompt(&mut h).as_deref(), None);
        assert_eq!(h.core.message(), Some("Quit the sessions list first (q)"));
    }

    #[test]
    fn find_file_leaves_the_lobby() {
        let mut h = Harness::lobby(&[("a.txt", "a")]);
        let path = h.path("a.txt");
        h.keys(&format!("C-x C-f C-a C-k {} RET", path.display()));
        assert!(h.core.workspace().is_some());
        assert_eq!(h.core.current().name, "a.txt");
        assert!(h.core.buffers.find("*Workspaces*").is_none());
    }

    #[test]
    fn reveal_suspends_a_view_and_keeps_its_buffers() {
        let mut h = Harness::new(&[("a", "a")]);
        h.open("a");
        let a = h.core.windows.window.buffer();
        list(&mut h, ViewKind::Diff);
        let (view, b) = (h.core.windows.id, owned_file(&mut h, "b.rs"));
        h.new_workspace("w", "p");
        h.core.reveal(a);
        assert_eq!(h.core.workspace(), h.core.buffers.get(a).unwrap().workspace);
        assert_eq!(h.core.windows.kind, ViewKind::Editing);
        assert_eq!(
            h.core.buffers.get(b).unwrap().view,
            Some(view),
            "still owned"
        );
        h.core.show_buffer(a);
        assert_eq!(list(&mut h, ViewKind::Diff), Opened::Back);
        h.core.reveal(b);
        assert_eq!(h.core.windows.id, view, "a view showing the buffer stays");
    }

    /// Runs every command but the view's own inside each temporary view, its questions answered
    /// with `RET` (the first candidate, or the text as it stands): each leaves the view's windows
    /// showing what they showed, or the workspace.
    #[test]
    fn no_command_leaves_a_view_unrefused() {
        let names: Vec<_> = Harness::new(&[]).core.commands.keys().copied().collect();
        let mut failed = Vec::new();
        for kind in [ViewKind::Diff, ViewKind::Workspaces, ViewKind::Sessions] {
            for &name in &names {
                let mut h = Harness::new(&[("a.txt", "a\n"), ("b.txt", "b\n")]);
                h.open("a.txt").open("b.txt").keys("C-x 2");
                match kind {
                    // A real list, which `diff-status` finds again.
                    ViewKind::Diff => drop(h.call("diff-status", Args::default())),
                    _ => drop(list(&mut h, kind)),
                }
                if !h.core.refuses(name) {
                    continue;
                }
                // Which window is selected may change.
                let shown = |h: &Harness| {
                    let (tree, mut all) = tree(h);
                    all.sort();
                    (tree, all)
                };
                let (workspace, view, before) = (h.core.workspace(), h.core.windows.id, shown(&h));
                let run = catch_unwind(AssertUnwindSafe(|| {
                    h.call(name, Args::default());
                    for _ in 0..8 {
                        if h.core.minibuffer().is_none() {
                            break;
                        }
                        h.keys("RET");
                    }
                    if h.core.minibuffer().is_some() {
                        h.keys("C-g");
                    }
                }));
                let panicked = h.core.message().is_some_and(|m| m.contains("panicked"));
                let kept = h.core.workspace() != workspace
                    || (h.core.windows.id == view && shown(&h) == before);
                if run.is_err() || panicked || !kept {
                    failed.push(format!("{name} in the {}", kind.name()));
                }
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
