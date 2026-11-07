//! Where a control is on screen, by name, for the snapshot scenes: a scene
//! finds the button, row or tab that opens a surface, and clicks it the way
//! a person would. Outside `test-support` builds [`Probe::probe`] does
//! nothing and costs nothing.

use gpui::{ParentElement, SharedString};

/// Marks an element so a snapshot scene can find it by name.
pub trait Probe: ParentElement + Sized {
    /// Records this element's bounds under `name` as it is laid out, for
    /// [`bounds`]; a no-op unless `test-support` is on.
    #[must_use]
    fn probe(self, name: impl Into<SharedString>) -> Self {
        #[cfg(feature = "test-support")]
        {
            use gpui::Styled as _;
            let name = name.into();
            // Pinned to the padding box: with no inset an absolute child
            // starts inside the element's padding, off by that much.
            self.child(
                gpui::canvas(move |bounds, _, _| record(name, bounds), |_, (), _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
        }
        #[cfg(not(feature = "test-support"))]
        {
            let _unused = name;
            self
        }
    }
}

impl<T: ParentElement> Probe for T {}

#[cfg(feature = "test-support")]
pub use recorded::{bounds, clear, names};

#[cfg(feature = "test-support")]
mod recorded {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use gpui::{Bounds, Pixels, SharedString};

    thread_local! {
        /// Every probed element's bounds, as last laid out.
        static PLACES: RefCell<BTreeMap<SharedString, Bounds<Pixels>>> =
            const { RefCell::new(BTreeMap::new()) };
    }

    pub(super) fn record(name: SharedString, bounds: Bounds<Pixels>) {
        PLACES.with_borrow_mut(|places| places.insert(name, bounds));
    }

    /// Where the element probed as `name` was last laid out, in window
    /// pixels.
    #[must_use]
    pub fn bounds(name: &str) -> Option<Bounds<Pixels>> {
        PLACES.with_borrow(|places| places.get(name).copied())
    }

    /// Every name probed so far, for a scene that misses one to list.
    #[must_use]
    pub fn names() -> Vec<SharedString> {
        PLACES.with_borrow(|places| places.keys().cloned().collect())
    }

    /// Forgets every place, before a scene builds its window.
    pub fn clear() {
        PLACES.with_borrow_mut(BTreeMap::clear);
    }
}

#[cfg(feature = "test-support")]
use recorded::record;

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use gpui::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, Window, div, px,
    };
    use gpui_component::Root;

    use super::{Probe as _, bounds, clear};

    struct Probed;

    impl Render for Probed {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            div()
                .p(px(10.))
                .child(div().w(px(40.)).h(px(20.)).probe("button"))
                .child(div().w(px(40.)).h(px(20.)).p(px(6.)).probe("padded"))
        }
    }

    #[gpui::test]
    fn a_probed_element_is_found_where_it_was_laid_out(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        clear();
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Probed);
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        let found = bounds("button").unwrap();
        assert_eq!(found.origin.x, px(10.));
        assert_eq!(found.size.width, px(40.));
        // A padded element is found at its own edges, not its content's.
        let padded = bounds("padded").unwrap();
        assert_eq!(padded.origin.x, px(10.));
        assert_eq!(padded.origin.y, px(30.));
        assert_eq!(padded.size.width, px(40.));
        clear();
        assert!(bounds("button").is_none());
    }
}
