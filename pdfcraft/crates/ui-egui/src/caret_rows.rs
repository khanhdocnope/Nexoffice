//! Which laid-out row a caret belongs to at a soft wrap, for the text hosts.
//!
//! At the char offset where a soft wrap falls, two rows touch: the one it ends and the one it starts. The editor
//! names the side with a [`CaretAffinity`]; the hosts keep their rows as char ranges and ask here.

use std::ops::Range;

use craft::text::ui::editor::CaretAffinity;

/// The row of `rows` that holds a caret at `offset` with `affinity`: the row starting at a wrap for `Downstream`,
/// the row ending at it for `Upstream`. The last row when `offset` is past them all.
pub(crate) fn affine_row(rows: &[Range<usize>], offset: usize, affinity: CaretAffinity) -> usize {
    let last = rows.len().saturating_sub(1);
    match affinity {
        CaretAffinity::Upstream => rows.iter().position(|r| offset <= r.end).unwrap_or(last),
        _ => rows.iter().rposition(|r| r.start <= offset).unwrap_or(0),
    }
}

/// The affinity a caret has after it moved to the start (`end` false) or the end of a row: at the end of a row that
/// a soft wrap closes it stays on that row (`Upstream`), anywhere else it is `Downstream`.
pub(crate) fn edge_affinity(rows: &[Range<usize>], at: usize, end: bool) -> CaretAffinity {
    if end && rows.iter().any(|r| r.start == at && r.start > 0) && rows.iter().any(|r| r.end == at && r.start < at) {
        CaretAffinity::Upstream
    } else {
        CaretAffinity::Downstream
    }
}
