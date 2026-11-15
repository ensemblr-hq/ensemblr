//! A Machine's static X25519 secret.

use std::fmt;

use ensemblr_core::fleet::MachineKey;
use snow::params::DHChoice;
use snow::resolvers::{CryptoResolver, DefaultResolver};
use zeroize::{Zeroize, Zeroizing};

use crate::error::FleetError;
use crate::handshake::params;

/// A Machine's static X25519 secret. Zeroed on drop; `Debug` prints nothing
/// of it.
pub struct MachineSecret {
    secret: Zeroizing<[u8; 32]>,
    public: MachineKey,
}

impl MachineSecret {
    /// A new secret from snow's resolver's random number generator.
    ///
    /// # Errors
    ///
    /// When the generator or X25519 can't be set up.
    pub fn generate() -> Result<Self, FleetError> {
        let mut pair = snow::Builder::new(params()?).generate_keypair()?;
        let made = Self::from_bytes(&pair.private);
        pair.private.zeroize();
        made
    }

    /// A secret read back from the keyring.
    ///
    /// # Errors
    ///
    /// [`FleetError::BadKey`] when `bytes` isn't 32 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, FleetError> {
        let mut secret = Zeroizing::new([0_u8; 32]);
        if bytes.len() != secret.len() {
            return Err(FleetError::BadKey(bytes.len()));
        }
        secret.copy_from_slice(bytes);
        let public = derive_public(&secret)?;
        Ok(Self { secret, public })
    }

    /// The secret's bytes, for the keyring.
    #[must_use]
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.secret.to_vec())
    }

    /// The public key: this Machine's identity in a Fleet.
    #[must_use]
    pub const fn public(&self) -> MachineKey {
        self.public
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.secret[..]
    }
}

fn derive_public(secret: &[u8; 32]) -> Result<MachineKey, FleetError> {
    let mut dh = DefaultResolver
        .resolve_dh(&DHChoice::Curve25519)
        .ok_or_else(|| FleetError::Noise("X25519 is not available".to_owned()))?;
    dh.set(secret);
    let mut public = [0_u8; 32];
    public.copy_from_slice(dh.pubkey());
    Ok(MachineKey(public))
}

impl fmt::Debug for MachineSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MachineSecret(..)")
    }
}
