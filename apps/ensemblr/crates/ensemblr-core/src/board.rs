//! The Board's order (ADR 0105: the daemon's, not the app's). A
//! Workspace's place in its column is a rank: a key that sorts as text, so
//! a card moves between two others by taking a key between theirs, and
//! nothing is renumbered. Two Machines moving cards at once never clash
//! (ADR 0113). Cards sort by `(rank, id)`; the empty rank, which every
//! Workspace starts with, sorts first, by id, so by creation.
//!
//! A rank is a base-62 fraction written without its `0.`: its digits are
//! `0-9A-Za-z`, which sort as ASCII does, and it never ends in `0`, so
//! there is always a key below any rank but the empty one.

/// The digits, in the order they sort.
const DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// A key that sorts after `before` and before `after`, as short as it can
/// be: base 62, `0-9A-Za-z`. `None` is the column's end on that side, and
/// both `None` an empty column. `before` sorts below `after`.
///
/// Nothing sorts below the empty rank, so an `after` that is empty, or
/// isn't above `before`, counts as `None`: the caller gives the card it
/// would go before a rank first. A key this function didn't make, with
/// other characters or a trailing `0`, still gets a key above it.
#[must_use]
pub fn rank_between(before: Option<&str>, after: Option<&str>) -> String {
    let before = before.unwrap_or_default();
    let after = after.filter(|after| !after.is_empty() && *after > before);
    if !is_rank(before) || after.is_some_and(|after| !is_rank(after)) {
        // Past every key that starts with `before`'s text, unless `after`
        // is one of those.
        let past = format!("{before}V");
        return match after {
            Some(after) if past.as_str() >= after => after
                .as_bytes()
                .get(before.len()..)
                .and_then(|rest| midpoint(b"", rest))
                .map_or(past, |rest| format!("{before}{rest}")),
            _ => past,
        };
    }
    midpoint(before.as_bytes(), after.map_or(&[][..], str::as_bytes))
        .unwrap_or_else(|| format!("{before}V"))
}

/// Whether `key` is one [`rank_between`] could have made, or empty.
fn is_rank(key: &str) -> bool {
    key.bytes().all(|byte| DIGITS.contains(&byte)) && !key.ends_with('0')
}

/// The digit's value.
fn value(digit: u8) -> Option<usize> {
    DIGITS.iter().position(|candidate| *candidate == digit)
}

/// The digit worth `value`.
fn digit(value: usize) -> Option<u8> {
    DIGITS.get(value).copied()
}

/// A key between `low` and `high` (empty: no upper end); `None` when they
/// aren't keys with `low < high`. The fractional-indexing midpoint: the
/// common prefix, then a digit half way, or one more digit when the two
/// are neighbours.
fn midpoint(low: &[u8], high: &[u8]) -> Option<String> {
    let mut key = Vec::new();
    let mut low = low;
    let mut high = high;
    let bounded = !high.is_empty();
    loop {
        let (first_high, rest_high) = match high.split_first() {
            Some((first, rest)) => (Some(*first), rest),
            None if bounded => return None,
            None => (None, high),
        };
        let digit_low = low.first().map_or(Some(0), |digit| value(*digit))?;
        let digit_high = first_high.map_or(Some(DIGITS.len()), value)?;
        if digit_low == digit_high {
            // Shared, `low` read as padded with zeros.
            key.extend(first_high);
            low = low.get(1..).unwrap_or_default();
            high = rest_high;
            continue;
        }
        if digit_low > digit_high {
            return None;
        }
        if digit_high - digit_low > 1 {
            key.push(digit((digit_low + digit_high).div_ceil(2))?);
        } else if !rest_high.is_empty() {
            // `high`'s first digit alone sorts between the two.
            key.extend(first_high);
        } else {
            // Neighbours: keep `low`'s digit, then go past what follows it.
            key.push(digit(digit_low)?);
            low = low.get(1..).unwrap_or_default();
            if low.is_empty() {
                key.push(digit(DIGITS.len() / 2)?);
            } else {
                key.extend(midpoint(low, &[])?.bytes());
            }
        }
        return String::from_utf8(key).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::rank_between;

    /// A fixed sequence of pseudo-random numbers, so the properties below
    /// see the same cases in every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % u64::try_from(sides).unwrap()).unwrap()
        }
    }

    fn between(before: Option<&str>, after: Option<&str>) -> String {
        let key = rank_between(before, after);
        assert!(
            before.is_none_or(|before| key.as_str() > before),
            "{key:?} isn't above {before:?}"
        );
        assert!(
            after.is_none_or(|after| key.as_str() < after),
            "{key:?} isn't below {after:?}"
        );
        assert!(!key.is_empty() && !key.ends_with('0'), "{key:?}");
        key
    }

    #[test]
    fn an_empty_column_takes_one_middle_digit() {
        assert_eq!(rank_between(None, None), "V");
        assert_eq!(rank_between(Some(""), None), "V");
    }

    #[test]
    fn a_key_falls_strictly_between_its_neighbours() {
        for (before, after) in [
            (None, Some("V")),
            (Some("V"), None),
            (Some("V"), Some("W")),
            (Some("V"), Some("V1")),
            (Some("1"), Some("2")),
            (Some("0V"), Some("1")),
            (Some("y"), Some("z")),
            (Some("z"), None),
            (Some("zzz"), None),
            (None, Some("01")),
            (Some("A"), Some("A01")),
            (Some(""), Some("1")),
        ] {
            between(before, after);
        }
    }

    #[test]
    fn keys_stay_short() {
        assert_eq!(rank_between(Some("V"), None), "l");
        assert_eq!(rank_between(None, Some("V")), "G");
        assert_eq!(rank_between(Some("A"), Some("C")), "B");
        assert!(rank_between(Some("V"), Some("W")).len() <= 2);
    }

    #[test]
    fn a_hundred_inserts_at_one_place_keep_order_and_stay_short() {
        for place in 0..3 {
            let mut keys = vec!["F".to_owned(), "V".to_owned()];
            for _ in 0..100 {
                let key = match place {
                    0 => between(None, Some(&keys[0])),
                    1 => between(Some(&keys[0]), Some(&keys[1])),
                    _ => between(Some(&keys[keys.len() - 1]), None),
                };
                keys.push(key);
                keys.sort();
            }
            keys.dedup();
            assert_eq!(keys.len(), 102, "a key came twice");
            // Halving the gap costs about one digit per six inserts.
            let longest = keys.iter().map(String::len).max().unwrap();
            assert!(longest <= 24, "keys grew to {longest} digits");
        }
    }

    #[test]
    fn random_inserts_never_give_a_key_already_there() {
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
        let mut keys: Vec<String> = Vec::new();
        for _ in 0..2_000 {
            let place = dice.roll(keys.len() + 1);
            let before = place.checked_sub(1).map(|index| keys[index].as_str());
            let after = keys.get(place).map(String::as_str);
            let key = between(before, after);
            keys.insert(place, key);
        }
        assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn an_after_that_cant_be_met_is_ignored() {
        assert_eq!(rank_between(None, Some("")), "V");
        assert!(rank_between(Some("k"), Some("k")).as_str() > "k");
        assert!(rank_between(Some("k"), Some("a")).as_str() > "k");
    }

    #[test]
    fn keys_it_didnt_make_still_get_a_key_above_them() {
        for before in ["a0", "a-b", "é", "z0", "\u{0}"] {
            let key = rank_between(Some(before), None);
            assert!(key.as_str() > before, "{key:?} for {before:?}");
            let key = rank_between(Some(before), Some("zzzz"));
            assert!(key.as_str() > before, "{key:?} for {before:?}");
        }
        let key = rank_between(Some("a-"), Some("a-1"));
        assert!(key.as_str() > "a-" && key.as_str() < "a-1", "{key:?}");
    }
}
