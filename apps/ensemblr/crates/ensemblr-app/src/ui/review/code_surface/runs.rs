//! One drawn line's styles, from three sources laid over each other
//! (plan §3.2): the syntax colours, the changed words' backgrounds and the
//! hidden characters' dim marks. `StyledText` takes runs in order and
//! apart, so they are cut at every edge and combined, later over earlier.

use std::ops::Range;

use gpui::HighlightStyle;

/// The ranges of `layers`, each sorted and apart within its layer, cut
/// into runs sorted and apart, each with its layers' styles combined; a
/// range past `len` is cut there.
pub(crate) fn merge(
    len: usize,
    layers: &[&[(Range<usize>, HighlightStyle)]],
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut edges: Vec<usize> = layers
        .iter()
        .flat_map(|layer| layer.iter())
        .flat_map(|(range, _)| [range.start.min(len), range.end.min(len)])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::with_capacity(edges.len());
    for pair in edges.windows(2) {
        let &[start, end] = pair else {
            continue;
        };
        let mut style: Option<HighlightStyle> = None;
        for layer in layers {
            let at = layer.partition_point(|(range, _)| range.end <= start);
            if let Some((range, over)) = layer.get(at)
                && range.start <= start
                && range.end >= end
            {
                style = Some(style.map_or(*over, |under| under.highlight(*over)));
            }
        }
        if let Some(style) = style {
            match runs.last_mut() {
                Some((last, before)) if *before == style && last.end == start => last.end = end,
                _ => runs.push((start..end, style)),
            }
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use gpui::{HighlightStyle, hsla};

    use super::merge;

    fn colour(hue: f32) -> HighlightStyle {
        HighlightStyle {
            color: Some(hsla(hue, 0.5, 0.5, 1.)),
            ..HighlightStyle::default()
        }
    }

    fn background(hue: f32) -> HighlightStyle {
        HighlightStyle {
            background_color: Some(hsla(hue, 0.5, 0.5, 1.)),
            ..HighlightStyle::default()
        }
    }

    #[test]
    fn overlapping_layers_cut_into_runs_that_combine() {
        let syntax = [(0..4, colour(0.1)), (4..8, colour(0.2))];
        let words = [(2..6, background(0.3))];
        let runs = merge(10, &[&syntax, &words]);
        let ranges: Vec<_> = runs.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(ranges, [0..2, 2..4, 4..6, 6..8]);
        assert_eq!(runs[1].1.color, colour(0.1).color);
        assert_eq!(runs[1].1.background_color, background(0.3).background_color);
        assert_eq!(runs[3].1.background_color, None);
    }

    #[test]
    fn a_range_past_the_line_is_cut_and_equal_runs_join() {
        let syntax = [
            (0..3, colour(0.1)),
            (3..6, colour(0.1)),
            (8..40, colour(0.4)),
        ];
        let runs = merge(10, &[&syntax]);
        let ranges: Vec<_> = runs.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(ranges, [0..6, 8..10]);
    }
}
