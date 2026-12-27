//! A [`BlobHash`] in an app's own JSON (phase 16): its 64 hex characters.
//! Concierge's codec spells its own blob references.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::BlobHash;

impl Serialize for BlobHash {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for BlobHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(|_| D::Error::custom("not a blob hash: 64 lowercase hex characters"))
    }
}

#[cfg(test)]
mod tests {
    use crate::BlobHash;

    #[test]
    fn a_hash_that_isnt_hex_is_refused() {
        assert!(serde_json::from_str::<BlobHash>("\"nope\"").is_err());
        let upper = BlobHash::of(b"x").to_string().to_uppercase();
        assert!(serde_json::from_str::<BlobHash>(&format!("\"{upper}\"")).is_err());
    }
}
