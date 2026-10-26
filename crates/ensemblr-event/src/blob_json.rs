//! Blobs in an app's own JSON (phase 16): a [`BlobHash`] as its 64 hex
//! characters, a [`BlobRef`] as `{"hash", "size", "seal"}` and a
//! [`BlobSeal`] as `{"name", "key"}`, its key in hex too. Ensemblr's events
//! name their blobs this way; Concierge's codec spells its own and is
//! unchanged.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{BlobHash, BlobRef, BlobSeal};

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

/// [`BlobSeal`] as it is written.
#[derive(Serialize, Deserialize)]
struct Seal {
    name: BlobHash,
    /// The key, spelled as a hash is: the same 32 bytes in hex.
    key: BlobHash,
}

/// [`BlobRef`] as it is written.
#[derive(Serialize, Deserialize)]
struct Ref {
    hash: BlobHash,
    size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seal: Option<Seal>,
}

impl Serialize for BlobRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Ref {
            hash: self.hash,
            size: self.size,
            seal: self.seal.map(|seal| Seal {
                name: seal.name,
                key: BlobHash::from_bytes(seal.key),
            }),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for BlobRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let read = Ref::deserialize(deserializer)?;
        Ok(Self {
            hash: read.hash,
            size: read.size,
            seal: read.seal.map(|seal| BlobSeal {
                name: seal.name,
                key: *seal.key.as_bytes(),
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{BlobHash, BlobRef, BlobSeal};

    #[test]
    fn a_blob_ref_round_trips_through_its_json() {
        let sealed = BlobRef {
            hash: BlobHash::of(b"plain"),
            size: 5,
            seal: Some(BlobSeal {
                name: BlobHash::of(b"cipher"),
                key: [7; 32],
            }),
        };
        let text = serde_json::to_string(&sealed).unwrap();
        assert!(text.contains(&format!("\"hash\":\"{}\"", BlobHash::of(b"plain"))));
        assert_eq!(serde_json::from_str::<BlobRef>(&text).unwrap(), sealed);

        let bare = BlobRef {
            seal: None,
            ..sealed
        };
        let text = serde_json::to_string(&bare).unwrap();
        assert!(!text.contains("seal"));
        assert_eq!(serde_json::from_str::<BlobRef>(&text).unwrap(), bare);
    }

    #[test]
    fn a_hash_that_isnt_hex_is_refused() {
        assert!(serde_json::from_str::<BlobHash>("\"nope\"").is_err());
        let upper = BlobHash::of(b"x").to_string().to_uppercase();
        assert!(serde_json::from_str::<BlobHash>(&format!("\"{upper}\"")).is_err());
    }
}
