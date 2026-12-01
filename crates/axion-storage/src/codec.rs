//! Versioned `Envelope<T>` binary codec (`postcard` + `blake3`) enforcing `INV-008`.

use crate::StorageError;
use crate::schema::{CURRENT_SCHEMA_VERSION, ENVELOPE_MAGIC, Envelope};
use serde::{Serialize, de::DeserializeOwned};

/// Wraps `payload` in a versioned, `blake3`-checksummed [`Envelope`] and encodes it via `postcard`.
pub fn encode_envelope<T: Serialize>(payload: &T) -> Result<Vec<u8>, StorageError> {
    let payload_bytes =
        postcard::to_allocvec(payload).map_err(|err| StorageError::Codec(err.to_string()))?;
    let checksum = *blake3::hash(&payload_bytes).as_bytes();
    let envelope = Envelope {
        magic: ENVELOPE_MAGIC,
        schema_version: CURRENT_SCHEMA_VERSION,
        checksum,
        payload,
    };
    postcard::to_allocvec(&envelope).map_err(|err| StorageError::Codec(err.to_string()))
}

/// Decodes a `postcard` [`Envelope<T>`] and strictly verifies `ENVELOPE_MAGIC` and `blake3` checksum.
///
/// Any magic mismatch, truncated payload, or bit-flip tampering returns
/// [`StorageError::Corrupt`] (`AXION_ERR_STORAGE_CORRUPT`).
pub fn decode_envelope<T: Serialize + DeserializeOwned>(
    bytes: &[u8],
) -> Result<Envelope<T>, StorageError> {
    let envelope: Envelope<T> = postcard::from_bytes(bytes)
        .map_err(|err| StorageError::Corrupt(format!("envelope decode failed: {err}")))?;

    if envelope.magic != ENVELOPE_MAGIC {
        return Err(StorageError::Corrupt(format!(
            "invalid envelope magic: expected {:?}, got {:?}",
            ENVELOPE_MAGIC, envelope.magic
        )));
    }

    let payload_bytes = postcard::to_allocvec(&envelope.payload)
        .map_err(|err| StorageError::Corrupt(format!("payload re-hash encode failed: {err}")))?;
    let expected_checksum = *blake3::hash(&payload_bytes).as_bytes();
    if envelope.checksum != expected_checksum {
        return Err(StorageError::Corrupt(
            "blake3 envelope checksum mismatch".to_string(),
        ));
    }

    Ok(envelope)
}
