//! `SplitMix64`, the fake's one source of chance. It is a handful of lines
//! whose stream never changes, so a seed plays a session the same way on
//! every machine and in every release; a library's seeded stream isn't
//! promised to stay put.

/// What each step adds to the state: 2^64 over the golden ratio.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// A `SplitMix64` stream.
#[derive(Debug, Clone)]
pub(crate) struct Rng {
    state: u64,
}

impl Rng {
    /// The stream seeded with `seed`.
    pub(crate) const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// The next number.
    pub(crate) const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n`, or 0 when `n` is 0 (multiply and shift, so
    /// every value is as likely as the next to within 2^-64).
    pub(crate) fn below(&mut self, n: u64) -> u64 {
        let wide = (u128::from(self.next_u64()) * u128::from(n)) >> 64;
        u64::try_from(wide).unwrap_or_default()
    }

    /// A number in `least..=most`; `least` when `most` is below it.
    pub(crate) fn between(&mut self, least: u64, most: u64) -> u64 {
        least + self.below(most.saturating_sub(least).saturating_add(1))
    }

    /// An index into something `len` long.
    pub(crate) fn index(&mut self, len: usize) -> usize {
        let len = u64::try_from(len).unwrap_or(u64::MAX);
        usize::try_from(self.below(len)).unwrap_or_default()
    }
}

/// The seed of the session that starts `ordinal`th (from 0), from the
/// config's `seed`: neighbouring sessions get unrelated streams.
pub(crate) const fn session_seed(seed: u64, ordinal: u64) -> u64 {
    Rng::new(seed ^ ordinal.wrapping_mul(GOLDEN)).next_u64()
}

#[cfg(test)]
mod tests {
    use super::{Rng, session_seed};

    #[test]
    fn seed_one_plays_splitmix64s_published_stream() {
        let mut rng = Rng::new(1);

        let first: Vec<u64> = (0..5).map(|_| rng.next_u64()).collect();

        assert_eq!(
            first,
            [
                0x910A_2DEC_8902_5CC1,
                0xBEEB_8DA1_658E_EC67,
                0xF893_A2EE_FB32_555E,
                0x71C1_8690_EE42_C90B,
                0x71BB_54D8_D101_B5B9,
            ]
        );
    }

    #[test]
    fn draws_stay_in_their_range() {
        let mut rng = Rng::new(7);

        for _ in 0..1000 {
            assert!(rng.below(3) < 3);
            assert!((8..=16).contains(&rng.between(8, 16)));
            assert!(rng.index(5) < 5);
        }
        assert_eq!(rng.below(0), 0);
        assert_eq!(rng.between(4, 2), 4);
    }

    #[test]
    fn each_session_gets_its_own_seed() {
        assert_eq!(session_seed(1, 0), Rng::new(1).next_u64());
        assert_ne!(session_seed(1, 0), session_seed(1, 1));
        assert_ne!(session_seed(1, 1), session_seed(2, 1));
    }
}
