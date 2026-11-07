//! The live input level a recording shows: how loud the microphone is, on
//! a scale from 0 to 1 a pulsing button can use as it is.

/// The quietest level that still shows, in dBFS. Anything below reads 0.
const FLOOR_DBFS: f32 = -60.0;

/// How much of the gap to a quieter reading the meter closes per buffer.
/// Louder readings show at once; quieter ones ease in, so the meter falls
/// back gently between words instead of flickering.
const RELEASE: f32 = 0.25;

/// The root mean square of `samples`, 0 for none.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a buffer holds far fewer samples than f64's exact integers, and the RMS of f32 \
              samples fits f32"
)]
pub(crate) fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|sample| f64::from(*sample) * f64::from(*sample))
        .sum();
    (sum / samples.len() as f64).sqrt() as f32
}

/// `rms` on the meter's scale: [`FLOOR_DBFS`] and below is 0, full scale
/// is 1, linear in decibels between.
pub(crate) fn loudness(rms: f32) -> f32 {
    if !rms.is_finite() || rms <= 0.0 {
        return 0.0;
    }
    let dbfs = 20.0 * rms.log10();
    ((dbfs - FLOOR_DBFS) / -FLOOR_DBFS).clamp(0.0, 1.0)
}

/// The meter's reading, updated once per buffer.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Meter {
    level: f32,
}

impl Meter {
    /// Takes in one buffer of mono samples and returns the new reading.
    pub(crate) fn update(&mut self, samples: &[f32]) -> f32 {
        let now = loudness(rms(samples));
        self.level = if now >= self.level {
            now
        } else {
            self.level + (now - self.level) * RELEASE
        };
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::{Meter, loudness, rms};

    #[test]
    fn the_rms_of_a_square_wave_is_its_amplitude() {
        assert!((rms(&[0.5, -0.5, 0.5, -0.5]) - 0.5).abs() < 1e-6);
        assert!(rms(&[]).abs() < f32::EPSILON);
    }

    #[test]
    fn full_scale_reads_one_and_the_floor_reads_zero() {
        assert!((loudness(1.0) - 1.0).abs() < 1e-6);
        assert!(loudness(0.001).abs() < 1e-6, "-60 dBFS is the floor");
        assert!(loudness(0.000_1).abs() < f32::EPSILON);
        assert!(loudness(0.0).abs() < f32::EPSILON);
        assert!(loudness(f32::NAN).abs() < f32::EPSILON);
    }

    #[test]
    fn loudness_is_linear_in_decibels() {
        // -30 dBFS is halfway between the floor and full scale.
        assert!((loudness(10f32.powf(-1.5)) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn the_meter_rises_at_once_and_falls_back_gently() {
        let mut meter = Meter::default();
        let loud = meter.update(&[1.0, -1.0]);
        assert!((loud - 1.0).abs() < 1e-6);

        let after = meter.update(&[0.0, 0.0]);
        assert!(after > 0.5 && after < 1.0, "{after}");
        let later = meter.update(&[0.0, 0.0]);
        assert!(later < after);
    }
}
