//! Web-compatible password-based encryption helpers shared by text/file tools.
//!
//! Emits the exact wire formats used by `https://example.com`:
//! - Text: `OMNIU1.<standard_base64([0x01, iter_be_u32(600000), salt16, iv12, ct_with_tag])>`
//!   with PBKDF2-HMAC-SHA256 over NFC-normalized UTF-8 passwords (plus legacy 3-part decode).
//! - File: `OMNIUENC` v1 42-byte header + chunked AES-256-GCM frames with `PBKDF2(310000)` and
//!   authenticated 47-byte AAD (plus legacy `OMNIU1.` file decrypt fallback).

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use omni_utility_core::{ErrorCode, Result, ToolError};
use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;
use unicode_normalization::UnicodeNormalization as _;

const TEXT_MAGIC: &str = "OMNIU1.";
const WEB_TEXT_ITER: u32 = 600_000;
const LEGACY_TEXT_ITER: u32 = 120_000;

const FILE_MAGIC: &[u8; 8] = b"OMNIUENC";
const FILE_VERSION: u8 = 1;
const FILE_ITER: u32 = 310_000;
const FILE_CHUNK_SIZE: u32 = 4 * 1024 * 1024;
const MIN_ITER: u32 = 1_000;
const MAX_ITER: u32 = 10_000_000;
const MIN_CHUNK_SIZE: u32 = 1024;
const MAX_CHUNK_SIZE: u32 = 0x0400_0000;

/// Result of decrypting a `.omnienc` encrypted container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecryptedFile {
    /// Original filename stored in `OMNIUENC` metadata header, if present.
    pub filename: Option<String>,
    /// Decrypted plaintext bytes.
    pub bytes: Vec<u8>,
}

fn derive_text_key(password: &str, salt: &[u8], iterations: u32, nfc: bool) -> [u8; 32] {
    let mut out = [0u8; 32];
    if nfc {
        let normalized: String = password.nfc().collect();
        pbkdf2_hmac::<Sha256>(normalized.as_bytes(), salt, iterations, &mut out);
    } else {
        pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, iterations, &mut out);
    }
    out
}

fn derive_file_key(password: &str, salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut out = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, iterations, &mut out);
    out
}

/// Encrypt UTF-8 text into web-compatible `OMNIU1.<base64>` (PBKDF2 600k + NFC + AES-256-GCM).
pub fn encrypt_text(password: &str, text: &str) -> Result<String> {
    encrypt_bytes(password, text.as_bytes()).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Encrypt arbitrary bytes into the web-compatible `OMNIU1.<base64>` binary envelope.
pub fn encrypt_bytes(password: &str, data: &[u8]) -> Result<Vec<u8>> {
    use aes_gcm::aead::rand_core::RngCore as _;
    use base64::Engine as _;

    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 12];
    let mut rng = aes_gcm::aead::OsRng;
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce);

    let key = derive_text_key(password, &salt, WEB_TEXT_ITER, true);
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(key));
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce), data)
        .map_err(|_| ToolError::new(ErrorCode::EncodeError, "encryption failed"))?;

    let mut raw = Vec::with_capacity(33 + ct.len());
    raw.push(1u8);
    raw.extend_from_slice(&WEB_TEXT_ITER.to_be_bytes());
    raw.extend_from_slice(&salt);
    raw.extend_from_slice(&nonce);
    raw.extend_from_slice(&ct);

    let encoded = base64::engine::general_purpose::STANDARD.encode(&raw);
    Ok(format!("{TEXT_MAGIC}{encoded}").into_bytes())
}

/// Decrypt bytes from either web-compatible `OMNIU1.<b64>` or legacy `OMNIU1.<salt>.<iv>.<ct>`.
pub fn decrypt_bytes(password: &str, payload: &str) -> Result<Vec<u8>> {
    let trimmed = payload.trim();
    let body = if let Some(rest) = trimmed.strip_prefix(TEXT_MAGIC) {
        rest
    } else if !trimmed.is_empty() && !trimmed.contains('.') {
        // Match example.com: tolerate missing `OMNIU1.` prefix when no dots exist.
        trimmed
    } else {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "not in OMNIU1 format",
        ));
    };

    if body.contains('.') {
        return decrypt_legacy_omniu1(password, body);
    }

    let raw = crate::common::decode_base64(body)?;
    if raw.len() < 49 || raw[0] != 1 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "malformed or truncated OMNIU1 payload",
        ));
    }
    let iter = u32::from_be_bytes([raw[1], raw[2], raw[3], raw[4]]);
    if !(MIN_ITER..=MAX_ITER).contains(&iter) {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "invalid PBKDF2 iteration count",
        ));
    }
    let salt = &raw[5..21];
    let nonce = &raw[21..33];
    let ct = &raw[33..];
    let key = derive_text_key(password, salt, iter, true);
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(key));
    cipher
        .decrypt(Nonce::from_slice(nonce), ct)
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "wrong password or corrupted data"))
}

fn decrypt_legacy_omniu1(password: &str, body: &str) -> Result<Vec<u8>> {
    let mut parts = body.split('.');
    let salt_s = parts
        .next()
        .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "missing OMNIU1 salt"))?;
    let nonce_s = parts
        .next()
        .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "missing OMNIU1 nonce"))?;
    let ct_s = parts
        .next()
        .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "missing OMNIU1 ciphertext"))?;
    if parts.next().is_some() {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "extra segments in OMNIU1 payload",
        ));
    }
    let salt = unb64_url(salt_s)?;
    if salt.len() != 16 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "invalid salt length",
        ));
    }
    let nonce = unb64_url(nonce_s)?;
    if nonce.len() != 12 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "invalid nonce length",
        ));
    }
    let ct = unb64_url(ct_s)?;
    let key = derive_text_key(password, &salt, LEGACY_TEXT_ITER, false);
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(key));
    cipher
        .decrypt(Nonce::from_slice(&nonce), ct.as_ref())
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "wrong password or corrupted data"))
}

/// Decrypt a UTF-8 text payload produced by [`encrypt_text`] (web or legacy format).
pub fn decrypt_text(password: &str, payload: &str) -> Result<String> {
    let pt = decrypt_bytes(password, payload)?;
    String::from_utf8(pt).map_err(|_| {
        ToolError::new(
            ErrorCode::DecodeError,
            "decrypted plaintext is not valid UTF-8",
        )
    })
}

/// Encrypt a file into the binary `OMNIUENC` v1 container used by `example.com`.
pub fn encrypt_file(password: &str, filename: &str, data: &[u8]) -> Result<Vec<u8>> {
    use aes_gcm::aead::rand_core::RngCore as _;

    if password.is_empty() {
        return Err(ToolError::field("password", "missing password"));
    }
    let mut salt = [0u8; 16];
    let mut iv_base = [0u8; 8];
    let mut rng = aes_gcm::aead::OsRng;
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut iv_base);

    let mut header = [0u8; 42];
    header[0..8].copy_from_slice(FILE_MAGIC);
    header[8] = FILE_VERSION;
    header[9] = 1;
    header[10..14].copy_from_slice(&FILE_ITER.to_be_bytes());
    header[14..30].copy_from_slice(&salt);
    header[30..38].copy_from_slice(&iv_base);
    header[38..42].copy_from_slice(&FILE_CHUNK_SIZE.to_be_bytes());

    let key = derive_file_key(password, &salt, FILE_ITER);
    let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(key));

    let clean_name = omni_utility_core::sanitize_filename(filename);
    let mut name_end = clean_name.len().min(1000);
    while name_end > 0 && !clean_name.is_char_boundary(name_end) {
        name_end -= 1;
    }
    let name_bytes = &clean_name.as_bytes()[..name_end];

    let mut stream = Vec::with_capacity(2 + name_bytes.len() + 8 + data.len());
    stream.extend_from_slice(&(name_bytes.len() as u16).to_be_bytes());
    stream.extend_from_slice(name_bytes);
    stream.extend_from_slice(&(data.len() as u64).to_be_bytes());
    stream.extend_from_slice(data);

    let chunk_size = FILE_CHUNK_SIZE as usize;
    let total_chunks = stream.len().div_ceil(chunk_size).max(1);
    let mut out = Vec::with_capacity(42 + stream.len() + total_chunks * 16);
    out.extend_from_slice(&header);

    for (idx, chunk) in stream.chunks(chunk_size).enumerate() {
        let is_last = idx + 1 == total_chunks;
        let idx_u32 = u32::try_from(idx).map_err(|_| {
            ToolError::new(ErrorCode::TooLarge, "file too large for chunked encryption")
        })?;
        let nonce = chunk_nonce(&iv_base, idx_u32);
        let aad = chunk_aad(&header, idx_u32, is_last);
        let enc = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: chunk,
                    aad: &aad,
                },
            )
            .map_err(|_| ToolError::new(ErrorCode::EncodeError, "file encryption failed"))?;
        out.extend_from_slice(&enc);
    }
    Ok(out)
}

/// Decrypt a `.omnienc` encrypted container (`OMNIUENC` v1 or legacy `OMNIU1.` fallback).
pub fn decrypt_file(password: &str, data: &[u8]) -> Result<DecryptedFile> {
    if data.starts_with(FILE_MAGIC) {
        if data.len() < 42 + 16 {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "truncated or corrupted OMNIUENC file",
            ));
        }
        if data[8] != FILE_VERSION {
            return Err(ToolError::new(
                ErrorCode::UnsupportedFormat,
                format!("unsupported OMNIUENC version {}", data[8]),
            ));
        }
        let header: [u8; 42] = data[0..42]
            .try_into()
            .map_err(|_| ToolError::new(ErrorCode::DecodeError, "corrupted OMNIUENC header"))?;
        let iter = u32::from_be_bytes([header[10], header[11], header[12], header[13]]);
        let salt = &header[14..30];
        let iv_base: [u8; 8] = header[30..38]
            .try_into()
            .map_err(|_| ToolError::new(ErrorCode::DecodeError, "corrupted iv_base"))?;
        let chunk_size = u32::from_be_bytes([header[38], header[39], header[40], header[41]]);
        if !(MIN_ITER..=MAX_ITER).contains(&iter)
            || !(MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size)
        {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "invalid OMNIUENC header parameters",
            ));
        }

        let key = derive_file_key(password, salt, iter);
        let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(key));

        let body = &data[42..];
        let enc_stride = chunk_size as usize + 16;
        let total_chunks = body.len().div_ceil(enc_stride);
        let mut plain = Vec::with_capacity(body.len());

        for (idx, chunk) in body.chunks(enc_stride).enumerate() {
            let is_last = idx + 1 == total_chunks;
            let idx_u32 = u32::try_from(idx)
                .map_err(|_| ToolError::new(ErrorCode::TooLarge, "too many OMNIUENC chunks"))?;
            let nonce = chunk_nonce(&iv_base, idx_u32);
            let aad = chunk_aad(&header, idx_u32, is_last);
            let pt = cipher
                .decrypt(
                    Nonce::from_slice(&nonce),
                    Payload {
                        msg: chunk,
                        aad: &aad,
                    },
                )
                .map_err(|_| {
                    ToolError::new(
                        ErrorCode::DecodeError,
                        "wrong password or corrupted OMNIUENC file",
                    )
                })?;
            plain.extend_from_slice(&pt);
        }

        if plain.len() < 10 {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "missing internal OMNIUENC metadata header",
            ));
        }
        let name_len = u16::from_be_bytes([plain[0], plain[1]]) as usize;
        if plain.len() < 10 + name_len {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "truncated OMNIUENC filename metadata",
            ));
        }
        let raw_name = std::str::from_utf8(&plain[2..2 + name_len]).ok();
        let filename = raw_name
            .filter(|s| !s.trim().is_empty())
            .map(omni_utility_core::sanitize_filename);
        let expected_size = u64::from_be_bytes(
            plain[2 + name_len..10 + name_len]
                .try_into()
                .map_err(|_| ToolError::new(ErrorCode::DecodeError, "corrupted OMNIUENC size"))?,
        );
        let payload = plain.split_off(10 + name_len);
        if payload.len() as u64 != expected_size {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "decrypted size does not match OMNIUENC metadata",
            ));
        }
        return Ok(DecryptedFile {
            filename,
            bytes: payload,
        });
    }

    if data.starts_with(TEXT_MAGIC.as_bytes()) {
        let s = std::str::from_utf8(data).map_err(|_| {
            ToolError::new(
                ErrorCode::DecodeError,
                "OMNIU1 encrypted file is not valid UTF-8",
            )
        })?;
        let bytes = decrypt_bytes(password, s)?;
        return Ok(DecryptedFile {
            filename: None,
            bytes,
        });
    }

    Err(ToolError::new(
        ErrorCode::DecodeError,
        "not an OMNIUENC or OMNIU1 encrypted file",
    ))
}

fn chunk_nonce(iv_base: &[u8; 8], chunk_index: u32) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[0..8].copy_from_slice(iv_base);
    nonce[8..12].copy_from_slice(&chunk_index.to_be_bytes());
    nonce
}

fn chunk_aad(header: &[u8; 42], chunk_index: u32, is_last: bool) -> [u8; 47] {
    let mut aad = [0u8; 47];
    aad[0..42].copy_from_slice(header);
    aad[42..46].copy_from_slice(&chunk_index.to_be_bytes());
    aad[46] = u8::from(is_last);
    aad
}

fn unb64_url(s: &str) -> Result<Vec<u8>> {
    use base64::Engine as _;
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(s)
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "invalid base64url"))
}
