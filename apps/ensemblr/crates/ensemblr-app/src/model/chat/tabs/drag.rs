//! Chat tab drag destinations in the displayed delegation trees.

use std::ops::Range;

use ensemblr_core::SessionId;

#[cfg(test)]
mod tests;

/// A move and the measured tab edge that marks it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Landing {
    /// The Session this move inserts before, or none for last in scope.
    pub(crate) before: Option<SessionId>,
    /// The edge's window x coordinate.
    pub(crate) x: f32,
    /// Whether the bar sits just inside a trailing edge.
    pub(crate) trailing: bool,
}

/// The starts and full extents of `dragged`'s sibling blocks in the preorder `tree`.
fn siblings(tree: &[(SessionId, u8)], dragged: SessionId) -> Option<Vec<Range<usize>>> {
    let source = tree.iter().position(|(session, _)| *session == dragged)?;
    let (prefix, rest) = tree.split_at_checked(source)?;
    let &(_, depth) = rest.first()?;
    let first = prefix
        .iter()
        .rposition(|(_, level)| *level < depth)
        .map_or(0, |parent| parent + 1);
    let end = tree
        .get(first..)?
        .iter()
        .position(|(_, level)| *level < depth)
        .map_or(tree.len(), |offset| first + offset);
    let starts: Vec<_> = tree
        .get(first..end)?
        .iter()
        .enumerate()
        .filter_map(|(offset, (_, level))| (*level == depth).then_some(first + offset))
        .chain(std::iter::once(end))
        .collect();
    Some(
        starts
            .array_windows()
            .map(|&[start, end]| start..end)
            .collect(),
    )
}

/// The gap at `x` among `spans`, indexed in the full sibling order.
/// If hidden siblings separate two visible blocks, their distinct gap
/// edges compete by distance. A tie picks the gap before the next block.
fn gap_at(spans: &[Option<Range<f32>>], x: f32) -> Option<usize> {
    let mut previous = None;
    for (index, span) in spans.iter().enumerate() {
        let Some(span) = span else { continue };
        if x < span.start {
            return Some(previous.map_or(0, |(gap, edge)| {
                if x - edge < span.start - x {
                    gap
                } else {
                    index
                }
            }));
        }
        if x <= span.end {
            let after = x - span.start >= span.end - x;
            return Some(index + usize::from(after));
        }
        previous = Some((index + 1, span.end));
    }
    previous.map(|_| spans.len())
}

/// The line's edge at `gap` in the `spans`, with whether it is a trailing edge.
/// If overflow hides the first or last sibling, use the outermost visible edge.
fn edge_at(spans: &[Option<Range<f32>>], gap: usize) -> Option<(f32, bool)> {
    if gap == 0 {
        return spans
            .iter()
            .flatten()
            .next()
            .map(|span| (span.start, false));
    }
    if gap == spans.len() {
        return spans
            .iter()
            .flatten()
            .next_back()
            .map(|span| (span.end, true));
    }
    spans
        .get(gap)
        .and_then(Option::as_ref)
        .map(|span| (span.start, false))
        .or_else(|| spans.get(gap - 1)?.as_ref().map(|span| (span.end, true)))
}

/// The move `dragged` would make at window coordinate `x` in `tree`.
/// `span` gives each visible tab's measured bounds. Hidden tabs still count
/// when choosing the insertion Session and testing whether the move changes its order.
pub(crate) fn landing(
    tree: &[(SessionId, u8)],
    dragged: SessionId,
    x: f32,
    span: impl Fn(SessionId) -> Option<Range<f32>>,
) -> Option<Landing> {
    let blocks = siblings(tree, dragged)?;
    let source = blocks.iter().position(|block| {
        tree.get(block.start)
            .is_some_and(|(tab, _)| *tab == dragged)
    })?;
    let spans: Vec<_> = blocks
        .iter()
        .map(|block| {
            let mut shown = tree
                .get(block.clone())?
                .iter()
                .filter_map(|(tab, _)| span(*tab));
            let first = shown.next()?;
            let end = shown.next_back().map_or(first.end, |last| last.end);
            Some(first.start..end)
        })
        .collect();
    let gap = gap_at(&spans, x)?;
    if gap == source || gap == source + 1 {
        return None;
    }
    let (x, trailing) = edge_at(&spans, gap)?;
    let before = blocks
        .get(gap)
        .and_then(|block| tree.get(block.start))
        .map(|&(tab, _)| tab);
    Some(Landing {
        before,
        x,
        trailing,
    })
}
