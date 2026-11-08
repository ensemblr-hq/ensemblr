//! The one type ramp both apps set: five roles on four sizes and three
//! weights. A view picks a role; the role sets the size and the line height
//! together, and the weight where the role has one of its own. Hierarchy
//! within a size comes from the ink, the muted foreground for secondary
//! text, never from a lighter weight or another small size.
//!
//! The sizes are in px because both looks set rem to 15. Code and paths
//! switch only the family: they take the size of the role they sit in.

use gpui::{FontWeight, Styled, px};

/// A role's size and line height, in px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// The text's size.
    pub size: f32,
    /// The distance from one line's baseline to the next.
    pub line: f32,
}

/// A Settings page's title, and the pages laid out as Settings: a clear
/// step over [`SECTION`]. Semibold.
pub const PAGE_TITLE: Step = Step {
    size: 24.,
    line: 32.,
};

/// Screen titles: an Automation's or a Project's name, a Settings section,
/// the welcome and about screens. Semibold.
pub const TITLE: Step = Step {
    size: 20.,
    line: 28.,
};

/// A Settings page's section headings: a step over its rows' labels and
/// under [`PAGE_TITLE`], so the page reads in groups. Semibold.
pub const SECTION: Step = Step {
    size: 16.,
    line: 24.,
};

/// Section and card headings, and a question's text. Semibold.
pub const HEADING: Step = Step {
    size: 15.,
    line: 22.,
};

/// What the agent answers and what the user wrote: text read at length.
pub const READING: Step = Step {
    size: 15.,
    line: 24.,
};

/// Rows, controls, navigation and a standalone status line. A row's title
/// is this at the medium weight.
pub const BODY: Step = Step {
    size: 13.,
    line: 20.,
};

/// Meta, notes and descriptions under a title, tool rows, timestamps,
/// pills and keycaps. A group's label is this at the medium weight.
pub const SMALL: Step = Step {
    size: 12.,
    line: 18.,
};

/// Every step, largest first.
pub const STEPS: [Step; 7] = [PAGE_TITLE, TITLE, SECTION, HEADING, READING, BODY, SMALL];

/// The weights the ramp uses: regular text, a row's title or a label, and
/// a heading or a title.
pub const WEIGHTS: [FontWeight; 3] = [FontWeight::NORMAL, FontWeight::MEDIUM, FontWeight::SEMIBOLD];

/// The ramp's roles on any element.
pub trait TypeRamp: Styled + Sized {
    /// Sets `step`'s size and line height.
    #[must_use]
    fn text_step(self, step: Step) -> Self {
        self.text_size(px(step.size)).line_height(px(step.line))
    }

    /// [`TITLE`], semibold.
    #[must_use]
    fn text_title(self) -> Self {
        self.text_step(TITLE).font_weight(FontWeight::SEMIBOLD)
    }

    /// [`HEADING`], semibold.
    #[must_use]
    fn text_heading(self) -> Self {
        self.text_step(HEADING).font_weight(FontWeight::SEMIBOLD)
    }

    /// [`PAGE_TITLE`], semibold.
    #[must_use]
    fn text_page_title(self) -> Self {
        self.text_step(PAGE_TITLE).font_weight(FontWeight::SEMIBOLD)
    }

    /// A Settings section's heading: [`SECTION`], semibold.
    #[must_use]
    fn text_section(self) -> Self {
        self.text_step(SECTION).font_weight(FontWeight::SEMIBOLD)
    }

    /// [`READING`].
    #[must_use]
    fn text_reading(self) -> Self {
        self.text_step(READING)
    }

    /// [`BODY`].
    #[must_use]
    fn text_body(self) -> Self {
        self.text_step(BODY)
    }

    /// [`SMALL`].
    #[must_use]
    fn text_small(self) -> Self {
        self.text_step(SMALL)
    }
}

impl<T: Styled> TypeRamp for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ramp_has_six_sizes_largest_first() {
        let mut sizes: Vec<f32> = STEPS.iter().map(|step| step.size).collect();
        assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1]));
        sizes.dedup();
        assert_eq!(sizes, [24., 20., 16., 15., 13., 12.]);
    }

    #[test]
    fn every_line_is_on_the_two_pixel_grid_and_at_least_one_and_a_third() {
        for step in STEPS {
            assert!(step.line.rem_euclid(2.) == 0., "{step:?}");
            assert!(step.line >= step.size * 4. / 3., "{step:?}");
        }
    }

    #[test]
    fn nothing_is_smaller_than_twelve_pixels() {
        assert!(STEPS.iter().all(|step| step.size >= 12.));
    }
}
