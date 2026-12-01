//! Single-pass versioned `Envelope<T>` binary codec (`postcard` + `blake3`) enforcing `INV-008`.
//!
//! Wire layout (40-byte fixed header + raw `postcard` payload):
//! - bytes `0..4`: `ENVELOPE_MAGIC` (`b"AXN1"`)
//! - bytes `4..8`: `schema_version` (`u32`, little-endian)
//! - bytes `8..40`: `blake3` digest of `bytes[40..]`
//! - bytes `40..`: `postcard::to_allocvec(payload)`
//!
//! Verifying `blake3` over `bytes[40..]` before deserializing eliminates the double
//! `postcard` encode/decode overhead (R00 §8 / R10) and rejects tampered bytes before parsing.

use crate::StorageError;
use crate::schema::{CURRENT_SCHEMA_VERSION, ENVELOPE_MAGIC, Envelope};
use serde::{Serialize, de::DeserializeOwned};

const HEADER_LEN: usize = 4 + 4 + 32;

/// Wraps `payload` in a versioned, `blake3`-checksummed binary envelope with a single `postcard` encode.
pub fn encode_envelope<T: Serialize>(payload: &T) -> Result<Vec<u8>, StorageError> {
    encode_envelope_with_version(payload, CURRENT_SCHEMA_VERSION)
}

/// Wraps `payload` with an explicit `schema_version` tag.
pub fn encode_envelope_with_version<T: Serialize>(
    payload: &T,
    schema_version: u32,
) -> Result<Vec<u8>, StorageError> {
    let payload_bytes =
        postcard::to_allocvec(payload).map_err(|err| StorageError::Codec(err.to_string()))?;
    let checksum = *blake3::hash(&payload_bytes).as_bytes();

    let mut out = Vec::with_capacity(HEADER_LEN + payload_bytes.len());
    out.extend_from_slice(&ENVELOPE_MAGIC);
    out.extend_from_slice(&schema_version.to_le_bytes());
    out.extend_from_slice(&checksum);
    out.extend_from_slice(&payload_bytes);
    Ok(out)
}

/// Verifies `ENVELOPE_MAGIC` and `blake3` checksum before decoding the payload in a single `postcard` pass.
///
/// Any magic mismatch, truncated header, or bit-flip tampering returns
/// [`StorageError::Corrupt`] (`AXION_ERR_STORAGE_CORRUPT`).
pub fn decode_envelope<T: DeserializeOwned>(bytes: &[u8]) -> Result<Envelope<T>, StorageError> {
    if bytes.len() < HEADER_LEN {
        return Err(StorageError::Corrupt(format!(
            "truncated envelope: expected at least {HEADER_LEN} bytes, got {}",
            bytes.len()
        )));
    }

    let magic: [u8; 4] = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if magic != ENVELOPE_MAGIC {
        return Err(StorageError::Corrupt(format!(
            "invalid envelope magic: expected {:?}, got {:?}",
            ENVELOPE_MAGIC, magic
        )));
    }

    let schema_version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let mut checksum = [0u8; 32];
    checksum.copy_from_slice(&bytes[8..40]);

    let payload_slice = &bytes[HEADER_LEN..];
    let expected_checksum = *blake3::hash(payload_slice).as_bytes();
    if checksum != expected_checksum {
        return Err(StorageError::Corrupt(
            "blake3 envelope checksum mismatch".to_string(),
        ));
    }

    let payload: T = postcard::from_bytes(payload_slice)
        .map_err(|err| StorageError::Corrupt(format!("envelope payload decode failed: {err}")))?;

    Ok(Envelope {
        magic,
        schema_version,
        checksum,
        payload,
    })
}
