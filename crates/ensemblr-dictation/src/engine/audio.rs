//! Turning what the microphone sends into what Whisper reads: 32-bit float
//! samples, one channel, 16 kHz.

/// The sample rate Whisper reads.
pub(crate) const WHISPER_RATE: u32 = 16_000;

/// Below this, in dBFS, a window counts as silence. A quiet room through a
/// laptop microphone sits around -60 dBFS; speech across a desk well above
/// -40.
const SILENCE_DBFS: f32 = -50.0;

/// The window [`is_silent`] measures loudness over.
const SILENCE_WINDOW_MS: u32 = 30;

/// Appends the mono mix of `bytes`, interleaved little-endian 32-bit floats
/// in `channels` channels, to `out`. A trailing partial frame is dropped;
/// `PipeWire` never splits one.
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(dead_code, reason = "Linux only; its tests run everywhere")
)]
pub(crate) fn append_mono(bytes: &[u8], channels: usize, out: &mut Vec<f32>) {
    let channels = channels.max(1);
    let frame_bytes = channels * size_of::<f32>();
    out.reserve(bytes.len() / frame_bytes);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a channel count is far below f32's exact integers"
    )]
    let scale = 1.0 / channels as f32;
    for frame in bytes.chunks_exact(frame_bytes) {
        let sum: f32 = frame
            .as_chunks::<4>()
            .0
            .iter()
            .map(|sample| f32::from_le_bytes(*sample))
            .map(|sample| if sample.is_finite() { sample } else { 0.0 })
            .sum();
        out.push(sum * scale);
    }
}

/// Keeps a failed capture's first `reason` and marks it full: nothing more
/// is kept once capture failed.
pub(crate) fn note_failure(failed: &mut Option<String>, full: &mut bool, reason: String) {
    failed.get_or_insert(reason);
    *full = true;
}

/// Appends the mono mix of `interleaved`, in `channels` channels, to `out`,
/// as Core Audio hands samples over. A trailing partial frame is dropped.
#[cfg_attr(not(target_os = "macos"), expect(dead_code, reason = "macOS only"))]
pub(crate) fn append_mono_samples(interleaved: &[f32], channels: usize, out: &mut Vec<f32>) {
    let channels = channels.max(1);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a channel count is far below f32's exact integers"
    )]
    let scale = 1.0 / channels as f32;
    out.extend(interleaved.chunks_exact(channels).map(|frame| {
        frame
            .iter()
            .map(|sample| if sample.is_finite() { *sample } else { 0.0 })
            .sum::<f32>()
            * scale
    }));
}

/// `samples` at `from` Hz, resampled to `to` Hz.
///
/// Downsampling averages the input each output sample covers, a box filter
/// that keeps most of what lies above the new Nyquist rate out; upsampling
/// interpolates linearly. Good enough for speech recognition, and
/// `PipeWire` normally delivers 16 kHz already, which passes through.
pub(crate) fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || to == 0 || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = f64::from(from) / f64::from(to);
    let len = output_len(samples.len(), from, to);
    let last = samples.len() - 1;
    (0..len)
        .map(|index| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "five minutes of audio is far below f64's exact integers"
            )]
            let start = index as f64 * ratio;
            if ratio > 1.0 {
                average(samples, start, start + ratio)
            } else {
                interpolate(samples, start, last)
            }
        })
        .collect()
}

/// How many samples `len` samples at `from` Hz come to at `to` Hz.
fn output_len(len: usize, from: u32, to: u32) -> usize {
    let len = u64::try_from(len).unwrap_or(u64::MAX);
    let scaled = len.saturating_mul(u64::from(to)) / u64::from(from);
    usize::try_from(scaled).unwrap_or(usize::MAX)
}

/// The mean of `samples` over `[start, end)`, in sample positions.
fn average(samples: &[f32], start: f64, end: f64) -> f32 {
    let first = index_at(start).min(samples.len() - 1);
    let last = index_at(end.ceil()).clamp(first + 1, samples.len());
    let Some(window) = samples.get(first..last) else {
        return 0.0;
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a resampling window holds a handful of samples"
    )]
    let count = window.len() as f32;
    window.iter().sum::<f32>() / count
}

/// The value between the samples around `position`.
fn interpolate(samples: &[f32], position: f64, last: usize) -> f32 {
    let index = index_at(position).min(last);
    let next = (index + 1).min(last);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a fraction between 0 and 1 fits f32"
    )]
    let fraction = position.fract() as f32;
    let at = |position: usize| samples.get(position).copied().unwrap_or_default();
    let low = at(index);
    low + (at(next) - low) * fraction
}

/// The sample index at or below `position`, which is never negative.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "positions are non-negative and within the slice"
)]
fn index_at(position: f64) -> usize {
    position.floor().max(0.0) as usize
}

/// Whether nothing in `samples`, at `rate` Hz, is louder than silence: no
/// window of [`SILENCE_WINDOW_MS`] reaches [`SILENCE_DBFS`].
pub(crate) fn is_silent(samples: &[f32], rate: u32) -> bool {
    let window = usize::try_from(rate * SILENCE_WINDOW_MS / 1000)
        .unwrap_or(1)
        .max(1);
    let threshold = 10f32.powf(SILENCE_DBFS / 20.0);
    samples
        .chunks(window)
        .all(|chunk| super::level::rms(chunk) < threshold)
}

#[cfg(test)]
mod tests {
    use super::{WHISPER_RATE, append_mono, is_silent, resample};

    fn bytes(samples: &[f32]) -> Vec<u8> {
        samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect()
    }

    #[test]
    fn mono_audio_passes_through_unchanged() {
        let mut out = Vec::new();
        append_mono(&bytes(&[0.5, -0.25, 1.0]), 1, &mut out);
        assert_eq!(out, [0.5, -0.25, 1.0]);
    }

    #[test]
    fn stereo_is_mixed_down_to_the_mean_of_its_channels() {
        let mut out = vec![0.125];
        append_mono(&bytes(&[1.0, 0.0, -0.5, -0.5]), 2, &mut out);
        assert_eq!(out, [0.125, 0.5, -0.5]);
    }

    #[test]
    fn a_partial_frame_and_non_finite_samples_are_dropped() {
        let mut out = Vec::new();
        let mut input = bytes(&[f32::NAN, 0.5]);
        input.extend_from_slice(&[0, 0]);
        append_mono(&input, 2, &mut out);
        assert_eq!(out, [0.25]);
    }

    #[test]
    fn audio_already_at_the_target_rate_is_not_touched() {
        let samples = [0.1, 0.2, 0.3];
        assert_eq!(resample(&samples, WHISPER_RATE, WHISPER_RATE), samples);
    }

    #[test]
    fn downsampling_by_three_averages_each_group() {
        let samples = [0.0, 0.3, 0.6, 1.0, 1.0, 1.0];
        let out = resample(&samples, 48_000, 16_000);
        assert_eq!(out.len(), 2);
        assert!((out[0] - 0.3).abs() < 1e-6, "{out:?}");
        assert!((out[1] - 1.0).abs() < 1e-6, "{out:?}");
    }

    #[test]
    fn downsampling_44_1_khz_keeps_the_duration() {
        let samples = vec![0.5; 44_100];
        let out = resample(&samples, 44_100, WHISPER_RATE);
        assert_eq!(out.len(), 16_000);
        assert!(out.iter().all(|sample| (sample - 0.5).abs() < 1e-6));
    }

    #[test]
    fn upsampling_interpolates_between_samples() {
        let out = resample(&[0.0, 1.0], 8_000, WHISPER_RATE);
        assert_eq!(out.len(), 4);
        assert!((out[1] - 0.5).abs() < 1e-6, "{out:?}");
        assert!((out[3] - 1.0).abs() < 1e-6, "the end holds the last sample");
    }

    #[test]
    fn a_tone_survives_downsampling_with_its_loudness() {
        // A 440 Hz sine at 48 kHz keeps its RMS through a 3:1 box filter.
        let samples: Vec<f32> = (0..48_000_u16)
            .map(|index| (f32::from(index) * 440.0 * std::f32::consts::TAU / 48_000.0).sin())
            .collect();
        let out = resample(&samples, 48_000, WHISPER_RATE);
        let rms = super::super::level::rms(&out);
        assert!(
            (rms - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.02,
            "{rms}"
        );
    }

    #[test]
    fn nothing_but_a_quiet_room_is_silence() {
        let room: Vec<f32> = (0..16_000)
            .map(|index| if index % 2 == 0 { 0.001 } else { -0.001 })
            .collect();
        assert!(is_silent(&room, WHISPER_RATE));
        assert!(is_silent(&[], WHISPER_RATE));
    }

    #[test]
    fn one_loud_moment_is_not_silence() {
        let mut audio = vec![0.0; 16_000];
        for sample in &mut audio[8_000..8_480] {
            *sample = 0.2;
        }
        assert!(!is_silent(&audio, WHISPER_RATE));
    }
}
