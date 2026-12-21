use crate::buffer::BufferId;
use ratatui::layout::Rect;

pub(crate) type WindowId = usize;

pub(crate) struct Tab {
    pub(crate) windows: Vec<Window>,
    pub(crate) layout: LayoutNode,
    pub(crate) active_window: WindowId,
    pub(crate) previous_window: Option<WindowId>,
}

impl Tab {
    pub(crate) fn new(window: Window) -> Self {
        let win_id = window.id;
        Self {
            windows: vec![window],
            layout: LayoutNode::Leaf(win_id),
            active_window: win_id,
            previous_window: None,
        }
    }

    pub(crate) fn window(&self, id: WindowId) -> &Window {
        self.windows
            .iter()
            .find(|w| w.id == id)
            .expect("window must exist")
    }

    pub(crate) fn window_mut(&mut self, id: WindowId) -> &mut Window {
        self.windows
            .iter_mut()
            .find(|w| w.id == id)
            .expect("window must exist")
    }

    pub(crate) fn active_win(&self) -> &Window {
        self.window(self.active_window)
    }

    pub(crate) fn active_win_mut(&mut self) -> &mut Window {
        let id = self.active_window;
        self.window_mut(id)
    }

    pub(crate) fn focus(&mut self, target: WindowId) {
        if target != self.active_window && self.windows.iter().any(|w| w.id == target) {
            self.previous_window = Some(self.active_window);
            self.active_window = target;
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Window {
    pub(crate) id: WindowId,
    pub(crate) buffer_id: BufferId,
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) top: usize,
    pub(crate) left: usize,
    pub(crate) folds: Vec<(usize, usize)>,
}

impl Window {
    pub(crate) fn new(id: WindowId, buffer_id: BufferId) -> Self {
        Self {
            id,
            buffer_id,
            row: 0,
            col: 0,
            top: 0,
            left: 0,
            folds: Vec::new(),
        }
    }

    pub(crate) fn is_line_hidden(&self, row: usize) -> bool {
        self.folds
            .iter()
            .any(|&(start, end)| row > start && row <= end)
    }

    pub(crate) fn close_fold(&mut self, start: usize, end: usize) {
        if end <= start {
            return;
        }
        self.folds.retain(|&(s, e)| e < start || s > end);
        self.folds.push((start, end));
        self.folds.sort_by_key(|&(s, _)| s);
        if self.row > start && self.row <= end {
            self.row = start;
        }
    }

    pub(crate) fn open_fold_at(&mut self, row: usize) -> bool {
        let before = self.folds.len();
        self.folds
            .retain(|&(start, end)| !(row >= start && row <= end));
        self.folds.len() != before
    }

    pub(crate) fn open_all_folds(&mut self) {
        self.folds.clear();
    }

    pub(crate) fn next_visible_row(&self, from: usize, delta: isize, max_row: usize) -> usize {
        if delta == 0 || max_row == 0 {
            return from.min(max_row);
        }
        let step: isize = if delta > 0 { 1 } else { -1 };
        let mut remaining = delta.abs();
        let mut cur = from.min(max_row) as isize;
        while remaining > 0 {
            let next = cur + step;
            if next < 0 || next > max_row as isize {
                break;
            }
            cur = next;
            if !self.is_line_hidden(cur as usize) {
                remaining -= 1;
            }
        }
        while cur > 0 && self.is_line_hidden(cur as usize) {
            cur -= 1;
        }
        cur as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SplitDirection {
    /// Stacked top and bottom (`:split`).
    Horizontal,
    /// Side by side (`:vsplit`).
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoveDirection {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub(crate) enum LayoutNode {
    Leaf(WindowId),
    Split {
        direction: SplitDirection,
        ratio: f32,
        first: Box<LayoutNode>,
        second: Box<LayoutNode>,
    },
}

impl LayoutNode {
    pub(crate) fn split_window(
        &mut self,
        target: WindowId,
        new_id: WindowId,
        direction: SplitDirection,
    ) -> bool {
        match self {
            Self::Leaf(id) if *id == target => {
                let first = Box::new(Self::Leaf(*id));
                let second = Box::new(Self::Leaf(new_id));
                *self = Self::Split {
                    direction,
                    ratio: 0.5,
                    first,
                    second,
                };
                true
            }
            Self::Leaf(_) => false,
            Self::Split { first, second, .. } => {
                first.split_window(target, new_id, direction)
                    || second.split_window(target, new_id, direction)
            }
        }
    }

    pub(crate) fn close_window(&mut self, target: WindowId) -> bool {
        let replacement = match self {
            Self::Leaf(_) => return false,
            Self::Split { first, second, .. } => {
                if matches!(first.as_ref(), Self::Leaf(id) if *id == target) {
                    Some((**second).clone())
                } else if matches!(second.as_ref(), Self::Leaf(id) if *id == target) {
                    Some((**first).clone())
                } else {
                    return first.close_window(target) || second.close_window(target);
                }
            }
        };
        if let Some(node) = replacement {
            *self = node;
            true
        } else {
            false
        }
    }

    pub(crate) fn contains(&self, target: WindowId) -> bool {
        match self {
            Self::Leaf(id) => *id == target,
            Self::Split { first, second, .. } => first.contains(target) || second.contains(target),
        }
    }

    pub(crate) fn resize_window(
        &mut self,
        target: WindowId,
        direction: SplitDirection,
        delta: f32,
    ) -> bool {
        match self {
            Self::Leaf(_) => false,
            Self::Split {
                direction: split_dir,
                ratio,
                first,
                second,
            } => {
                if first.resize_window(target, direction, delta)
                    || second.resize_window(target, direction, delta)
                {
                    return true;
                }
                if *split_dir == direction {
                    if first.contains(target) {
                        *ratio = (*ratio + delta).clamp(0.15, 0.85);
                        return true;
                    }
                    if second.contains(target) {
                        *ratio = (*ratio - delta).clamp(0.15, 0.85);
                        return true;
                    }
                }
                false
            }
        }
    }

    pub(crate) fn equalize(&mut self) {
        if let Self::Split {
            ratio,
            first,
            second,
            ..
        } = self
        {
            *ratio = 0.5;
            first.equalize();
            second.equalize();
        }
    }

    pub(crate) fn window_ids(&self) -> Vec<WindowId> {
        let mut ids = Vec::new();
        self.collect_ids(&mut ids);
        ids
    }

    fn collect_ids(&self, out: &mut Vec<WindowId>) {
        match self {
            Self::Leaf(id) => out.push(*id),
            Self::Split { first, second, .. } => {
                first.collect_ids(out);
                second.collect_ids(out);
            }
        }
    }

    pub(crate) fn compute_rects(&self, area: Rect) -> (Vec<(WindowId, Rect)>, Vec<Rect>) {
        let mut panes = Vec::new();
        let mut dividers = Vec::new();
        self.compute_inner(area, &mut panes, &mut dividers);
        (panes, dividers)
    }

    fn compute_inner(
        &self,
        area: Rect,
        panes: &mut Vec<(WindowId, Rect)>,
        dividers: &mut Vec<Rect>,
    ) {
        match self {
            Self::Leaf(id) => panes.push((*id, area)),
            Self::Split {
                direction,
                ratio,
                first,
                second,
            } => match direction {
                SplitDirection::Horizontal => {
                    if area.height < 4 {
                        first.compute_inner(area, panes, dividers);
                        return;
                    }
                    let first_h = ((area.height as f32 * *ratio).round() as u16)
                        .clamp(2, area.height.saturating_sub(2));
                    let second_h = area.height.saturating_sub(first_h);
                    let top = Rect::new(area.x, area.y, area.width, first_h);
                    let bottom = Rect::new(area.x, area.y + first_h, area.width, second_h);
                    first.compute_inner(top, panes, dividers);
                    second.compute_inner(bottom, panes, dividers);
                }
                SplitDirection::Vertical => {
                    if area.width < 5 {
                        first.compute_inner(area, panes, dividers);
                        return;
                    }
                    let usable = area.width.saturating_sub(1);
                    let first_w = ((usable as f32 * *ratio).round() as u16)
                        .clamp(2, usable.saturating_sub(2));
                    let second_w = usable.saturating_sub(first_w);
                    let left = Rect::new(area.x, area.y, first_w, area.height);
                    let divider = Rect::new(area.x + first_w, area.y, 1, area.height);
                    let right = Rect::new(area.x + first_w + 1, area.y, second_w, area.height);
                    dividers.push(divider);
                    first.compute_inner(left, panes, dividers);
                    second.compute_inner(right, panes, dividers);
                }
            },
        }
    }

    pub(crate) fn focus_direction(
        &self,
        area: Rect,
        current: WindowId,
        direction: MoveDirection,
    ) -> Option<WindowId> {
        let (panes, _) = self.compute_rects(area);
        let (_, cur_rect) = panes.iter().copied().find(|(id, _)| *id == current)?;
        let cur_cx = cur_rect.x as i32 + cur_rect.width as i32 / 2;
        let cur_cy = cur_rect.y as i32 + cur_rect.height as i32 / 2;

        panes
            .into_iter()
            .filter(|(id, _)| *id != current)
            .filter(|(_, rect)| match direction {
                MoveDirection::Left => rect.x + rect.width <= cur_rect.x,
                MoveDirection::Right => rect.x >= cur_rect.x + cur_rect.width,
                MoveDirection::Up => rect.y + rect.height <= cur_rect.y,
                MoveDirection::Down => rect.y >= cur_rect.y + cur_rect.height,
            })
            .min_by_key(|(_, rect)| {
                let cx = rect.x as i32 + rect.width as i32 / 2;
                let cy = rect.y as i32 + rect.height as i32 / 2;
                match direction {
                    MoveDirection::Left | MoveDirection::Right => {
                        let primary = (cx - cur_cx).abs();
                        let overlap = rect.y < cur_rect.y + cur_rect.height
                            && cur_rect.y < rect.y + rect.height;
                        let secondary = if overlap { 0 } else { 10_000 } + (cy - cur_cy).abs();
                        (secondary / 10_000, primary, secondary)
                    }
                    MoveDirection::Up | MoveDirection::Down => {
                        let primary = (cy - cur_cy).abs();
                        let overlap = rect.x < cur_rect.x + cur_rect.width
                            && cur_rect.x < rect.x + rect.width;
                        let secondary = if overlap { 0 } else { 10_000 } + (cx - cur_cx).abs();
                        (secondary / 10_000, primary, secondary)
                    }
                }
            })
            .map(|(id, _)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_focus_and_close_work_for_nested_panes() {
        let mut layout = LayoutNode::Leaf(0);
        assert!(layout.split_window(0, 1, SplitDirection::Vertical));
        assert!(layout.split_window(1, 2, SplitDirection::Horizontal));
        let area = Rect::new(0, 0, 100, 40);
        let (panes, dividers) = layout.compute_rects(area);
        assert_eq!(panes.len(), 3);
        assert_eq!(dividers.len(), 1);
        assert_eq!(
            layout.focus_direction(area, 0, MoveDirection::Right),
            Some(1)
        );
        assert_eq!(
            layout.focus_direction(area, 1, MoveDirection::Down),
            Some(2)
        );
        assert_eq!(layout.focus_direction(area, 2, MoveDirection::Up), Some(1));
        assert_eq!(
            layout.focus_direction(area, 2, MoveDirection::Left),
            Some(0)
        );
        assert!(layout.close_window(1));
        assert_eq!(layout.window_ids(), vec![0, 2]);
        assert!(layout.close_window(2));
        assert_eq!(layout.window_ids(), vec![0]);
        assert!(!layout.close_window(0));
    }

    #[test]
    fn resize_clamps_ratio_and_equalize_resets() {
        let mut layout = LayoutNode::Leaf(0);
        layout.split_window(0, 1, SplitDirection::Vertical);
        for _ in 0..20 {
            layout.resize_window(0, SplitDirection::Vertical, 0.1);
        }
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!((ratio - 0.85).abs() < 1e-6);
        } else {
            panic!("expected split");
        }
        layout.equalize();
        if let LayoutNode::Split { ratio, .. } = layout {
            assert!((ratio - 0.5).abs() < 1e-6);
        }
    }
}
