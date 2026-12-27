//! WCAG 2's contrast ratio, for the tests that check the app's own colours.

/// A colour as a test holds it.
pub(crate) trait Srgb {
    /// Returns its sRGB channels, red, green and blue, each from 0 to 1.
    fn srgb(self) -> [f64; 3];
}

impl Srgb for u32 {
    /// Returns the channels of `self`, written `0x00RRGGBB`.
    fn srgb(self) -> [f64; 3] {
        let [_, red, green, blue] = self.to_be_bytes();
        [red, green, blue].srgb()
    }
}

impl Srgb for [u8; 3] {
    /// Returns the channels of `self`, red, green and blue bytes.
    fn srgb(self) -> [f64; 3] {
        self.map(|channel| f64::from(channel) / 255.)
    }
}

impl Srgb for gpui::Hsla {
    /// Returns the channels of `self`, its alpha left out.
    fn srgb(self) -> [f64; 3] {
        let rgb = self.to_rgb();
        [rgb.r, rgb.g, rgb.b].map(f64::from)
    }
}

/// Returns the contrast ratio between `one` and `other`, at least 1.
pub(crate) fn contrast<C: Srgb>(one: C, other: C) -> f64 {
    let luminance = |color: C| {
        let [red, green, blue] = color.srgb().map(|value| {
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}
