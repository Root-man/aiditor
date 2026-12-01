//! Windows: viewports onto buffers, holding point and mark as markers and the first line shown.

use crate::buffer::{Buffer, BufferId, Buffers, Error, FaceRef, InsertionType, MarkerId};
use crate::display::{self, Rect};
use crate::settings::FaceName;
use crate::workspace::WorkspaceId;

/// How many marks the ring keeps, Emacs's `mark-ring-max`.
const MARK_RING_MAX: usize = 16;
/// The px between side-by-side windows.
pub(crate) const DIVIDER: f32 = 1.;

/// A row drawn before or after a buffer line in one window, which is not the buffer's text.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffRow {
    /// Drawn after its line, else before it.
    pub after: bool,
    pub runs: Vec<(String, Vec<FaceRef>)>,
    /// The gutter's label, as an old line number; blank when `None`.
    pub label: Option<String>,
    /// Its sign column's char on its first row, in the face's foreground, with the face's
    /// background under all its rows.
    pub sign: Option<(char, FaceName)>,
    /// The rows it takes at least, blank past its text's.
    pub height: usize,
}

pub struct Window {
    buffer: BufferId,
    point: MarkerId,
    mark: Option<MarkerId>,
    /// Whether the region shows, as in Emacs's transient-mark-mode.
    active: bool,
    /// Earlier marks, most recent first.
    ring: Vec<MarkerId>,
    /// The first line shown; moves only to keep point's row visible.
    top: usize,
    /// The first row shown of `top` when it wraps.
    top_row: usize,
    /// The lines shown at the last redisplay, 1 before the first.
    rows: usize,
    /// The columns shown at the last redisplay, which long lines wrap at.
    cols: usize,
    /// The first column shown of point's line; moves only to keep point visible.
    left: usize,
    /// The buffers shown here before, most recent last, as Emacs's `window-prev-buffers`.
    pub(crate) prev: Vec<BufferId>,
    /// The buffers `previous-buffer` left, most recent last, for `next-buffer`.
    next: Vec<BufferId>,
    /// Whether a session's transcript showed its end at the last redisplay, so it follows output.
    pub(crate) follow: bool,
    /// Where point was last in a session's transcript, and in its prompt area.
    parts: [Option<MarkerId>; 2],
    /// Diff rows, each with a marker at its line's start.
    diff_rows: Vec<(MarkerId, DiffRow)>,
}

impl Window {
    /// A window on `buffer` with point where the last window to show it left it.
    pub fn new(buffers: &mut Buffers, buffer: BufferId) -> Self {
        let b = buffers.get_mut(buffer).expect("window buffer is live");
        let at = b.marker(b.point).expect("a buffer's point is live");
        Window {
            buffer,
            // Stay, like Emacs's window-point: typing commands move point themselves.
            point: (b.add_marker(at, InsertionType::Stay)).expect("the buffer's point is in it"),
            mark: None,
            active: false,
            ring: Vec::new(),
            top: 0,
            top_row: 0,
            rows: 1,
            cols: 0,
            left: 0,
            prev: Vec::new(),
            next: Vec::new(),
            follow: true,
            parts: [None; 2],
            diff_rows: Vec::new(),
        }
    }

    pub fn buffer(&self) -> BufferId {
        self.buffer
    }

    /// A new window on the same buffer with the same point, first line and rows, and no mark.
    pub fn split(&self, buffers: &mut Buffers) -> Self {
        let w = Window {
            top: self.top,
            top_row: self.top_row,
            rows: self.rows,
            cols: self.cols,
            left: self.left,
            follow: self.follow,
            prev: self.prev.clone(),
            next: self.next.clone(),
            ..Window::new(buffers, self.buffer)
        };
        let point = self.point(buffers);
        w.set_point(buffers, point).expect("point is in the buffer");
        w
    }

    /// Removes this window's markers from its buffer, as when it is deleted, leaving the
    /// buffer's point at this window's.
    pub fn release(&self, buffers: &mut Buffers) {
        if let Some(old) = buffers.get_mut(self.buffer) {
            let point = old.marker(self.point).expect("window point is live");
            old.set_marker(old.point, point)
                .expect("point is in the buffer");
            old.remove_marker(self.point);
            let rows = self.diff_rows.iter().map(|(m, _)| m);
            let parts = self.parts.iter().flatten().chain(rows);
            for &m in (self.mark.iter().chain(&self.ring)).chain(parts) {
                old.remove_marker(m);
            }
        }
    }

    /// Shows `buffer` instead, with point at the buffer's point, making the old buffer the most
    /// recent previous one; the old buffer keeps no markers of ours.
    pub fn show(&mut self, buffers: &mut Buffers, buffer: BufferId) {
        let old = self.buffer;
        if buffer != old {
            self.prev.retain(|&b| b != old && b != buffer);
            self.prev.push(old);
            self.next.clear();
        }
        self.display(buffers, buffer);
    }

    /// Shows `buffer` instead, as `show` does, leaving the history alone.
    fn display(&mut self, buffers: &mut Buffers, buffer: BufferId) {
        self.release(buffers);
        let (rows, cols) = (self.rows, self.cols);
        let (prev, next) = (
            std::mem::take(&mut self.prev),
            std::mem::take(&mut self.next),
        );
        *self = Window {
            rows,
            cols,
            prev,
            next,
            ..Window::new(buffers, buffer)
        };
    }

    /// Drops killed buffers from the history and, when the shown buffer was killed, shows the
    /// most recent listed previous one of `workspace` or none, or `fallback` when none is left.
    pub(crate) fn drop_killed(
        &mut self,
        buffers: &mut Buffers,
        workspace: Option<WorkspaceId>,
        fallback: BufferId,
    ) {
        let live = |b: &BufferId| buffers.get(*b).is_some();
        self.prev.retain(live);
        self.next.retain(live);
        if !live(&self.buffer) {
            let ours = |b: &BufferId| {
                (buffers.get(*b)).is_some_and(|b| {
                    !b.name.starts_with(' ') && b.workspace.is_none_or(|w| Some(w) == workspace)
                })
            };
            let at = self.prev.iter().rposition(ours);
            let to = at.map_or(fallback, |at| self.prev.remove(at));
            self.display(buffers, to);
        }
    }

    /// `previous-buffer`, or `next-buffer` when `forward`: shows the most recent buffer of that
    /// list still live, else the first of `listed` (most recent first; the last when `forward`)
    /// that isn't shown or in the other list, and puts the buffer it leaves on the other list.
    /// False when there is no such buffer.
    pub(crate) fn cycle(
        &mut self,
        buffers: &mut Buffers,
        forward: bool,
        listed: &[BufferId],
    ) -> bool {
        let shown = self.buffer;
        let (from, to) = match forward {
            true => (&mut self.next, &mut self.prev),
            false => (&mut self.prev, &mut self.next),
        };
        from.retain(|b| buffers.get(*b).is_some());
        let mut others = (listed.iter().copied()).filter(|b| *b != shown && !to.contains(b));
        let target = from.pop().or_else(|| match forward {
            true => others.next_back(),
            false => others.next(),
        });
        let Some(target) = target else {
            return false;
        };
        to.retain(|&b| b != shown);
        to.push(shown);
        self.display(buffers, target);
        true
    }

    pub fn point(&self, buffers: &Buffers) -> usize {
        buffers
            .get(self.buffer)
            .and_then(|b| b.marker(self.point))
            .expect("window point is live")
    }

    pub(crate) fn set_point(&self, buffers: &mut Buffers, char_idx: usize) -> Result<(), Error> {
        self.live(buffers)?.set_marker(self.point, char_idx)
    }

    /// Records point as where it was last in the prompt area when `prompt`, else in the transcript.
    pub(crate) fn remember(&mut self, buffers: &mut Buffers, prompt: bool) {
        let point = self.point(buffers);
        self.remember_at(buffers, prompt, point);
    }

    /// Records `point` as where point was last in the prompt area when `prompt`, else in the
    /// transcript.
    pub(crate) fn remember_at(&mut self, buffers: &mut Buffers, prompt: bool, point: usize) {
        let buffer = buffers.get_mut(self.buffer).expect("window buffer is live");
        match self.parts[usize::from(prompt)] {
            Some(m) => buffer.set_marker(m, point),
            None => (buffer.add_marker(point, InsertionType::Stay))
                .map(|m| self.parts[usize::from(prompt)] = Some(m)),
        }
        .expect("point is in the buffer");
    }

    /// Where point was last in the prompt area when `prompt`, else in the transcript.
    pub(crate) fn remembered(&self, buffers: &Buffers, prompt: bool) -> Option<usize> {
        self.parts[usize::from(prompt)].and_then(|m| buffers.get(self.buffer)?.marker(m))
    }

    /// The mark, or `None` until a command sets it.
    pub fn mark(&self, buffers: &Buffers) -> Option<usize> {
        self.mark.and_then(|m| buffers.get(self.buffer)?.marker(m))
    }

    pub(crate) fn set_mark(&mut self, buffers: &mut Buffers, char_idx: usize) -> Result<(), Error> {
        let buffer = self.live(buffers)?;
        match self.mark {
            Some(m) => buffer.set_marker(m, char_idx),
            None => {
                self.mark = Some(buffer.add_marker(char_idx, InsertionType::Stay)?);
                Ok(())
            }
        }
    }

    /// Sets the mark at `char_idx`, pushing the old one onto the mark ring.
    pub(crate) fn push_mark(
        &mut self,
        buffers: &mut Buffers,
        char_idx: usize,
        activate: bool,
    ) -> Result<(), Error> {
        let buffer = buffers
            .get_mut(self.buffer)
            .ok_or(Error::NoSuchBuffer(self.buffer))?;
        let new = buffer.add_marker(char_idx, InsertionType::Stay)?;
        if let Some(old) = self.mark.replace(new) {
            self.ring.insert(0, old);
            if self.ring.len() > MARK_RING_MAX {
                buffer.remove_marker(self.ring.pop().expect("ring is full"));
            }
        }
        self.active = activate;
        Ok(())
    }

    /// Makes the ring's first mark the mark and puts the old one at the ring's end, deactivated.
    pub(crate) fn pop_mark(&mut self) {
        if let Some(old) = self.mark
            && !self.ring.is_empty()
        {
            self.ring.push(old);
            self.mark = Some(self.ring.remove(0));
        }
        self.active = false;
    }

    /// The mark ring's positions, most recent first.
    #[cfg(test)]
    pub(crate) fn ring(&self, buffers: &Buffers) -> Vec<usize> {
        let buffer = buffers.get(self.buffer).expect("window buffer is live");
        self.ring.iter().filter_map(|&m| buffer.marker(m)).collect()
    }

    /// Whether the mark is set and active.
    pub fn active(&self) -> bool {
        self.active && self.mark.is_some()
    }

    pub(crate) fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Moves the first row just far enough that point's row is among the `rows` shown, and
    /// returns the first line.
    pub fn scroll(&mut self, buffers: &Buffers, rows: usize) -> usize {
        let buffer = buffers.get(self.buffer).expect("window buffer is live");
        let (line, col) = buffer.line_col(self.point(buffers)).unwrap_or_default();
        self.rows = rows.max(1);
        let row = self.text_row(buffer, line, col);
        // On the last line, the rows after it show too, as long as point's row does.
        let below: usize = (self.diff_rows_around(buffer, line).1.iter())
            .map(|r| self.diff_row_rows(buffer, r))
            .sum();
        let last = line + 1 == buffer.len_lines() && row + 1 == self.block(buffer, line);
        let tail = if last { below } else { 0 };
        // The lowest first row: `rows - 1` rows above point's, less the tail.
        let (low, low_row) = self.back(buffer, (line, row), (self.rows - 1).saturating_sub(tail));
        if self.top_row > 0 && self.top < buffer.len_lines() {
            self.top_row = self.top_row.min(self.block(buffer, self.top) - 1);
        }
        (self.top, self.top_row) = (self.top, self.top_row).clamp((low, low_row), (line, row));
        self.top
    }

    /// Where each visual row of `buffer`'s `line` starts at the last redisplay's width, `[0]`
    /// when it truncates or is a table's.
    // shortcut: rows are counted in buffer chars, so a fold on a wrapped line makes it count more rows than it shows; count display chars when folds get common.
    pub(crate) fn row_starts(&self, buffer: &Buffer, line: usize) -> Vec<usize> {
        let Some((width, word)) = buffer.wrap(self.cols).filter(|_| !buffer.table_line(line))
        else {
            return vec![0];
        };
        let text = buffer.text().line(line);
        let end = buffer
            .char_idx(line, usize::MAX)
            .expect("line is in the buffer");
        let len = end - buffer.text().line_to_char(line);
        let width = width.saturating_sub(buffer.line_indent(line)).max(1);
        display::row_starts(len, width, word, |i| text.char(i).is_whitespace())
    }

    /// The row of `line`'s block that its char column `col` is on.
    fn text_row(&self, buffer: &Buffer, line: usize, col: usize) -> usize {
        self.above(buffer, line) + self.row_starts(buffer, line).partition_point(|&s| s <= col) - 1
    }

    /// The rows `line` takes in scrolling: the diff rows above it, then its text's.
    fn block(&self, buffer: &Buffer, line: usize) -> usize {
        self.above(buffer, line) + self.row_starts(buffer, line).len()
    }

    /// The rows of the diff rows drawn above `line`'s text.
    pub(crate) fn above(&self, buffer: &Buffer, line: usize) -> usize {
        let rows = self.diff_rows_around(buffer, line).0;
        rows.iter().map(|r| self.diff_row_rows(buffer, r)).sum()
    }

    pub(crate) fn has_diff_rows(&self) -> bool {
        !self.diff_rows.is_empty()
    }

    /// Replaces the diff rows with `rows`, each anchored to a buffer line, past the last clamped
    /// to it.
    pub fn set_diff_rows(&mut self, buffers: &mut Buffers, rows: Vec<(usize, DiffRow)>) {
        let buffer = self.live(buffers).expect("window buffer is live");
        for (m, _) in self.diff_rows.drain(..) {
            buffer.remove_marker(m);
        }
        let last = buffer.len_lines() - 1;
        self.diff_rows = (rows.into_iter())
            .map(|(line, row)| {
                let at = buffer
                    .char_idx(line.min(last), 0)
                    .expect("line is in the buffer");
                // Advance: text typed at the line's start leaves the row by the line's old text.
                let m = buffer.add_marker(at, InsertionType::Advance);
                (m.expect("at is in the buffer"), row)
            })
            .collect();
    }

    /// The diff rows drawn above `line`'s text, those after the line before first, and the ones
    /// after it when it is the last.
    pub(crate) fn diff_rows_around(
        &self,
        buffer: &Buffer,
        line: usize,
    ) -> (Vec<&DiffRow>, Vec<&DiffRow>) {
        // shortcut: scans every row for each line asked about; keep them sorted by line if large diffs scroll slowly.
        let (mut above, mut before, mut below) = (Vec::new(), Vec::new(), Vec::new());
        let last = buffer.len_lines() - 1;
        for (m, row) in &self.diff_rows {
            let at = buffer.marker(*m).expect("diff row markers are live");
            let anchor = buffer.text().char_to_line(at);
            match (row.after, anchor) {
                (true, a) if a + 1 == line => above.push(row),
                (false, a) if a == line => before.push(row),
                (true, a) if a == line && line == last => below.push(row),
                _ => {}
            }
        }
        above.extend(before);
        (above, below)
    }

    /// The rows `row` takes: its text's, wrapped as a line would be, or its height.
    pub(crate) fn diff_row_rows(&self, buffer: &Buffer, row: &DiffRow) -> usize {
        let text = match buffer.wrap(self.cols) {
            Some((width, word)) => {
                let chars: Vec<char> = row.runs.iter().flat_map(|(t, _)| t.chars()).collect();
                let space = |i: usize| chars[i].is_whitespace();
                display::row_starts(chars.len(), width.max(1), word, space).len()
            }
            None => 1,
        };
        text.max(row.height)
    }

    /// The first line shown and its first row.
    pub(crate) fn top(&self) -> (usize, usize) {
        (self.top, self.top_row)
    }

    /// The first row shown of the first line at the last `scroll`.
    pub(crate) fn top_row(&self) -> usize {
        self.top_row
    }

    /// The row `n` rows above `(line, row)`, past folds, or the buffer's first.
    pub(crate) fn back(
        &self,
        buffer: &Buffer,
        (mut line, mut row): (usize, usize),
        n: usize,
    ) -> (usize, usize) {
        for _ in 0..n {
            match (row, line) {
                (0, 0) => break,
                (0, _) => {
                    line = buffer.unfolded_line(line - 1, false);
                    row = self.block(buffer, line) - 1;
                }
                _ => row -= 1,
            }
        }
        (line, row)
    }

    /// `at`, or the nearest row start the `rows` rows from the top show.
    pub(crate) fn shown(&self, buffer: &Buffer, at: usize) -> usize {
        let (line, col) = buffer.line_col(at).unwrap_or_default();
        let row = self.text_row(buffer, line, col);
        let mut top = (self.top, self.top_row);
        if top.1 > 0 && top.0 < buffer.len_lines() {
            top.1 = top.1.min(self.block(buffer, top.0) - 1);
        }
        let mut to = match (line, row) < top {
            true => top,
            // shortcut: clamps by whole lines, so a point below the rows lands on a line start; walk rows if that bites.
            // No line past this one shows, as each takes a row.
            false => (line, row).min((self.top + self.rows, 0)),
        };
        while self.back(buffer, to, self.rows - 1) > top {
            to = self.back(buffer, to, 1);
        }
        match to == (line, row) {
            true => at,
            false => {
                let row = to.1.saturating_sub(self.above(buffer, to.0));
                let start = self.row_starts(buffer, to.0)[row];
                buffer.char_idx(to.0, start).expect("a shown line")
            }
        }
    }

    /// Shows from `n` rows above the row of `at`, or from the buffer's start.
    pub(crate) fn show_above(&mut self, buffers: &Buffers, at: usize, n: usize) {
        let buffer = buffers.get(self.buffer).expect("window buffer is live");
        let (line, col) = buffer.line_col(at).unwrap_or_default();
        let (top, row) = self.back(buffer, (line, self.text_row(buffer, line, col)), n);
        (self.top, self.top_row, self.follow) = (top, row, false);
    }

    /// Shows `rows` rows from `(top, top_row)`, as `scroll` would have.
    pub(crate) fn show_from(&mut self, (top, top_row): (usize, usize), rows: usize) {
        (self.top, self.top_row, self.rows) = (top, top_row, rows.max(1));
    }

    pub(crate) fn cols(&self) -> usize {
        self.cols
    }

    /// Sets the columns long lines wrap at, as shown at this redisplay.
    pub(crate) fn set_cols(&mut self, cols: usize) {
        self.cols = cols;
    }

    /// Moves point to `char_idx`, centering its line when it is not among the rows shown.
    pub(crate) fn jump(&mut self, buffers: &mut Buffers, char_idx: usize) -> Result<(), Error> {
        self.set_point(buffers, char_idx)?;
        let buffer = buffers.get(self.buffer).expect("window buffer is live");
        let (line, _) = buffer.line_col(char_idx)?;
        if !(self.top..self.top + self.rows).contains(&line) {
            (self.top, self.top_row) = (line.saturating_sub(self.rows / 2), 0);
        }
        Ok(())
    }

    /// Shows from `line` on; the next `scroll` moves it if point's line is not shown.
    pub(crate) fn set_top(&mut self, line: usize) {
        (self.top, self.top_row, self.follow) = (line, 0, false);
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Moves the first column shown just far enough that `col` is among the `cols` shown, 0 while
    /// it fits from column 0, and returns it; a window with no columns does not scroll.
    pub(crate) fn hscroll(&mut self, col: usize, cols: usize) -> usize {
        self.left = match cols == 0 || col < cols {
            true => 0,
            false => self.left.clamp(col + 1 - cols, col),
        };
        self.left
    }

    /// The first column shown of point's line at the last redisplay.
    pub fn left(&self) -> usize {
        self.left
    }

    fn live<'a>(&self, buffers: &'a mut Buffers) -> Result<&'a mut Buffer, Error> {
        buffers
            .get_mut(self.buffer)
            .ok_or(Error::NoSuchBuffer(self.buffer))
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct WindowId(pub usize);

/// The frame's windows as a binary split tree.
#[derive(Debug)]
pub enum Tree {
    Leaf(WindowId),
    Split {
        /// Side by side when true, one above the other when false.
        side_by_side: bool,
        /// The share of the space the first part takes.
        ratio: f32,
        first: Box<Tree>,
        second: Box<Tree>,
    },
}

impl Tree {
    /// Splits the leaf `id` in half, `new` going below or right of it.
    pub fn split(&mut self, id: WindowId, new: WindowId, side_by_side: bool) {
        match self {
            Tree::Leaf(leaf) if *leaf == id => {
                *self = Tree::Split {
                    side_by_side,
                    ratio: 0.5,
                    first: Box::new(Tree::Leaf(id)),
                    second: Box::new(Tree::Leaf(new)),
                }
            }
            Tree::Leaf(_) => {}
            Tree::Split { first, second, .. } => {
                first.split(id, new, side_by_side);
                second.split(id, new, side_by_side);
            }
        }
    }

    /// Removes the leaf `id`, its sibling taking its parent's place, and returns the sibling's
    /// first leaf; `None` if `id` is the root or not in the tree.
    pub fn remove(&mut self, id: WindowId) -> Option<WindowId> {
        let Tree::Split { first, second, .. } = self else {
            return None;
        };
        let sibling = match (&**first, &**second) {
            (Tree::Leaf(l), _) if *l == id => std::mem::replace(&mut **second, Tree::Leaf(id)),
            (_, Tree::Leaf(l)) if *l == id => std::mem::replace(&mut **first, Tree::Leaf(id)),
            _ => return first.remove(id).or_else(|| second.remove(id)),
        };
        *self = sibling;
        Some(self.leaves()[0])
    }

    /// The leaves top to bottom, left to right.
    pub fn leaves(&self) -> Vec<WindowId> {
        match self {
            Tree::Leaf(id) => vec![*id],
            Tree::Split { first, second, .. } => [first.leaves(), second.leaves()].concat(),
        }
    }

    /// Each leaf's part of `rect`, in `leaves` order, split edges snapped to whole `cell`s
    /// (width, height) with a stacked part's `chrome` px left out of its whole lines, and a
    /// divider between side-by-side parts; a zero cell side is not snapped.
    pub fn layout(&self, rect: Rect, cell: (f32, f32), chrome: f32) -> Vec<(WindowId, Rect)> {
        let snap = |v: f32, cell: f32| {
            if cell > 0. {
                (v / cell).round() * cell
            } else {
                v
            }
        };
        match self {
            Tree::Leaf(id) => vec![(*id, rect)],
            Tree::Split {
                side_by_side,
                ratio,
                first,
                second,
            } => {
                let (mut a, mut b) = (rect, rect);
                if *side_by_side {
                    a.width = snap(rect.width * ratio, cell.0);
                    b.x += a.width + DIVIDER;
                    b.width = (b.width - a.width - DIVIDER).max(0.);
                } else {
                    a.height = snap((rect.height * ratio - chrome).max(0.), cell.1) + chrome;
                    b.y += a.height;
                    b.height = (b.height - a.height).max(0.);
                }
                [
                    first.layout(a, cell, chrome),
                    second.layout(b, cell, chrome),
                ]
                .concat()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_tree_splits_lays_out_and_removes() {
        let w = WindowId;
        let mut tree = Tree::Leaf(w(0));
        assert_eq!(tree.remove(w(0)), None, "the sole window stays");
        tree.split(w(0), w(1), false);
        tree.split(w(0), w(2), false);
        let frame = Rect {
            x: 0.,
            y: 0.,
            width: 80.,
            height: 100.,
        };
        // A frame 10 cells high: halves round to whole cells.
        let cell = (10., 10.);
        let heights: Vec<_> = tree
            .layout(frame, cell, 0.)
            .iter()
            .map(|(id, r)| (*id, r.y, r.height))
            .collect();
        assert_eq!(
            heights,
            [(w(0), 0., 30.), (w(2), 30., 20.), (w(1), 50., 50.)]
        );
        tree.split(w(1), w(3), true);
        let lower: Vec<_> = tree.layout(frame, cell, 0.)[2..]
            .iter()
            .map(|(_, r)| (r.x, r.width))
            .collect();
        assert_eq!(lower, [(0., 40.), (41., 39.)], "1 px for the divider");
        assert_eq!(tree.remove(w(0)), Some(w(2)));
        assert_eq!(tree.leaves(), [w(2), w(1), w(3)]);
        assert_eq!(tree.layout(frame, cell, 0.)[0].1.height, 50.);
        let chrome: Vec<_> = (tree.layout(frame, cell, 3.).iter())
            .map(|(_, r)| (r.y, r.height))
            .collect();
        assert_eq!(
            chrome,
            [(0., 53.), (53., 47.), (53., 47.)],
            "whole lines over 3 px"
        );
        assert_eq!(tree.remove(w(1)), Some(w(3)));
        assert_eq!(tree.remove(w(2)), Some(w(3)));
        assert_eq!(tree.leaves(), [w(3)]);
    }

    fn window_on(text: &str) -> (Buffers, Window) {
        let mut buffers = Buffers::default();
        let id = buffers.create("t");
        buffers.get_mut(id).unwrap().insert(0, text).unwrap();
        let w = Window::new(&mut buffers, id);
        (buffers, w)
    }

    #[test]
    fn an_edit_before_point_moves_point() {
        let (mut buffers, w) = window_on("abcdef");
        w.set_point(&mut buffers, 3).unwrap();
        let b = buffers.get_mut(w.buffer()).unwrap();
        b.insert(1, "XY").unwrap();
        assert_eq!(w.point(&buffers), 5);
        buffers.get_mut(w.buffer()).unwrap().insert(5, "Z").unwrap();
        assert_eq!(w.point(&buffers), 5, "text inserted at point goes after it");
        buffers.get_mut(w.buffer()).unwrap().delete(1..6).unwrap();
        assert_eq!(w.point(&buffers), 1);
        assert_eq!(w.set_point(&mut buffers, 9), Err(Error::OutOfRange));
    }

    #[test]
    fn mark_is_unset_then_follows_edits() {
        let (mut buffers, mut w) = window_on("abcdef");
        assert_eq!(w.mark(&buffers), None);
        w.set_mark(&mut buffers, 4).unwrap();
        buffers.get_mut(w.buffer()).unwrap().delete(0..2).unwrap();
        assert_eq!(w.mark(&buffers), Some(2));
        w.set_mark(&mut buffers, 0).unwrap();
        assert_eq!(w.mark(&buffers), Some(0));
    }

    #[test]
    fn mark_ring_pushes_pops_and_drops_the_oldest() {
        let (mut buffers, mut w) = window_on("abcdefghijklmnopqrstuvwxyz");
        w.pop_mark();
        assert_eq!(w.mark(&buffers), None, "nothing to pop");
        w.push_mark(&mut buffers, 0, true).unwrap();
        let first = w.mark.unwrap();
        for p in 1..18 {
            w.push_mark(&mut buffers, p, p % 2 == 0).unwrap();
        }
        assert_eq!((w.mark(&buffers), w.active()), (Some(17), false));
        assert_eq!(w.ring(&buffers), (1..17).rev().collect::<Vec<_>>());
        w.set_active(true);
        w.pop_mark();
        assert_eq!((w.mark(&buffers), w.active()), (Some(16), false));
        assert_eq!(w.ring(&buffers)[..2], [15, 14]);
        assert_eq!(w.ring(&buffers).last(), Some(&17));
        let buffer = buffers.get(w.buffer()).unwrap();
        assert_eq!(
            buffer.marker(first),
            None,
            "the dropped mark's marker is removed"
        );
    }

    #[test]
    fn scrolling_follows_point() {
        // Every line is two chars, so line n starts at 2n.
        let (mut buffers, mut w) = window_on("0\n1\n2\n3\n4\n5\n6");
        assert_eq!(w.scroll(&buffers, 3), 0);
        for (line, top) in [(2, 0), (5, 3), (4, 3), (1, 1)] {
            w.set_point(&mut buffers, 2 * line).unwrap();
            assert_eq!(w.scroll(&buffers, 3), top, "point on line {line}");
        }
        assert_eq!(w.scroll(&buffers, 0), 1);
    }

    #[test]
    fn scrolling_counts_the_rows_of_wrapped_lines() {
        // 5 columns, so 4 chars to a row.
        let (mut buffers, mut w) = window_on(&"a".repeat(16));
        w.set_cols(5);
        w.set_point(&mut buffers, 16).unwrap();
        assert_eq!(
            (w.scroll(&buffers, 3), w.top_row()),
            (0, 1),
            "end of a 4-row line"
        );
        w.set_point(&mut buffers, 5).unwrap();
        assert_eq!(
            (w.scroll(&buffers, 3), w.top_row()),
            (0, 1),
            "row 1 is shown"
        );
        w.set_point(&mut buffers, 0).unwrap();
        assert_eq!(
            (w.scroll(&buffers, 3), w.top_row()),
            (0, 0),
            "back to row 0"
        );

        let (mut buffers, mut w) = window_on("aaaaaaaa\nbbbbbbbb\nc");
        w.set_cols(5);
        w.set_point(&mut buffers, 18).unwrap();
        assert_eq!(
            (w.scroll(&buffers, 3), w.top_row()),
            (1, 0),
            "below two 2-row lines"
        );
    }

    #[test]
    fn hscroll_follows_the_column_and_resets_when_it_fits() {
        let (mut buffers, mut w) = window_on("");
        let cols = 40;
        for (col, left) in [(39, 0), (100, 61), (80, 61), (50, 50), (60, 50), (39, 0)] {
            assert_eq!(w.hscroll(col, cols), left, "column {col}");
        }
        w.hscroll(100, cols);
        assert_eq!(w.split(&mut buffers).left(), 61, "a split keeps it");
        let other = buffers.create("o");
        w.show(&mut buffers, other);
        assert_eq!(w.left(), 0, "showing another buffer resets it");
        assert_eq!(w.hscroll(100, 0), 0, "no columns, no scroll");
    }

    #[test]
    fn a_split_copies_point_and_a_released_window_stops_following_edits() {
        let (mut buffers, mut w) = window_on("abcdef");
        w.set_point(&mut buffers, 3).unwrap();
        w.push_mark(&mut buffers, 1, true).unwrap();
        let new = w.split(&mut buffers);
        assert_eq!((new.point(&buffers), new.mark(&buffers)), (3, None));
        let (point, mark) = (w.point, w.mark.unwrap());
        w.release(&mut buffers);
        buffers
            .get_mut(w.buffer())
            .unwrap()
            .insert(0, "XY")
            .unwrap();
        let buffer = buffers.get(w.buffer()).unwrap();
        assert_eq!([point, mark].map(|m| buffer.marker(m)), [None; 2]);
        assert_eq!(
            new.point(&buffers),
            5,
            "the other window still follows edits"
        );
    }

    #[test]
    fn showing_another_buffer_drops_markers_from_the_old_one() {
        let (mut buffers, mut w) = window_on("abc");
        let old = w.buffer();
        w.set_point(&mut buffers, 2).unwrap();
        w.push_mark(&mut buffers, 1, true).unwrap();
        w.push_mark(&mut buffers, 0, true).unwrap();
        let (point, mark, ring) = (w.point, w.mark.unwrap(), w.ring[0]);
        let new = buffers.create("n");
        w.show(&mut buffers, new);
        assert_eq!(
            (w.buffer(), w.point(&buffers), w.mark(&buffers)),
            (new, 0, None)
        );
        assert_eq!((w.ring(&buffers), w.active()), (vec![], false));
        let old = buffers.get(old).unwrap();
        let markers = [point, mark, ring].map(|m| old.marker(m));
        assert_eq!(markers, [None; 3]);
    }

    #[test]
    fn history_goes_back_and_forward_and_drops_killed_buffers() {
        let (mut buffers, mut w) = window_on("");
        let a = w.buffer();
        let [b, c] = ["b", "c"].map(|n| buffers.create(n));
        w.show(&mut buffers, b);
        w.show(&mut buffers, c);
        let split = w.split(&mut buffers);
        assert_eq!(
            (&split.prev, &split.next),
            (&vec![a, b], &vec![]),
            "a split copies it"
        );
        let mut cycle = |w: &mut Window, forward| {
            assert!(w.cycle(&mut buffers, forward, &[]));
            w.buffer()
        };
        assert_eq!([false, false, true].map(|f| cycle(&mut w, f)), [b, a, b]);
        w.show(&mut buffers, c);
        assert_eq!(
            (&w.prev, &w.next),
            (&vec![a, b], &vec![]),
            "showing forgets the way forward"
        );
        buffers.kill(a).unwrap();
        buffers.kill(c).unwrap();
        w.drop_killed(&mut buffers, None, b);
        assert_eq!((w.buffer(), &w.prev), (b, &vec![]));
    }
}
