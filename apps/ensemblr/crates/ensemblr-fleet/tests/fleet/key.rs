//! A Machine's secret.

use ensemblr_core::fleet::MachineKey;
use ensemblr_fleet::{FleetError, MachineSecret};

use crate::common::secret;

fn key(hex: &str) -> MachineKey {
    MachineKey::from_hex(hex).expect("hex")
}

#[test]
fn the_public_key_is_the_x25519_one_of_rfc_7748() {
    // RFC 7748 section 6.1, Alice's pair.
    let alice = key("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
    let secret = MachineSecret::from_bytes(&alice.0).expect("a secret");
    assert_eq!(
        secret.public(),
        key("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a")
    );
}

#[test]
fn a_secret_reads_back_from_its_bytes_and_two_made_secrets_differ() {
    let (a, b) = (secret(), secret());
    assert_ne!(a.public(), b.public());
    let again = MachineSecret::from_bytes(&a.to_bytes()).expect("a secret");
    assert_eq!(again.public(), a.public());
}

#[test]
fn a_secret_of_another_length_is_refused() {
    for len in [0, 31, 33, 64] {
        let result = MachineSecret::from_bytes(&vec![1_u8; len]);
        assert!(matches!(result, Err(FleetError::BadKey(n)) if n == len));
    }
}

#[test]
fn debug_prints_none_of_the_secret() {
    let secret = secret();
    let shown = format!("{secret:?}");
    let hex = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(String::new(), |out, b| out + &format!("{b:02x}"))
    };
    assert!(!shown.contains(&hex(&secret.to_bytes())));
    assert!(!shown.contains(&hex(&secret.public().0[..4])));
    assert!(!shown.contains(&format!("{:?}", &secret.to_bytes()[..4])));
}
