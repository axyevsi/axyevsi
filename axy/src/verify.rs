//! Signature & checksum verification.

use anyhow::{Context, Result};

/// Verify a detached minisign signature over the repository index.
pub fn verify_index(data: &[u8], sig: &[u8], pubkey_b64: &str) -> Result<()> {
    let pk = minisign_verify::PublicKey::from_base64(pubkey_b64.trim())
        .map_err(|e| anyhow::anyhow!("invalid public key: {e}"))?;
    let sig_text = std::str::from_utf8(sig).context("signature is not utf-8")?;
    let signature = minisign_verify::Signature::decode(sig_text)
        .map_err(|e| anyhow::anyhow!("invalid signature: {e}"))?;
    pk.verify(data, &signature, false)
        .map_err(|e| anyhow::anyhow!("signature mismatch: {e}"))?;
    Ok(())
}

/// Verify a sha256 hex checksum of a byte buffer.
pub fn verify_sha256(data: &[u8], expected_hex: &str) -> Result<()> {
    use sha2::{Digest, Sha256};
    if expected_hex.is_empty() {
        return Ok(());
    }
    let mut h = Sha256::new();
    h.update(data);
    let got = hex_encode(&h.finalize());
    if !got.eq_ignore_ascii_case(expected_hex) {
        anyhow::bail!("sha256 mismatch: expected {expected_hex}, got {got}");
    }
    Ok(())
}

pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(data);
    hex_encode(&h.finalize())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}
