//! PDF encryption, decryption, permissions, metadata stripping, and flattening.

use crate::common::*;
use aes::cipher::block_padding::{NoPadding, Pkcs7};
use aes::cipher::{
    BlockDecrypt, BlockDecryptMut, BlockEncrypt, BlockEncryptMut, KeyInit, KeyIvInit,
};
use lopdf::{dictionary, Document, Object, ObjectId, StringFormat};
use omni_utility_core::{Artifact, ErrorCode, ExecuteOptions, Result, ToolError, ToolOutput};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256, Sha384, Sha512};
use std::collections::{BTreeMap, HashSet};

use super::{
    deref_dict, effective_box,
    font::{PdfFontContext, TextAlign, TextStyle},
    name_opt, op_float, parse_hex_color, save_raw,
};

const PDF_PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PdfCipher {
    Rc4_128,
    Aes128,
    Aes256,
}

#[derive(Debug, Clone)]
pub(crate) struct EncryptionInfo {
    pub v: i64,
    pub r: i64,
    pub key_bits: i64,
    pub algorithm: String,
}

pub(crate) fn inspect_encryption(doc: &Document) -> Option<EncryptionInfo> {
    let enc_obj = doc.trailer.get(b"Encrypt").ok()?;
    let dict = deref_dict(doc, enc_obj)?;
    let v = dict
        .get(b"V")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    let r = dict
        .get(b"R")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    let key_bits = dict
        .get(b"Length")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(if v >= 5 {
            256
        } else if v == 4 {
            128
        } else {
            40
        });
    let cfm = dict
        .get(b"CF")
        .ok()
        .and_then(|o| deref_dict(doc, o))
        .and_then(|cf| cf.get(b"StdCF").ok())
        .and_then(|o| deref_dict(doc, o))
        .and_then(|stdcf| stdcf.get(b"CFM").ok())
        .and_then(name_opt)
        .unwrap_or("");
    let algorithm = match (v, cfm) {
        (5, _) | (_, "AESV3") => format!("AES-256 (V{v}/R{r})"),
        (4, "AESV2") => format!("AES-128 (V{v}/R{r})"),
        (4, _) => format!("RC4-128 (V{v}/R{r})"),
        (1..=3, _) => format!("RC4-{key_bits} (V{v}/R{r})"),
        _ => format!("Custom (V{v}/R{r})"),
    };
    Some(EncryptionInfo {
        v,
        r,
        key_bits,
        algorithm,
    })
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn pad_password(pw: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let n = pw.len().min(32);
    out[..n].copy_from_slice(&pw[..n]);
    out[n..].copy_from_slice(&PDF_PAD[..32 - n]);
    out
}

fn md5_hash(data: &[u8]) -> [u8; 16] {
    use md5::Digest as _;
    let out = md5::Md5::digest(data);
    let mut r = [0u8; 16];
    r.copy_from_slice(&out);
    r
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    let mut s: [u8; 256] = [0; 256];
    for (i, b) in s.iter_mut().enumerate() {
        *b = i as u8;
    }
    let mut j = 0usize;
    for i in 0..256 {
        j = (j + usize::from(s[i]) + usize::from(key[i % key.len()])) & 0xFF;
        s.swap(i, j);
    }
    let mut out = Vec::with_capacity(data.len());
    let (mut i, mut j) = (0usize, 0usize);
    for b in data {
        i = (i + 1) & 0xFF;
        j = (j + usize::from(s[i])) & 0xFF;
        s.swap(i, j);
        out.push(*b ^ s[(usize::from(s[i]) + usize::from(s[j])) & 0xFF]);
    }
    out
}

fn sha256_3(a: &[u8], b: &[u8], c: &[u8]) -> [u8; 32] {
    let out = Sha256::new()
        .chain_update(a)
        .chain_update(b)
        .chain_update(c)
        .finalize();
    let mut r = [0u8; 32];
    r.copy_from_slice(&out);
    r
}

/// ISO 32000-2 §7.6.4.3.4 Algorithm 2.B (R=6 hard hash).
fn hash_r6(password: &[u8], salt8: &[u8], u_48: &[u8]) -> [u8; 32] {
    let mut k = Sha256::new()
        .chain_update(password)
        .chain_update(salt8)
        .chain_update(u_48)
        .finalize()
        .to_vec();

    let mut round = 0usize;
    loop {
        let unit = password.len() + k.len() + u_48.len();
        let mut k1 = Vec::with_capacity(unit * 64);
        for _ in 0..64 {
            k1.extend_from_slice(password);
            k1.extend_from_slice(&k);
            k1.extend_from_slice(u_48);
        }
        let key: [u8; 16] = k[..16].try_into().unwrap_or([0; 16]);
        let iv: [u8; 16] = k[16..32].try_into().unwrap_or([0; 16]);
        let msg_len = k1.len();
        let _ = cbc::Encryptor::<aes::Aes128>::new(&key.into(), &iv.into())
            .encrypt_padded_mut::<NoPadding>(&mut k1, msg_len);

        let rem3 = k1[..16].iter().map(|&b| u32::from(b)).sum::<u32>() % 3;
        k = match rem3 {
            0 => Sha256::digest(&k1).to_vec(),
            1 => Sha384::digest(&k1).to_vec(),
            _ => Sha512::digest(&k1).to_vec(),
        };

        round += 1;
        let last = usize::from(*k1.last().unwrap_or(&0));
        if round >= 64 && last <= round - 32 {
            break;
        }
        if round >= 300 {
            break;
        }
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&k[..32]);
    out
}

fn aes256_cbc_nopad_encrypt(key: &[u8; 32], iv: &[u8; 16], data: &[u8]) -> Result<Vec<u8>> {
    let mut buf = data.to_vec();
    let len = buf.len();
    cbc::Encryptor::<aes::Aes256>::new(key.into(), iv.into())
        .encrypt_padded_mut::<NoPadding>(&mut buf, len)
        .map_err(|_| ToolError::new(ErrorCode::EncodeError, "lỗi mã hoá AES-256"))?;
    Ok(buf)
}

fn aes256_cbc_nopad_decrypt(key: &[u8; 32], iv: &[u8; 16], data: &[u8]) -> Result<Vec<u8>> {
    let mut buf = data.to_vec();
    let pt = cbc::Decryptor::<aes::Aes256>::new(key.into(), iv.into())
        .decrypt_padded_mut::<NoPadding>(&mut buf)
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "lỗi giải mã khoá AES-256"))?;
    Ok(pt.to_vec())
}

fn aes256_cbc_pkcs7_encrypt(key: &[u8; 32], pt: &[u8]) -> Result<Vec<u8>> {
    use rand::RngCore as _;
    let mut iv = [0u8; 16];
    rand::rng().fill_bytes(&mut iv);
    let mut buf = vec![0u8; pt.len() + 16];
    buf[..pt.len()].copy_from_slice(pt);
    let ct_len = cbc::Encryptor::<aes::Aes256>::new(key.into(), &iv.into())
        .encrypt_padded_mut::<Pkcs7>(&mut buf, pt.len())
        .map_err(|_| ToolError::new(ErrorCode::EncodeError, "lỗi mã hoá luồng AES-256"))?
        .len();
    buf.truncate(ct_len);
    let mut out = Vec::with_capacity(16 + buf.len());
    out.extend_from_slice(&iv);
    out.extend_from_slice(&buf);
    Ok(out)
}

fn aes256_cbc_pkcs7_decrypt(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 32 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "dữ liệu AES-256 quá ngắn",
        ));
    }
    let iv: [u8; 16] = data[..16].try_into().unwrap_or([0; 16]);
    let mut buf = data[16..].to_vec();
    let pt = cbc::Decryptor::<aes::Aes256>::new(key.into(), &iv.into())
        .decrypt_padded_mut::<Pkcs7>(&mut buf)
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "giải mã AES-256 thất bại"))?;
    Ok(pt.to_vec())
}

fn aes128_cbc_pkcs7_encrypt(key: &[u8; 16], pt: &[u8]) -> Result<Vec<u8>> {
    use rand::RngCore as _;
    let mut iv = [0u8; 16];
    rand::rng().fill_bytes(&mut iv);
    let mut buf = vec![0u8; pt.len() + 16];
    buf[..pt.len()].copy_from_slice(pt);
    let ct_len = cbc::Encryptor::<aes::Aes128>::new(key.into(), &iv.into())
        .encrypt_padded_mut::<Pkcs7>(&mut buf, pt.len())
        .map_err(|_| ToolError::new(ErrorCode::EncodeError, "lỗi mã hoá AES-128"))?
        .len();
    buf.truncate(ct_len);
    let mut out = Vec::with_capacity(16 + buf.len());
    out.extend_from_slice(&iv);
    out.extend_from_slice(&buf);
    Ok(out)
}

fn aes128_cbc_pkcs7_decrypt(key: &[u8; 16], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 32 {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "dữ liệu AES-128 quá ngắn",
        ));
    }
    let iv: [u8; 16] = data[..16].try_into().unwrap_or([0; 16]);
    let mut buf = data[16..].to_vec();
    let pt = cbc::Decryptor::<aes::Aes128>::new(key.into(), &iv.into())
        .decrypt_padded_mut::<Pkcs7>(&mut buf)
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "giải mã AES-128 thất bại"))?;
    Ok(pt.to_vec())
}

fn aes256_ecb_encrypt_block(key: &[u8; 32], block16: &[u8; 16]) -> [u8; 16] {
    let cipher = aes::Aes256::new(key.into());
    let mut block = *block16;
    cipher.encrypt_block((&mut block).into());
    block
}

fn aes256_ecb_decrypt_block(key: &[u8; 32], block16: &[u8; 16]) -> [u8; 16] {
    let cipher = aes::Aes256::new(key.into());
    let mut block = *block16;
    cipher.decrypt_block((&mut block).into());
    block
}

fn compute_legacy_owner_key(owner_pw: &[u8], r: i64, key_len: usize) -> Vec<u8> {
    let mut digest = md5_hash(&pad_password(owner_pw));
    if r >= 3 {
        for _ in 0..50 {
            digest = md5_hash(&digest[..key_len]);
        }
    }
    digest[..key_len].to_vec()
}

fn compute_legacy_file_key(
    user_padded: &[u8; 32],
    o: &[u8],
    p: i32,
    id0: &[u8],
    r: i64,
    key_len: usize,
    encrypt_metadata: bool,
) -> Vec<u8> {
    let mut input = Vec::with_capacity(32 + o.len() + 4 + id0.len() + 4);
    input.extend_from_slice(user_padded);
    input.extend_from_slice(o);
    input.extend_from_slice(&p.to_le_bytes());
    input.extend_from_slice(id0);
    if r >= 4 && !encrypt_metadata {
        input.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
    }
    let mut digest = md5_hash(&input);
    if r >= 3 {
        for _ in 0..50 {
            digest = md5_hash(&digest[..key_len]);
        }
    }
    digest[..key_len].to_vec()
}

fn compute_legacy_u(file_key: &[u8], id0: &[u8], r: i64) -> Vec<u8> {
    if r == 2 {
        rc4(file_key, &PDF_PAD)
    } else {
        let mut ctx_in = Vec::with_capacity(32 + id0.len());
        ctx_in.extend_from_slice(&PDF_PAD);
        ctx_in.extend_from_slice(id0);
        let mut u = rc4(file_key, &md5_hash(&ctx_in));
        let mut tmp = vec![0u8; file_key.len()];
        for i in 1u8..=19 {
            for (dst, src) in tmp.iter_mut().zip(file_key.iter()) {
                *dst = src ^ i;
            }
            u = rc4(&tmp, &u);
        }
        u.extend_from_slice(&PDF_PAD[..16]);
        u
    }
}

fn derive_object_key(file_key: &[u8], id: ObjectId, is_aes: bool) -> Vec<u8> {
    let mut m = Vec::with_capacity(file_key.len() + 9);
    m.extend_from_slice(file_key);
    m.extend_from_slice(&id.0.to_le_bytes()[..3]);
    m.extend_from_slice(&id.1.to_le_bytes()[..2]);
    if is_aes {
        m.extend_from_slice(b"sAlT");
    }
    let klen = (file_key.len() + 5).min(16);
    md5_hash(&m)[..klen].to_vec()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ObjCryptMode {
    Identity,
    Rc4,
    Aes128,
    Aes256,
}

fn decrypt_obj_tree(
    obj: &mut Object,
    file_key: &[u8],
    obj_id: ObjectId,
    str_mode: ObjCryptMode,
    stm_mode: ObjCryptMode,
    encrypt_metadata: bool,
) -> Result<()> {
    match obj {
        Object::String(bytes, _) => match str_mode {
            ObjCryptMode::Identity => {}
            ObjCryptMode::Rc4 => {
                let k = derive_object_key(file_key, obj_id, false);
                *bytes = rc4(&k, bytes);
            }
            ObjCryptMode::Aes128 => {
                let k = derive_object_key(file_key, obj_id, true);
                let mut k16 = [0u8; 16];
                k16[..k.len().min(16)].copy_from_slice(&k[..k.len().min(16)]);
                *bytes = aes128_cbc_pkcs7_decrypt(&k16, bytes)?;
            }
            ObjCryptMode::Aes256 => {
                if file_key.len() < 32 {
                    return Err(ToolError::new(
                        ErrorCode::DecodeError,
                        "khoá AES-256 không hợp lệ",
                    ));
                }
                let mut k32 = [0u8; 32];
                k32.copy_from_slice(&file_key[..32]);
                *bytes = aes256_cbc_pkcs7_decrypt(&k32, bytes).map_err(|mut e| {
                    e.message = format!(
                        "{} (obj {:?} String, len={})",
                        e.message,
                        obj_id,
                        bytes.len()
                    );
                    e
                })?;
            }
        },
        Object::Array(arr) => {
            for item in arr {
                decrypt_obj_tree(item, file_key, obj_id, str_mode, stm_mode, encrypt_metadata)?;
            }
        }
        Object::Dictionary(dict) => {
            for (_, v) in dict.iter_mut() {
                decrypt_obj_tree(v, file_key, obj_id, str_mode, stm_mode, encrypt_metadata)?;
            }
        }
        Object::Stream(stream) => {
            let is_meta = stream.dict.get(b"Type").ok().and_then(name_opt) == Some("Metadata");
            for (_, v) in stream.dict.iter_mut() {
                decrypt_obj_tree(v, file_key, obj_id, str_mode, stm_mode, encrypt_metadata)?;
            }
            if !(is_meta && !encrypt_metadata) && !stream.content.is_empty() {
                let plain = match stm_mode {
                    ObjCryptMode::Identity => None,
                    ObjCryptMode::Rc4 => {
                        let k = derive_object_key(file_key, obj_id, false);
                        Some(rc4(&k, &stream.content))
                    }
                    ObjCryptMode::Aes128 => {
                        let k = derive_object_key(file_key, obj_id, true);
                        let mut k16 = [0u8; 16];
                        k16[..k.len().min(16)].copy_from_slice(&k[..k.len().min(16)]);
                        Some(aes128_cbc_pkcs7_decrypt(&k16, &stream.content)?)
                    }
                    ObjCryptMode::Aes256 => {
                        if file_key.len() < 32 {
                            return Err(ToolError::new(
                                ErrorCode::DecodeError,
                                "khoá AES-256 không hợp lệ",
                            ));
                        }
                        let mut k32 = [0u8; 32];
                        k32.copy_from_slice(&file_key[..32]);
                        Some(
                            aes256_cbc_pkcs7_decrypt(&k32, &stream.content).map_err(|mut e| {
                                e.message = format!(
                                    "{} (obj {:?} Stream, len={})",
                                    e.message,
                                    obj_id,
                                    stream.content.len()
                                );
                                e
                            })?,
                        )
                    }
                };
                if let Some(p) = plain {
                    stream.set_content(p);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn cfm_to_mode(
    dict: &lopdf::Dictionary,
    enc_dict: &lopdf::Dictionary,
    key: &[u8],
    default_mode: ObjCryptMode,
) -> ObjCryptMode {
    let filter_name = enc_dict.get(key).ok().and_then(name_opt);
    let Some(name) = filter_name else {
        return default_mode;
    };
    if name == "Identity" {
        return ObjCryptMode::Identity;
    }
    let cfm = dict
        .get(b"CF")
        .ok()
        .and_then(|o| o.as_dict().ok())
        .and_then(|cf| cf.get(name.as_bytes()).ok())
        .and_then(|o| o.as_dict().ok())
        .and_then(|cf_entry| cf_entry.get(b"CFM").ok())
        .and_then(name_opt);
    match cfm {
        Some("AESV3") => ObjCryptMode::Aes256,
        Some("AESV2") => ObjCryptMode::Aes128,
        Some("V2") => ObjCryptMode::Rc4,
        Some("None") => ObjCryptMode::Identity,
        _ => default_mode,
    }
}

/// Decrypt any PDF (RC4-40/128, AES-128 V4/R4, AES-256 V5/R5 & R6) using user OR owner password.
pub(crate) fn decrypt_document(doc: &mut Document, password: &str) -> Result<()> {
    let enc_id = doc
        .trailer
        .get(b"Encrypt")
        .and_then(Object::as_reference)
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "PDF thiếu từ điển Encrypt"))?;
    let enc_dict = doc
        .get_dictionary(enc_id)
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "PDF thiếu đối tượng Encrypt"))?
        .clone();

    let v = enc_dict
        .get(b"V")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    let r = enc_dict
        .get(b"R")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(2);
    let encrypt_metadata = enc_dict
        .get(b"EncryptMetadata")
        .ok()
        .and_then(|o| o.as_bool().ok())
        .unwrap_or(true);

    let (file_key, str_mode, stm_mode): (Vec<u8>, ObjCryptMode, ObjCryptMode) =
        if v == 5 {
            let u = enc_dict.get(b"U").and_then(Object::as_str).map_err(|_| {
                ToolError::new(ErrorCode::DecodeError, "thiếu khoá U trong Encrypt")
            })?;
            let o = enc_dict.get(b"O").and_then(Object::as_str).map_err(|_| {
                ToolError::new(ErrorCode::DecodeError, "thiếu khoá O trong Encrypt")
            })?;
            let ue = enc_dict.get(b"UE").and_then(Object::as_str).map_err(|_| {
                ToolError::new(ErrorCode::DecodeError, "thiếu khoá UE trong Encrypt")
            })?;
            let oe = enc_dict.get(b"OE").and_then(Object::as_str).map_err(|_| {
                ToolError::new(ErrorCode::DecodeError, "thiếu khoá OE trong Encrypt")
            })?;

            if u.len() < 48 || o.len() < 48 || ue.len() < 32 || oe.len() < 32 {
                return Err(ToolError::new(
                    ErrorCode::DecodeError,
                    "cấu trúc khoá AES-256 PDF không hợp lệ",
                ));
            }
            let pw_bytes = password.as_bytes();
            let pw_trunc = &pw_bytes[..pw_bytes.len().min(127)];
            let is_r6 = r >= 6;

            let zero_iv = [0u8; 16];
            let mut derived_key: Option<Vec<u8>> = None;

            // Check owner password first, then user password.
            let o_hash = if is_r6 {
                hash_r6(pw_trunc, &o[32..40], &u[..48])
            } else {
                sha256_3(pw_trunc, &o[32..40], &u[..48])
            };
            if ct_eq(&o_hash, &o[..32]) {
                let oe_key = if is_r6 {
                    hash_r6(pw_trunc, &o[40..48], &u[..48])
                } else {
                    sha256_3(pw_trunc, &o[40..48], &u[..48])
                };
                derived_key = Some(aes256_cbc_nopad_decrypt(&oe_key, &zero_iv, &oe[..32])?);
            } else {
                let u_hash = if is_r6 {
                    hash_r6(pw_trunc, &u[32..40], &[])
                } else {
                    sha256_3(pw_trunc, &u[32..40], &[])
                };
                if ct_eq(&u_hash, &u[..32]) {
                    let ue_key = if is_r6 {
                        hash_r6(pw_trunc, &u[40..48], &[])
                    } else {
                        sha256_3(pw_trunc, &u[40..48], &[])
                    };
                    derived_key = Some(aes256_cbc_nopad_decrypt(&ue_key, &zero_iv, &ue[..32])?);
                }
            }

            let fk = derived_key
                .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "sai mật khẩu PDF"))?;
            if fk.len() < 32 {
                return Err(ToolError::new(
                    ErrorCode::DecodeError,
                    "khoá giải mã AES-256 không hợp lệ",
                ));
            }

            if is_r6 {
                if let Ok(perms) = enc_dict.get(b"Perms").and_then(Object::as_str) {
                    if perms.len() >= 16 {
                        let mut fk32 = [0u8; 32];
                        fk32.copy_from_slice(&fk[..32]);
                        let mut p16 = [0u8; 16];
                        p16.copy_from_slice(&perms[..16]);
                        let dec = aes256_ecb_decrypt_block(&fk32, &p16);
                        if &dec[9..12] != b"adb" {
                            return Err(ToolError::new(
                                ErrorCode::DecodeError,
                                "xác thực Perms AES-256 thất bại",
                            ));
                        }
                    }
                }
            }

            let sm = cfm_to_mode(&enc_dict, &enc_dict, b"StrF", ObjCryptMode::Aes256);
            let stm = cfm_to_mode(&enc_dict, &enc_dict, b"StmF", ObjCryptMode::Aes256);
            (fk, sm, stm)
        } else if matches!(v, 1 | 2 | 4) && (2..=4).contains(&r) {
            let key_bits = enc_dict
                .get(b"Length")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(if v == 1 { 40 } else { 128 });
            let key_len = ((key_bits as usize) / 8).clamp(5, 16);
            let o = enc_dict
                .get(b"O")
                .and_then(Object::as_str)
                .map_err(|_| ToolError::new(ErrorCode::DecodeError, "thiếu khoá O"))?;
            let u = enc_dict
                .get(b"U")
                .and_then(Object::as_str)
                .map_err(|_| ToolError::new(ErrorCode::DecodeError, "thiếu khoá U"))?;
            let p = enc_dict
                .get(b"P")
                .and_then(Object::as_i64)
                .map_err(|_| ToolError::new(ErrorCode::DecodeError, "thiếu quyền P"))?
                as i32;
            let id0 = doc
                .trailer
                .get(b"ID")
                .and_then(Object::as_array)
                .ok()
                .and_then(|a| a.first())
                .and_then(|o| o.as_str().ok())
                .unwrap_or(&[]);

            // Try user password first.
            let mut matched_key: Option<Vec<u8>> = None;
            let user_padded = pad_password(password.as_bytes());
            let candidate_fk =
                compute_legacy_file_key(&user_padded, o, p, id0, r, key_len, encrypt_metadata);
            let candidate_u = compute_legacy_u(&candidate_fk, id0, r);
            let check_len = if r == 2 {
                32.min(u.len())
            } else {
                16.min(u.len())
            };
            if check_len > 0 && ct_eq(&candidate_u[..check_len], &u[..check_len]) {
                matched_key = Some(candidate_fk);
            } else {
                // Try owner password (Algorithm 3.7 / 3.3 inverted).
                let ok = compute_legacy_owner_key(password.as_bytes(), r, key_len);
                let mut recovered_user = o.to_vec();
                if r == 2 {
                    recovered_user = rc4(&ok, &recovered_user);
                } else {
                    let mut tmp = vec![0u8; ok.len()];
                    for i in (0u8..20).rev() {
                        for (dst, src) in tmp.iter_mut().zip(ok.iter()) {
                            *dst = src ^ i;
                        }
                        recovered_user = rc4(&tmp, &recovered_user);
                    }
                }
                if recovered_user.len() >= 32 {
                    let mut rp = [0u8; 32];
                    rp.copy_from_slice(&recovered_user[..32]);
                    let fk2 = compute_legacy_file_key(&rp, o, p, id0, r, key_len, encrypt_metadata);
                    let u2 = compute_legacy_u(&fk2, id0, r);
                    if check_len > 0 && ct_eq(&u2[..check_len], &u[..check_len]) {
                        matched_key = Some(fk2);
                    }
                }
            }

            let fk = matched_key
                .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "sai mật khẩu PDF"))?;
            let (sm, stm) = if v == 4 {
                (
                    cfm_to_mode(&enc_dict, &enc_dict, b"StrF", ObjCryptMode::Rc4),
                    cfm_to_mode(&enc_dict, &enc_dict, b"StmF", ObjCryptMode::Rc4),
                )
            } else {
                (ObjCryptMode::Rc4, ObjCryptMode::Rc4)
            };
            (fk, sm, stm)
        } else {
            return Err(ToolError::new(
                ErrorCode::UnsupportedFormat,
                format!("không hỗ trợ chuẩn mã hoá PDF V={v}/R={r}"),
            ));
        };

    let obj_ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    let mut xref_ids = Vec::new();
    for id in obj_ids {
        if id == enc_id {
            continue;
        }
        if let Some(obj) = doc.objects.get_mut(&id) {
            // ISO 32000 §7.5.8.2: Cross-reference streams (/Type /XRef) are never encrypted
            // and embed a copy of the unencrypted trailer dictionary (including /ID).
            let is_xref = matches!(
                obj,
                Object::Stream(s) if s.dict.get(b"Type").ok().and_then(name_opt) == Some("XRef")
            );
            if is_xref {
                xref_ids.push(id);
                continue;
            }
            decrypt_obj_tree(obj, &file_key, id, str_mode, stm_mode, encrypt_metadata)?;
        }
    }
    doc.trailer.remove(b"Encrypt");
    doc.objects.remove(&enc_id);
    for id in xref_ids {
        doc.objects.remove(&id);
    }
    Ok(())
}

fn encrypt_obj_tree(
    obj: &mut Object,
    file_key: &[u8],
    obj_id: ObjectId,
    cipher: PdfCipher,
) -> Result<()> {
    match obj {
        Object::String(bytes, fmt) => {
            *bytes = match cipher {
                PdfCipher::Rc4_128 => {
                    let k = derive_object_key(file_key, obj_id, false);
                    rc4(&k, bytes)
                }
                PdfCipher::Aes128 => {
                    let k = derive_object_key(file_key, obj_id, true);
                    let mut k16 = [0u8; 16];
                    k16[..k.len().min(16)].copy_from_slice(&k[..k.len().min(16)]);
                    aes128_cbc_pkcs7_encrypt(&k16, bytes)?
                }
                PdfCipher::Aes256 => {
                    let mut k32 = [0u8; 32];
                    k32.copy_from_slice(&file_key[..32]);
                    aes256_cbc_pkcs7_encrypt(&k32, bytes)?
                }
            };
            *fmt = StringFormat::Hexadecimal;
        }
        Object::Array(arr) => {
            for item in arr {
                encrypt_obj_tree(item, file_key, obj_id, cipher)?;
            }
        }
        Object::Dictionary(dict) => {
            for (_, v) in dict.iter_mut() {
                encrypt_obj_tree(v, file_key, obj_id, cipher)?;
            }
        }
        Object::Stream(stream) => {
            for (_, v) in stream.dict.iter_mut() {
                encrypt_obj_tree(v, file_key, obj_id, cipher)?;
            }
            if !stream.content.is_empty() {
                let enc = match cipher {
                    PdfCipher::Rc4_128 => {
                        let k = derive_object_key(file_key, obj_id, false);
                        rc4(&k, &stream.content)
                    }
                    PdfCipher::Aes128 => {
                        let k = derive_object_key(file_key, obj_id, true);
                        let mut k16 = [0u8; 16];
                        k16[..k.len().min(16)].copy_from_slice(&k[..k.len().min(16)]);
                        aes128_cbc_pkcs7_encrypt(&k16, &stream.content)?
                    }
                    PdfCipher::Aes256 => {
                        let mut k32 = [0u8; 32];
                        k32.copy_from_slice(&file_key[..32]);
                        aes256_cbc_pkcs7_encrypt(&k32, &stream.content)?
                    }
                };
                stream.set_content(enc);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Encrypt a document safely: prunes and renumbers BEFORE encrypting so object IDs remain stable!
pub(crate) fn encrypt_and_save(
    doc: &mut Document,
    user_pw: &str,
    owner_pw: &str,
    permissions: i32,
    cipher: PdfCipher,
) -> Result<Vec<u8>> {
    use rand::RngCore as _;

    doc.trailer.remove(b"Encrypt");
    doc.trailer.remove(b"Type");
    doc.trailer.remove(b"W");
    doc.trailer.remove(b"Index");
    doc.trailer.remove(b"Length");
    doc.trailer.remove(b"Filter");
    doc.trailer.remove(b"DecodeParms");
    doc.prune_objects();
    doc.renumber_objects();

    let mut file_id = [0u8; 16];
    rand::rng().fill_bytes(&mut file_id);

    // Ensure valid PDF version for AES-128 / AES-256.
    match cipher {
        PdfCipher::Aes256 => {
            if doc.version.as_str() < "1.7" {
                doc.version = "1.7".to_owned();
            }
        }
        PdfCipher::Aes128 => {
            if doc.version.as_str() < "1.6" {
                doc.version = "1.6".to_owned();
            }
        }
        PdfCipher::Rc4_128 => {
            if doc.version.as_str() < "1.4" {
                doc.version = "1.4".to_owned();
            }
        }
    }

    let (file_key, encrypt_dict): (Vec<u8>, lopdf::Dictionary) = match cipher {
        PdfCipher::Aes256 => {
            let mut file_key = [0u8; 32];
            let mut u_val_salt = [0u8; 8];
            let mut u_key_salt = [0u8; 8];
            let mut o_val_salt = [0u8; 8];
            let mut o_key_salt = [0u8; 8];
            let mut perms_rand = [0u8; 4];
            let mut rng = rand::rng();
            rng.fill_bytes(&mut file_key);
            rng.fill_bytes(&mut u_val_salt);
            rng.fill_bytes(&mut u_key_salt);
            rng.fill_bytes(&mut o_val_salt);
            rng.fill_bytes(&mut o_key_salt);
            rng.fill_bytes(&mut perms_rand);

            let ub = user_pw.as_bytes();
            let u_pw = &ub[..ub.len().min(127)];
            let ob = owner_pw.as_bytes();
            let o_pw = &ob[..ob.len().min(127)];

            let u_hash = hash_r6(u_pw, &u_val_salt, &[]);
            let mut u_48 = Vec::with_capacity(48);
            u_48.extend_from_slice(&u_hash);
            u_48.extend_from_slice(&u_val_salt);
            u_48.extend_from_slice(&u_key_salt);

            let ue_key = hash_r6(u_pw, &u_key_salt, &[]);
            let ue = aes256_cbc_nopad_encrypt(&ue_key, &[0u8; 16], &file_key)?;

            let o_hash = hash_r6(o_pw, &o_val_salt, &u_48);
            let mut o_48 = Vec::with_capacity(48);
            o_48.extend_from_slice(&o_hash);
            o_48.extend_from_slice(&o_val_salt);
            o_48.extend_from_slice(&o_key_salt);

            let oe_key = hash_r6(o_pw, &o_key_salt, &u_48);
            let oe = aes256_cbc_nopad_encrypt(&oe_key, &[0u8; 16], &file_key)?;

            let mut perms_plain = [0u8; 16];
            perms_plain[..4].copy_from_slice(&permissions.to_le_bytes());
            perms_plain[4..8].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
            perms_plain[8] = b'T';
            perms_plain[9..12].copy_from_slice(b"adb");
            perms_plain[12..16].copy_from_slice(&perms_rand);
            let perms_enc = aes256_ecb_encrypt_block(&file_key, &perms_plain);

            let stdcf = dictionary! {
                "Type" => "CryptFilter",
                "AuthEvent" => "DocOpen",
                "CFM" => "AESV3",
                "Length" => 32,
            };
            let cf = dictionary! { "StdCF" => Object::Dictionary(stdcf) };
            let mut d = lopdf::Dictionary::new();
            d.set("Filter", Object::Name(b"Standard".to_vec()));
            d.set("V", Object::Integer(5));
            d.set("R", Object::Integer(6));
            d.set("Length", Object::Integer(256));
            d.set("P", Object::Integer(i64::from(permissions)));
            d.set("O", Object::String(o_48, StringFormat::Hexadecimal));
            d.set("U", Object::String(u_48, StringFormat::Hexadecimal));
            d.set("OE", Object::String(oe, StringFormat::Hexadecimal));
            d.set("UE", Object::String(ue, StringFormat::Hexadecimal));
            d.set(
                "Perms",
                Object::String(perms_enc.to_vec(), StringFormat::Hexadecimal),
            );
            d.set("EncryptMetadata", Object::Boolean(true));
            d.set("CF", Object::Dictionary(cf));
            d.set("StmF", Object::Name(b"StdCF".to_vec()));
            d.set("StrF", Object::Name(b"StdCF".to_vec()));
            (file_key.to_vec(), d)
        }
        PdfCipher::Aes128 | PdfCipher::Rc4_128 => {
            let owner_key = compute_legacy_owner_key(owner_pw.as_bytes(), 3, 16);
            let mut o = rc4(&owner_key, &pad_password(user_pw.as_bytes()));
            let mut tmp = [0u8; 16];
            for i in 1u8..=19 {
                for (dst, src) in tmp.iter_mut().zip(owner_key.iter()) {
                    *dst = src ^ i;
                }
                o = rc4(&tmp, &o);
            }
            let r = if cipher == PdfCipher::Aes128 { 4 } else { 3 };
            let v = if cipher == PdfCipher::Aes128 { 4 } else { 2 };
            let file_key = compute_legacy_file_key(
                &pad_password(user_pw.as_bytes()),
                &o,
                permissions,
                &file_id,
                r,
                16,
                true,
            );
            let u = compute_legacy_u(&file_key, &file_id, r);
            let mut d = lopdf::Dictionary::new();
            d.set("Filter", Object::Name(b"Standard".to_vec()));
            d.set("V", Object::Integer(v));
            d.set("R", Object::Integer(r));
            d.set("Length", Object::Integer(128));
            d.set("P", Object::Integer(i64::from(permissions)));
            d.set("O", Object::String(o, StringFormat::Hexadecimal));
            d.set("U", Object::String(u, StringFormat::Hexadecimal));
            if cipher == PdfCipher::Aes128 {
                let stdcf = dictionary! {
                    "Type" => "CryptFilter",
                    "AuthEvent" => "DocOpen",
                    "CFM" => "AESV2",
                    "Length" => 16,
                };
                let cf = dictionary! { "StdCF" => Object::Dictionary(stdcf) };
                d.set("CF", Object::Dictionary(cf));
                d.set("StmF", Object::Name(b"StdCF".to_vec()));
                d.set("StrF", Object::Name(b"StdCF".to_vec()));
            }
            (file_key, d)
        }
    };

    let ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    for id in ids {
        if let Some(obj) = doc.objects.get_mut(&id) {
            encrypt_obj_tree(obj, &file_key, id, cipher)?;
        }
    }
    let enc_id = doc.add_object(Object::Dictionary(encrypt_dict));
    doc.trailer.set("Encrypt", Object::Reference(enc_id));
    doc.trailer.set(
        "ID",
        Object::Array(vec![
            Object::String(file_id.to_vec(), StringFormat::Hexadecimal),
            Object::String(file_id.to_vec(), StringFormat::Hexadecimal),
        ]),
    );
    save_raw(doc)
}

fn parse_cipher(input: &Value) -> PdfCipher {
    match str_field(input, &["algorithm", "cipher", "method"])
        .unwrap_or("aes256")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "aes128" | "aes-128" | "aesv2" | "v4" => PdfCipher::Aes128,
        "rc4" | "rc4-128" | "v2" => PdfCipher::Rc4_128,
        _ => PdfCipher::Aes256,
    }
}

fn build_permissions(input: &Value, default_allow_all: bool) -> i32 {
    // ISO 32000-1 Table 22: bits 1-2 = 0, reserved bits 7-8 & 13-32 = 1 -> -4i32 = all allowed.
    let mut p: i32 = -4;
    let print = bool_or(input, "allow_print", default_allow_all);
    let high_res = bool_or(input, "allow_high_res_print", print);
    let modify = bool_or(input, "allow_modify", default_allow_all);
    let copy = bool_or(input, "allow_copy", default_allow_all);
    let annotate = bool_or(input, "allow_annotate", default_allow_all);
    let form_fill = bool_or(input, "allow_form_fill", annotate || modify);
    let accessibility = bool_or(input, "allow_accessibility", copy || default_allow_all);
    let assemble = bool_or(input, "allow_assemble", modify);

    if !print {
        p &= !(4 | 2048);
    } else if !high_res {
        p &= !2048;
    }
    if !modify {
        p &= !8;
    }
    if !copy {
        p &= !16;
    }
    if !annotate {
        p &= !32;
    }
    if !form_fill {
        p &= !256;
    }
    if !accessibility {
        p &= !512;
    }
    if !assemble {
        p &= !1024;
    }
    p
}

pub(crate) fn run_security(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    match slug {
        "unlock-pdf" => {
            let (mut doc, _, was_enc) = super::load_doc(input, opts)?;
            let bytes = super::save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({
                    "decrypted": true,
                    "was_encrypted": was_enc,
                    "pages": doc.get_pages().len()
                }),
                artifacts: vec![Artifact::new("unlocked.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "protect-pdf" | "restrict-pdf-permissions" | "change-pdf-password" => {
            let (mut doc, _, _) = super::load_doc(input, opts)?;
            let cipher = parse_cipher(input);

            let (user_pw, owner_pw, perms) = if slug == "restrict-pdf-permissions" {
                // Readers open immediately (empty user password by default), enforcing /P bits!
                let user = str_field(input, &["user_password"])
                    .unwrap_or("")
                    .to_owned();
                let owner = str_field(input, &["owner_password", "password"])
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| {
                        use rand::RngCore as _;
                        let mut b = [0u8; 16];
                        rand::rng().fill_bytes(&mut b);
                        hex::encode(b)
                    });
                let p = build_permissions(input, false);
                (user, owner, p)
            } else if slug == "change-pdf-password" {
                let user = str_field(input, &["new_password", "user_password"])
                    .ok_or_else(|| {
                        ToolError::field("new_password", "thiếu mật khẩu mới `new_password`")
                    })?
                    .to_owned();
                let owner = str_field(input, &["new_owner_password", "owner_password"])
                    .unwrap_or(&user)
                    .to_owned();
                let p = build_permissions(input, true);
                (user, owner, p)
            } else {
                let user = str_field(input, &["password", "user_password"])
                    .ok_or_else(|| ToolError::field("password", "thiếu mật khẩu"))?
                    .to_owned();
                let owner = str_field(input, &["new_owner_password", "owner_password"])
                    .unwrap_or(&user)
                    .to_owned();
                let p = build_permissions(input, true);
                (user, owner, p)
            };

            let bytes = encrypt_and_save(&mut doc, &user_pw, &owner_pw, perms, cipher)?;
            let alg_label = match cipher {
                PdfCipher::Aes256 => "AES-256 (V5/R6)",
                PdfCipher::Aes128 => "AES-128 (V4/R4)",
                PdfCipher::Rc4_128 => "RC4-128 (V2/R3)",
            };
            Ok(ToolOutput {
                result: json!({
                    "encrypted": true,
                    "algorithm": alg_label,
                    "permissions": perms,
                    "open_without_password": user_pw.is_empty(),
                    "allow_print": (perms & 4) != 0,
                    "allow_modify": (perms & 8) != 0,
                    "allow_copy": (perms & 16) != 0,
                    "allow_annotate": (perms & 32) != 0,
                }),
                artifacts: vec![Artifact::new("protected.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "remove-pdf-metadata" => {
            let (mut doc, data, _) = super::load_doc(input, opts)?;
            let inspect_only = bool_or(input, "inspect", false)
                || str_field(input, &["action", "mode"]) == Some("inspect");

            let existing = read_pdf_metadata(&doc);
            if inspect_only {
                return Ok(ToolOutput::json(json!({
                    "metadata": existing,
                    "has_xmp": doc.catalog().ok().is_some_and(|c| c.has(b"Metadata")),
                    "bytes": data.len(),
                })));
            }

            let mut removed = Vec::new();
            let set_fields = collect_metadata_updates(input);

            if let Ok(info_id) = doc.trailer.get(b"Info").and_then(Object::as_reference) {
                if let Ok(info_d) = doc.get_dictionary(info_id) {
                    for (k, _) in info_d.iter() {
                        removed.push(String::from_utf8_lossy(k).into_owned());
                    }
                }
                doc.trailer.remove(b"Info");
                doc.objects.remove(&info_id);
            } else if doc.trailer.get(b"Info").is_ok() {
                doc.trailer.remove(b"Info");
                removed.push("Info".to_owned());
            }

            let mut xmp_ref_to_drop = None;
            if let Ok(root_id) = doc.trailer.get(b"Root").and_then(Object::as_reference) {
                if let Ok(cat) = doc.get_dictionary_mut(root_id) {
                    if let Ok(meta_ref) = cat.get(b"Metadata").and_then(Object::as_reference) {
                        cat.remove(b"Metadata");
                        xmp_ref_to_drop = Some(meta_ref);
                        removed.push("XMP Metadata".to_owned());
                    } else if cat.remove(b"Metadata").is_some() {
                        removed.push("XMP Metadata".to_owned());
                    }
                    if cat.remove(b"PieceInfo").is_some() {
                        removed.push("PieceInfo".to_owned());
                    }
                }
            }
            if let Some(meta_ref) = xmp_ref_to_drop {
                doc.objects.remove(&meta_ref);
            }
            for obj in doc.objects.values_mut() {
                if let Object::Dictionary(d) = obj {
                    if d.get(b"Type").ok().and_then(name_opt) == Some("Page") {
                        d.remove(b"PieceInfo");
                    }
                }
            }

            if !set_fields.is_empty() && str_field(input, &["mode"]) != Some("strip") {
                let mut info_dict = lopdf::Dictionary::new();
                for (k, v) in &set_fields {
                    info_dict.set(k.as_bytes(), encode_pdf_text_string(v));
                }
                let info_id = doc.add_object(Object::Dictionary(info_dict));
                doc.trailer.set("Info", Object::Reference(info_id));
            }

            doc.compress();
            let bytes = super::save(&mut doc)?;
            Ok(ToolOutput {
                result: json!({
                    "before": data.len(),
                    "after": bytes.len(),
                    "removed": removed,
                    "previous_metadata": existing,
                    "updated_fields": set_fields.keys().cloned().collect::<Vec<_>>()
                }),
                artifacts: vec![Artifact::new("cleaned.pdf", "application/pdf", bytes)],
                warnings: vec![],
            })
        }
        "flatten-pdf" => flatten_pdf(input, opts),
        _ => Err(ToolError::new(ErrorCode::NotFound, "unknown security slug")),
    }
}

pub(crate) fn decode_pdf_text_string(bytes: &[u8]) -> String {
    if bytes.starts_with(b"\xFE\xFF") && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        String::from_utf16_lossy(&u16s)
    } else if bytes.starts_with(b"\xEF\xBB\xBF") {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

pub(crate) fn encode_pdf_text_string(s: &str) -> Object {
    if s.is_ascii() {
        Object::String(s.as_bytes().to_vec(), StringFormat::Literal)
    } else {
        let mut out = Vec::with_capacity(2 + s.len() * 2);
        out.extend_from_slice(&[0xFE, 0xFF]);
        for u in s.encode_utf16() {
            out.extend_from_slice(&u.to_be_bytes());
        }
        Object::String(out, StringFormat::Hexadecimal)
    }
}

pub(crate) fn read_pdf_metadata(doc: &Document) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let info = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|o| deref_dict(doc, o));
    if let Some(d) = info {
        for (k, v) in d.iter() {
            let key = String::from_utf8_lossy(k).into_owned();
            if let Ok(b) = v.as_str() {
                map.insert(key, decode_pdf_text_string(b));
            }
        }
    }
    map
}

fn collect_metadata_updates(input: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let fields = [
        ("title", "Title"),
        ("author", "Author"),
        ("subject", "Subject"),
        ("keywords", "Keywords"),
        ("creator", "Creator"),
        ("producer", "Producer"),
    ];
    if let Some(obj) = input.get("set").and_then(Value::as_object) {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                let pdf_key = fields
                    .iter()
                    .find(|(lower, _)| *lower == k.to_ascii_lowercase())
                    .map(|(_, p)| (*p).to_owned())
                    .unwrap_or_else(|| k.clone());
                out.insert(pdf_key, s.to_owned());
            }
        }
    }
    for (in_key, pdf_key) in fields {
        if let Some(s) = input.get(in_key).and_then(Value::as_str) {
            out.insert(pdf_key.to_owned(), s.to_owned());
        }
    }
    out
}

fn flatten_pdf(input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let rasterize = bool_or(input, "rasterize", false)
        || matches!(str_field(input, &["mode"]), Some("raster" | "image"));
    let (mut doc, data, was_enc) = super::load_doc(input, opts)?;

    if rasterize {
        let dpi = u64_or(input, "dpi", 150).clamp(36, 300) as u16;
        let clean = if was_enc {
            super::save(&mut doc)?
        } else {
            data
        };
        let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
        let arts = super::render::render_pages(&clean, &pages, dpi, "jpg", 85, None, false)?;
        let mut imgs = Vec::with_capacity(arts.len());
        for a in arts {
            let im = ::image::load_from_memory(&a.bytes)
                .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
            imgs.push(im);
        }
        let pdf_bytes = super::create::images_to_pdf_raw(imgs, 90)?;
        return Ok(ToolOutput {
            result: json!({
                "flattened": true,
                "mode": "raster",
                "pages": pages.len(),
                "dpi": dpi
            }),
            artifacts: vec![Artifact::new("flattened.pdf", "application/pdf", pdf_bytes)],
            warnings: vec![],
        });
    }

    let mut font_ctx = PdfFontContext::new();
    let mut flattened_annots = 0usize;
    let mut flattened_pages = 0usize;
    let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();

    for page_id in page_ids {
        let annot_refs: Vec<ObjectId> = {
            let Ok(pd) = doc.get_dictionary(page_id) else {
                continue;
            };
            match pd.get(b"Annots") {
                Ok(Object::Array(arr)) => {
                    arr.iter().filter_map(|o| o.as_reference().ok()).collect()
                }
                Ok(Object::Reference(rid)) => doc
                    .get_object(*rid)
                    .ok()
                    .and_then(|o| o.as_array().ok())
                    .map(|arr| arr.iter().filter_map(|o| o.as_reference().ok()).collect())
                    .unwrap_or_default(),
                _ => Vec::new(),
            }
        };

        let inline_annots: Vec<lopdf::Dictionary> = {
            let Ok(pd) = doc.get_dictionary(page_id) else {
                continue;
            };
            match pd.get(b"Annots") {
                Ok(Object::Array(arr)) => arr
                    .iter()
                    .filter_map(|o| o.as_dict().ok().cloned())
                    .collect(),
                Ok(Object::Reference(rid)) => doc
                    .get_object(*rid)
                    .ok()
                    .and_then(|o| o.as_array().ok())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|o| o.as_dict().ok().cloned())
                            .collect()
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            }
        };

        let mut annots: Vec<lopdf::Dictionary> = Vec::new();
        for aid in annot_refs {
            if let Ok(d) = doc.get_dictionary(aid) {
                annots.push(d.clone());
            }
        }
        annots.extend(inline_annots);

        if annots.is_empty() {
            continue;
        }

        let mut ops_buf = String::from("\n");
        let mut new_xobjs: Vec<(String, ObjectId)> = Vec::new();
        let mut extra_gs: Vec<(String, f32)> = Vec::new();
        let mut ap_counter = 0usize;

        for annot in &annots {
            let flags = annot
                .get(b"F")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0);
            // Bit 1 = Invisible, Bit 2 = Hidden, Bit 6 = NoView
            if (flags & 1) != 0 || (flags & 2) != 0 || (flags & 32) != 0 {
                continue;
            }
            let rect = parse_rect(annot.get(b"Rect").ok()).unwrap_or([0.0, 0.0, 0.0, 0.0]);
            let [llx, lly, urx, ury] = rect;
            let rw = (urx - llx).abs();
            let rh = (ury - lly).abs();
            if rw <= 0.01 || rh <= 0.01 {
                continue;
            }

            if let Some(ap_stream_id) = resolve_normal_ap(&doc, annot) {
                if let Ok(Object::Stream(ap_s)) = doc.get_object(ap_stream_id) {
                    let ap_dict = ap_s.dict.clone();
                    let bbox = parse_rect(ap_dict.get(b"BBox").ok()).unwrap_or([0.0, 0.0, rw, rh]);
                    let matrix = parse_matrix(ap_dict.get(b"Matrix").ok())
                        .unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
                    let (t_llx, t_lly, t_urx, t_ury) = transform_bbox(bbox, matrix);
                    let bw = (t_urx - t_llx).abs().max(0.001);
                    let bh = (t_ury - t_lly).abs().max(0.001);
                    let sx = rw / bw;
                    let sy = rh / bh;
                    let tx = llx - sx * t_llx;
                    let ty = lly - sy * t_lly;

                    let xname = format!("OmniAP{ap_counter}");
                    ap_counter += 1;
                    new_xobjs.push((xname.clone(), ap_stream_id));
                    ops_buf.push_str(&format!(
                        "q {sx:.6} 0 0 {sy:.6} {tx:.4} {ty:.4} cm /{xname} Do Q\n"
                    ));
                    flattened_annots += 1;
                    continue;
                }
            }

            // Fallback synthesis for AP-less filled widgets / highlights / shapes / text notes.
            let subtype = annot.get(b"Subtype").ok().and_then(name_opt).unwrap_or("");
            let color = parse_annot_color(annot.get(b"C").ok()).unwrap_or([1.0, 0.9, 0.2]);
            match subtype {
                "Highlight" => {
                    extra_gs.push(("GSOmniHL".to_owned(), 0.35));
                    ops_buf.push_str(&format!(
                        "q /GSOmniHL gs {:.3} {:.3} {:.3} rg {llx:.3} {lly:.3} {rw:.3} {rh:.3} re f Q\n",
                        color[0], color[1], color[2]
                    ));
                    flattened_annots += 1;
                }
                "Square" | "Circle" => {
                    ops_buf.push_str(&format!(
                        "q 1.5 w {:.3} {:.3} {:.3} RG {llx:.3} {lly:.3} {rw:.3} {rh:.3} re S Q\n",
                        color[0], color[1], color[2]
                    ));
                    flattened_annots += 1;
                }
                "Widget" | "FreeText" | "Text" => {
                    let val_str = annot
                        .get(b"V")
                        .ok()
                        .or_else(|| annot.get(b"Contents").ok())
                        .and_then(|o| o.as_str().ok())
                        .map(decode_pdf_text_string)
                        .unwrap_or_default();
                    if !val_str.is_empty() {
                        let style = TextStyle {
                            size: (rh * 0.65).clamp(8.0, 14.0),
                            color: [0.07, 0.09, 0.14],
                            ..TextStyle::default()
                        };
                        let text_y = lly + (rh - style.size) * 0.5 + 1.0;
                        ops_buf.push_str(&font_ctx.draw_text_ops(
                            "FOmniFlat",
                            &val_str,
                            llx + 3.0,
                            text_y.max(lly + 2.0),
                            &style,
                            TextAlign::Left,
                            0.0,
                        ));
                        flattened_annots += 1;
                    }
                }
                _ => {}
            }
        }

        if let Ok(pd) = doc.get_dictionary_mut(page_id) {
            pd.remove(b"Annots");
        }

        if !ops_buf.trim().is_empty() {
            if !new_xobjs.is_empty() {
                add_xobjects_to_page(&mut doc, page_id, &new_xobjs);
            }
            for (gs_name, alpha) in extra_gs {
                super::font::ensure_ext_gstate(&mut doc, page_id, &gs_name, alpha);
            }
            if font_ctx.has_used_glyphs() {
                let font_id = font_ctx.embed_sans(&mut doc)?;
                super::font::attach_font_to_page(&mut doc, page_id, "FOmniFlat", font_id);
            }
            doc.add_page_contents(page_id, ops_buf.into_bytes())
                .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            flattened_pages += 1;
        }
    }

    // Remove /AcroForm from Catalog.
    if let Ok(root_id) = doc.trailer.get(b"Root").and_then(Object::as_reference) {
        if let Ok(cat) = doc.get_dictionary_mut(root_id) {
            cat.remove(b"AcroForm");
        }
    }
    // Remove Widget flags or leftover /Parent links safely via prune.
    let bytes = super::save(&mut doc)?;
    Ok(ToolOutput {
        result: json!({
            "flattened": true,
            "mode": "vector",
            "flattened_annotations": flattened_annots,
            "flattened_pages": flattened_pages
        }),
        artifacts: vec![Artifact::new("flattened.pdf", "application/pdf", bytes)],
        warnings: vec![],
    })
}

fn parse_rect(obj: Option<&Object>) -> Option<[f32; 4]> {
    let arr = obj?.as_array().ok()?;
    let vals: Vec<f32> = arr.iter().filter_map(op_float).collect();
    if vals.len() == 4 {
        Some([
            vals[0].min(vals[2]),
            vals[1].min(vals[3]),
            vals[0].max(vals[2]),
            vals[1].max(vals[3]),
        ])
    } else {
        None
    }
}

fn parse_matrix(obj: Option<&Object>) -> Option<[f32; 6]> {
    let arr = obj?.as_array().ok()?;
    let vals: Vec<f32> = arr.iter().filter_map(op_float).collect();
    if vals.len() == 6 {
        Some([vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]])
    } else {
        None
    }
}

fn transform_bbox(bbox: [f32; 4], m: [f32; 6]) -> (f32, f32, f32, f32) {
    let corners = [
        (bbox[0], bbox[1]),
        (bbox[2], bbox[1]),
        (bbox[0], bbox[3]),
        (bbox[2], bbox[3]),
    ];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (x, y) in corners {
        let tx = m[0] * x + m[2] * y + m[4];
        let ty = m[1] * x + m[3] * y + m[5];
        min_x = min_x.min(tx);
        min_y = min_y.min(ty);
        max_x = max_x.max(tx);
        max_y = max_y.max(ty);
    }
    (min_x, min_y, max_x, max_y)
}

fn resolve_normal_ap(doc: &Document, annot: &lopdf::Dictionary) -> Option<ObjectId> {
    let ap_obj = annot.get(b"AP").ok()?;
    let ap_dict = deref_dict(doc, ap_obj)?;
    let n_obj = ap_dict.get(b"N").ok()?;
    match n_obj {
        Object::Reference(id) => match doc.get_object(*id).ok()? {
            Object::Stream(_) => Some(*id),
            Object::Dictionary(states) => {
                let as_name = annot.get(b"AS").ok().and_then(|o| o.as_name().ok());
                if let Some(name) = as_name {
                    if let Ok(sid) = states.get(name).and_then(Object::as_reference) {
                        return Some(sid);
                    }
                }
                states
                    .iter()
                    .find(|(k, _)| k.as_slice() != b"Off")
                    .or_else(|| states.iter().next())
                    .and_then(|(_, v)| v.as_reference().ok())
            }
            _ => None,
        },
        Object::Dictionary(states) => {
            let as_name = annot.get(b"AS").ok().and_then(|o| o.as_name().ok());
            if let Some(name) = as_name {
                if let Ok(sid) = states.get(name).and_then(Object::as_reference) {
                    return Some(sid);
                }
            }
            states
                .iter()
                .find(|(k, _)| k.as_slice() != b"Off")
                .or_else(|| states.iter().next())
                .and_then(|(_, v)| v.as_reference().ok())
        }
        _ => None,
    }
}

fn parse_annot_color(obj: Option<&Object>) -> Option<[f32; 3]> {
    let arr = obj?.as_array().ok()?;
    let vals: Vec<f32> = arr.iter().filter_map(op_float).collect();
    match vals.len() {
        1 => Some([vals[0], vals[0], vals[0]]),
        3 => Some([vals[0], vals[1], vals[2]]),
        4 => {
            let (c, m, y, k) = (vals[0], vals[1], vals[2], vals[3]);
            Some([
                (1.0 - c) * (1.0 - k),
                (1.0 - m) * (1.0 - k),
                (1.0 - y) * (1.0 - k),
            ])
        }
        _ => None,
    }
}

pub(crate) fn add_xobjects_to_page(
    doc: &mut Document,
    page_id: ObjectId,
    items: &[(String, ObjectId)],
) {
    if items.is_empty() {
        return;
    }
    let mut resources = super::merged_page_resources(doc, page_id);
    let mut xobjs = resources
        .get(b"XObject")
        .ok()
        .and_then(|o| deref_dict(doc, o))
        .cloned()
        .unwrap_or_default();
    for (name, id) in items {
        xobjs.set(name.as_bytes(), Object::Reference(*id));
    }
    resources.set("XObject", Object::Dictionary(xobjs));
    if let Ok(pd) = doc.get_dictionary_mut(page_id) {
        pd.set("Resources", Object::Dictionary(resources));
    }
}

// Keep unused imports silent if any helper is used by sibling modules
#[allow(unused)]
fn _unused_crypto_refs() {
    let _ = (effective_box, parse_hex_color, HashSet::<ObjectId>::new());
}
