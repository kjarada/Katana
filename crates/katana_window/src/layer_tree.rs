//! The layer tree as the Layers panel and a view's Layers popup draw it (docs/desktop.md, "The
//! Layers panel is a tree that opens and closes"): which rows a closed branch hides, the arrow that
//! opens and closes a branch, and the guide lines that join each layer to the one it is under.
//!
//! One home for both, so the two trees open, close and read the same way: the owner asked for the
//! panel's arrows (2026-12-14), then for "the same in layers in the view button, and also add a
//! tree structure line".

use std::collections::BTreeSet;

use egui::{Rect, Rangef, Response, Stroke, Ui, Vec2};

use crate::drive::controls;
use crate::main_window::panels::LIST_ROW;
use crate::theme::palette;

/// How far a row is set in for each branch over it, and the slot its arrow (or a leaf's nothing)
/// takes: the same, so a child's arrow stands under its parent's name and each guide line runs
/// down the middle of an arrow's slot.
pub const BRANCH_INDENT: f32 = 14.0;
pub const BRANCH_SLOT: f32 = 14.0;

/// Whether every branch over `path` is open in `open`: whether its row is drawn. A top layer
/// always is.
pub fn branches_open(open: &BTreeSet<String>, path: &str) -> bool {
    path.match_indices('/')
        .all(|(at, _)| open.contains(&path[..at]))
}

/// Every branch over `path` opened in `open`, so its row is drawn.
pub fn reveal_layer(open: &mut BTreeSet<String>, path: &str) {
    for (at, _) in path.match_indices('/') {
        open.insert(String::from(&path[..at]));
    }
}

/// `path`'s place in a tree of the layers `is_layer` names, where a path segment that is not
/// itself a layer is no row (the Layers panel's): how many layers it is under - its depth - where
/// its row's words start (after the nearest layer over it, so a row under a segment that is no
/// layer reads "b/c", not "c"), and whether every layer over it is open in `open`. A layer under
/// a segment that is no layer was otherwise under a branch with no arrow, and never shown.
pub fn tree_place(path: &str, is_layer: impl Fn(&str) -> bool, open: &BTreeSet<String>) -> (usize, usize, bool) {
    let over: Vec<usize> = path
        .match_indices('/')
        .map(|(at, _)| at)
        .filter(|&at| is_layer(&path[..at]))
        .collect();
    let words = over.last().map_or(0, |&at| at + 1);
    let shown = over.iter().all(|&at| open.contains(&path[..at]));
    (over.len(), words, shown)
}

/// `branches` opened (`open_them`) or closed in `open`.
pub fn set_open(open: &mut BTreeSet<String>, branches: impl IntoIterator<Item = String>, open_them: bool) {
    for branch in branches {
        if open_them {
            open.insert(branch);
        } else {
            open.remove(&branch);
        }
    }
}

/// A branch's arrow, a pressable control `name`: a filled triangle pointing at the name while
/// the branch is closed and down while it is open, in the secondary text and the text under the
/// pointer - a file tree's disclosure mark, in place of a "+", which beside New Layer's would read
/// as "add".
pub fn branch_arrow(ui: &mut Ui, name: &str, open: bool) -> Response {
    let label = if open { "Close the branch" } else { "Open the branch" };
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = Vec2::ZERO;
            let button = egui::Button::new("")
                .frame_when_inactive(false)
                .min_size(Vec2::new(BRANCH_SLOT, LIST_ROW));
            controls::button_as(ui, name, label, button)
        })
        .inner
        .on_hover_text(format!(
            "{label}: {} the layers beneath (Shift: every branch beneath too)",
            if open { "hide" } else { "show" }
        ));
    let centre = response.rect.center();
    let ink = if response.hovered() {
        palette::text()
    } else {
        palette::text_muted()
    };
    let points = if open {
        vec![
            centre + Vec2::new(-4.0, -2.0),
            centre + Vec2::new(4.0, -2.0),
            centre + Vec2::new(0.0, 3.0),
        ]
    } else {
        vec![
            centre + Vec2::new(-2.0, -4.0),
            centre + Vec2::new(3.0, 0.0),
            centre + Vec2::new(-2.0, 4.0),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(points, ink.to_egui(), Stroke::NONE));
    response
}

/// The slot a leaf keeps where a branch has its arrow, so the names line up.
pub fn leaf_slot(ui: &mut Ui) -> Rect {
    ui.allocate_exact_size(Vec2::new(BRANCH_SLOT, LIST_ROW), egui::Sense::hover())
        .0
}

/// What the guide lines of each row drawn need, from the depths of the rows in the order drawn (a
/// pre-order walk, closed branches' rows left out): for a row at depth d, d flags, the l-th saying
/// whether a row at depth l + 1 comes later under the same branch - so the line down column l
/// goes on past this row. The last flag is whether the row has a sibling after it: a "├" rather
/// than a "└".
pub fn guides(depths: &[usize]) -> Vec<Vec<bool>> {
    // pending[k]: a row at depth k lies below, with no shallower row between.
    let mut pending: Vec<bool> = Vec::new();
    let mut out = vec![Vec::new(); depths.len()];
    for (at, &depth) in depths.iter().enumerate().rev() {
        out[at] = (0..depth)
            .map(|level| pending.get(level + 1).copied().unwrap_or(false))
            .collect();
        pending.resize(depth + 1, false);
        pending[depth] = true;
    }
    out
}

/// The guide lines of one row, drawn in the indent beside `slot` (its arrow's or a leaf's slot)
/// over `row` (the row's height): down each column whose branch goes on past it, the elbow from
/// its parent's column to its own slot, and, under an open branch's arrow with rows beneath, the
/// start of its own column. A point wide on the pixel grid, in the disabled text's grey (#5f636b):
/// the border's (#3a3c42) was all but lost on the panel's ground at a glance, and the secondary
/// text's would vie with the names.
pub fn paint_guides(ui: &Ui, slot: Rect, row: Rangef, more: &[bool], branch: bool, children_shown: bool) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.0, palette::text_disabled().to_egui());
    let depth = more.len();
    let column = |level: usize| {
        painter.round_to_pixel_center(slot.center().x - (depth - level) as f32 * BRANCH_INDENT)
    };
    let middle = painter.round_to_pixel_center(slot.center().y);
    for (level, &goes_on) in more.iter().enumerate() {
        let x = column(level);
        if level + 1 == depth {
            // The elbow: down from the row above to the middle, on down when a sibling follows,
            // and across to this row's arrow (or, for a leaf, into its empty slot).
            let bottom = if goes_on { row.max } else { middle };
            painter.vline(x, Rangef::new(row.min, bottom), stroke);
            let end = if branch { slot.min.x + 2.0 } else { slot.center().x + 3.0 };
            painter.hline(Rangef::new(x, end), middle, stroke);
        } else if goes_on {
            painter.vline(x, row, stroke);
        }
    }
    if branch && children_shown {
        let x = painter.round_to_pixel_center(slot.center().x);
        painter.vline(x, Rangef::new(slot.center().y + 5.0, row.max), stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::{branches_open, guides, reveal_layer, tree_place};
    use std::collections::BTreeSet;

    #[test]
    fn a_rows_guides_say_which_columns_go_on_past_it() {
        // a, a/b, a/b/c, a/d, e: a/b/c is under a/b, the last of it, with a/d still to come
        // under a; a/d is a's last; e is a top layer with nothing beside it.
        let depths = [0, 1, 2, 1, 0];
        let none: Vec<bool> = Vec::new();
        assert_eq!(
            guides(&depths),
            [none.clone(), vec![true], vec![true, false], vec![false], none]
        );
        // A top layer after a branch cuts the branch's column off: b/c is b's last.
        assert_eq!(guides(&[0, 1, 0, 1]), [vec![], vec![false], vec![], vec![false]]);
        assert!(guides(&[]).is_empty());
    }

    #[test]
    fn a_row_is_drawn_when_every_branch_over_it_is_open_and_revealing_opens_them() {
        let mut open = BTreeSet::new();
        assert!(branches_open(&open, "a"));
        assert!(!branches_open(&open, "a/b/c"));
        reveal_layer(&mut open, "a/b/c");
        let opened: Vec<&str> = open.iter().map(String::as_str).collect();
        assert_eq!(opened, ["a", "a/b"], "the branches over it, not the layer itself");
        assert!(branches_open(&open, "a/b/c"));
    }

    #[test]
    fn a_layer_under_a_segment_that_is_no_layer_hangs_from_the_nearest_layer_over_it() {
        // Layers a and a/b/c; a/b is only a segment of a/b/c's name.
        let is_layer = |path: &str| path == "a" || path == "a/b/c";
        let mut open = BTreeSet::new();
        assert_eq!(tree_place("a", is_layer, &open), (0, 0, true));
        // One layer over it, its row reading "b/c", hidden while a is closed - and shown once a
        // alone is open: a/b has no arrow to open.
        assert_eq!(tree_place("a/b/c", is_layer, &open), (1, 2, false));
        open.insert(String::from("a"));
        assert_eq!(tree_place("a/b/c", is_layer, &open), (1, 2, true));
    }
}
