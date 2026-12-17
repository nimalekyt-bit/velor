use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SignatureError {
    #[error("invalid hex encoding: {0}")]
    Hex(#[from] hex::FromHexError),
    #[error("invalid ed25519 public key")]
    InvalidKey,
    #[error("invalid signature length")]
    InvalidSignatureLength,
    #[error("signature verification failed")]
    VerificationFailed,
}

pub fn verify_manifest_signature(
    manifest_bytes: &[u8],
    signature_hex: &str,
    public_key_hex: &str,
) -> Result<(), SignatureError> {
    let pk_bytes = hex::decode(public_key_hex.trim())?;
    let pk_array: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| SignatureError::InvalidKey)?;
    let verifying_key =
        VerifyingKey::from_bytes(&pk_array).map_err(|_| SignatureError::InvalidKey)?;

    let sig_bytes = hex::decode(signature_hex.trim())?;
    let sig_array: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| SignatureError::InvalidSignatureLength)?;
    let signature = Signature::from_bytes(&sig_array);

    verifying_key
        .verify(manifest_bytes, &signature)
        .map_err(|_| SignatureError::VerificationFailed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn valid_and_tampered_manifest_signatures() {
        let signing = SigningKey::from_bytes(&[7_u8; 32]);
        let verifying = signing.verifying_key();
        let payload = br#"{"version":"0.2.0"}"#;
        let sig = signing.sign(payload);

        let pk_hex = hex::encode(verifying.to_bytes());
        let sig_hex = hex::encode(sig.to_bytes());
        assert!(verify_manifest_signature(payload, &sig_hex, &pk_hex).is_ok());
        assert!(verify_manifest_signature(b"tampered", &sig_hex, &pk_hex).is_err());
    }
}
