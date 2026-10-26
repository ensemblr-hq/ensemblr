//! With the `serde` feature: the ids and the email address an app writes
//! to its log or its wire, each as its text (phase 16: Ensemblr's sync
//! events name Machines, Accounts and their addresses). Reading checks the
//! text as `parse` does.

use std::fmt::Display;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{AccountId, EmailAddress, MachineId};

fn read<'de, T, D>(deserializer: D) -> Result<T, D::Error>
where
    T: FromStr<Err: Display>,
    D: Deserializer<'de>,
{
    String::deserialize(deserializer)?
        .parse()
        .map_err(D::Error::custom)
}

macro_rules! as_text {
    ($($name:ident),*) => {$(
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                read(deserializer)
            }
        }
    )*};
}

as_text!(MachineId, AccountId);

impl Serialize for EmailAddress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for EmailAddress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use crate::{EmailAddress, MachineId};

    #[test]
    fn ids_and_addresses_are_written_as_their_text_and_checked_when_read() {
        let machine: MachineId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap();
        let text = serde_json::to_string(&machine).unwrap();
        assert_eq!(text, "\"0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e\"");
        assert_eq!(serde_json::from_str::<MachineId>(&text).unwrap(), machine);
        assert!(serde_json::from_str::<MachineId>("\"nope\"").is_err());

        let email = EmailAddress::parse("ada@example.com").unwrap();
        assert_eq!(
            serde_json::to_string(&email).unwrap(),
            "\"ada@example.com\""
        );
        assert_eq!(
            serde_json::from_str::<EmailAddress>("\"Ada@Example.com\"").unwrap(),
            email
        );
        assert!(serde_json::from_str::<EmailAddress>("\"ada\"").is_err());
    }
}
