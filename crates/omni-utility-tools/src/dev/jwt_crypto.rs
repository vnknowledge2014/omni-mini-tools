//! Hashing, HMAC, JWT decode/audit/sign, asymmetric key pairs, SSH keys, TOTP, and random generators.

use crate::common::*;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use omni_utility_core::{effective_now_utc, ErrorCode, ExecuteOptions, Result, ToolError};
use rand::Rng as _;
use serde_json::{json, Map, Value};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};

fn b64url(data: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}

// ---------------------------------------------------------------------------
// Hashes, CRC32 & HMAC
// ---------------------------------------------------------------------------

const ALL_HASH_ALGOS: &[&str] = &[
    "md5", "sha1", "sha256", "sha384", "sha512", "blake3", "crc32",
];

fn hash_bytes(algo: &str, data: &[u8], secret: Option<&[u8]>) -> Result<Vec<u8>> {
    let norm = algo.to_lowercase().replace(['-', '_'], "");
    if let Some(key) = secret {
        return Ok(match norm.as_str() {
            "md5" => {
                let mut m = <Hmac<md5::Md5> as Mac>::new_from_slice(key)
                    .map_err(|_| ToolError::field("secret", "invalid HMAC key"))?;
                m.update(data);
                m.finalize().into_bytes().to_vec()
            }
            "sha1" => {
                let mut m = <Hmac<Sha1> as Mac>::new_from_slice(key)
                    .map_err(|_| ToolError::field("secret", "invalid HMAC key"))?;
                m.update(data);
                m.finalize().into_bytes().to_vec()
            }
            "sha256" => {
                let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key)
                    .map_err(|_| ToolError::field("secret", "invalid HMAC key"))?;
                m.update(data);
                m.finalize().into_bytes().to_vec()
            }
            "sha384" => {
                let mut m = <Hmac<Sha384> as Mac>::new_from_slice(key)
                    .map_err(|_| ToolError::field("secret", "invalid HMAC key"))?;
                m.update(data);
                m.finalize().into_bytes().to_vec()
            }
            "sha512" => {
                let mut m = <Hmac<Sha512> as Mac>::new_from_slice(key)
                    .map_err(|_| ToolError::field("secret", "invalid HMAC key"))?;
                m.update(data);
                m.finalize().into_bytes().to_vec()
            }
            "blake3" => {
                let mut k32 = [0u8; 32];
                if key.len() <= 32 {
                    k32[..key.len()].copy_from_slice(key);
                } else {
                    k32.copy_from_slice(&Sha256::digest(key));
                }
                blake3::keyed_hash(&k32, data).as_bytes().to_vec()
            }
            "crc32" => {
                return Err(ToolError::field("algo", "CRC32 does not support HMAC"));
            }
            other => {
                return Err(ToolError::field(
                    "algo",
                    format!("unsupported algorithm `{other}`"),
                ))
            }
        });
    }

    Ok(match norm.as_str() {
        "md5" => md5::Md5::digest(data).to_vec(),
        "sha1" => Sha1::digest(data).to_vec(),
        "sha256" => Sha256::digest(data).to_vec(),
        "sha384" => Sha384::digest(data).to_vec(),
        "sha512" => Sha512::digest(data).to_vec(),
        "blake3" => blake3::hash(data).as_bytes().to_vec(),
        "crc32" => crc32fast::hash(data).to_be_bytes().to_vec(),
        other => {
            return Err(ToolError::field(
                "algo",
                format!("unsupported algorithm `{other}`"),
            ))
        }
    })
}

pub(super) fn hash_text(input: &Value) -> Result<Value> {
    let algo = str_field(input, &["algo", "algorithm"]).unwrap_or("sha256");
    let data = str_field(input, &["text", "input", "content"])
        .unwrap_or("")
        .as_bytes();
    let secret = str_field(input, &["secret", "hmac_key", "key"]).map(str::as_bytes);
    let all = bool_or(input, "all", false) || algo.eq_ignore_ascii_case("all");
    let expected = str_field(input, &["expected", "checksum", "verify"]);

    if all {
        let mut hashes = Map::new();
        for &a in ALL_HASH_ALGOS {
            if secret.is_some() && a == "crc32" {
                continue;
            }
            let d = hash_bytes(a, data, secret)?;
            hashes.insert(
                a.to_owned(),
                json!({"hex": hex::encode(&d), "base64": b64(&d)}),
            );
        }
        let primary = hash_bytes("sha256", data, secret)?;
        let hex_str = hex::encode(&primary);
        let mut out = json!({
            "hex": hex_str,
            "base64": b64(&primary),
            "algo": "sha256",
            "hmac": secret.is_some(),
            "hashes": hashes
        });
        if let Some(exp) = expected {
            let norm_exp = exp.trim().to_ascii_lowercase();
            let matched = hashes
                .values()
                .any(|v| v.get("hex").and_then(Value::as_str) == Some(norm_exp.as_str()));
            out["matches"] = json!(matched);
        }
        return Ok(out);
    }

    let bytes = hash_bytes(algo, data, secret)?;
    let hex_str = hex::encode(&bytes);
    let mut out = json!({
        "hex": hex_str,
        "base64": b64(&bytes),
        "algo": algo,
        "hmac": secret.is_some()
    });
    if let Some(exp) = expected {
        out["matches"] = json!(ct_eq(
            hex_str.as_bytes(),
            exp.trim().to_ascii_lowercase().as_bytes()
        ));
    }
    Ok(out)
}

pub(super) fn hash_file(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let bytes = bytes(input, opts)?;
    let algo = str_field(input, &["algo", "algorithm"]).unwrap_or("sha256");
    let secret = str_field(input, &["secret", "hmac_key", "key"]).map(str::as_bytes);
    let expected = str_field(input, &["expected", "checksum", "verify"]);

    if bool_or(input, "all", false) || algo.eq_ignore_ascii_case("all") {
        let mut hashes = Map::new();
        for &a in ALL_HASH_ALGOS {
            if secret.is_some() && a == "crc32" {
                continue;
            }
            let d = hash_bytes(a, &bytes, secret)?;
            hashes.insert(
                a.to_owned(),
                json!({"hex": hex::encode(&d), "base64": b64(&d)}),
            );
        }
        let primary = hash_bytes("sha256", &bytes, secret)?;
        let mut out = json!({
            "hex": hex::encode(&primary),
            "base64": b64(&primary),
            "size": bytes.len(),
            "algo": "sha256",
            "hashes": hashes
        });
        if let Some(exp) = expected {
            let norm_exp = exp.trim().to_ascii_lowercase();
            let matched = hashes
                .values()
                .any(|v| v.get("hex").and_then(Value::as_str) == Some(norm_exp.as_str()));
            out["matches"] = json!(matched);
        }
        return Ok(out);
    }

    let digest = hash_bytes(algo, &bytes, secret)?;
    let hex_str = hex::encode(&digest);
    let mut out = json!({
        "hex": hex_str,
        "base64": b64(&digest),
        "size": bytes.len(),
        "algo": algo
    });
    if let Some(exp) = expected {
        out["matches"] = json!(ct_eq(
            hex_str.as_bytes(),
            exp.trim().to_ascii_lowercase().as_bytes()
        ));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// JWT decode, security audit, and sign
// ---------------------------------------------------------------------------

fn strip_bearer(token: &str) -> &str {
    let t = token.trim();
    if t.get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("bearer "))
    {
        t[7..].trim()
    } else {
        t
    }
}

fn decode_jwt_part(s: &str) -> Result<Value> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(s.trim_end_matches('='))
        .map_err(|_| ToolError::new(ErrorCode::DecodeError, "invalid base64url"))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("invalid JSON: {e}")))
}

fn verify_jwt_hmac(alg: &str, signing_input: &str, sig: &str, secret: &str) -> Result<bool> {
    let expected = match alg {
        "HS256" => {
            let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes())
                .map_err(|_| ToolError::new(ErrorCode::Internal, "HMAC key"))?;
            mac.update(signing_input.as_bytes());
            Some(b64url(&mac.finalize().into_bytes()))
        }
        "HS384" => {
            let mut mac = <Hmac<Sha384> as Mac>::new_from_slice(secret.as_bytes())
                .map_err(|_| ToolError::new(ErrorCode::Internal, "HMAC key"))?;
            mac.update(signing_input.as_bytes());
            Some(b64url(&mac.finalize().into_bytes()))
        }
        "HS512" => {
            let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(secret.as_bytes())
                .map_err(|_| ToolError::new(ErrorCode::Internal, "HMAC key"))?;
            mac.update(signing_input.as_bytes());
            Some(b64url(&mac.finalize().into_bytes()))
        }
        _ => None,
    };
    Ok(expected.is_some_and(|exp| ct_eq(sig.trim_end_matches('=').as_bytes(), exp.as_bytes())))
}

fn describe_jwt_claims(payload: &Value) -> Map<String, Value> {
    let known = [
        ("iss", "Issuer — Token issuer"),
        ("sub", "Subject — Subject identifier"),
        ("aud", "Audience — Intended token recipient"),
        ("exp", "Expiration Time — Expiration timestamp (Unix)"),
        ("nbf", "Not Before — Effective start timestamp (Unix)"),
        ("iat", "Issued At — Token issuance timestamp (Unix)"),
        ("jti", "JWT ID — Unique token identifier"),
    ];
    let mut map = Map::new();
    if let Some(obj) = payload.as_object() {
        for (k, desc) in known {
            if obj.contains_key(k) {
                map.insert(k.to_owned(), Value::String(desc.to_owned()));
            }
        }
    }
    map
}

pub(super) fn decode_jwt(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let raw = str_field(input, &["token", "jwt", "text"])
        .ok_or_else(|| ToolError::field("token", "missing JWT"))?;
    let token = strip_bearer(raw);
    let mut parts = token.split('.');
    let header = parts.next().unwrap_or("");
    let payload = parts.next().unwrap_or("");
    let sig = parts.next();
    if parts.next().is_some() || header.is_empty() || payload.is_empty() {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "JWT does not have exactly 3 parts",
        ));
    }
    let header_val = decode_jwt_part(header)?;
    let payload_val = decode_jwt_part(payload)?;
    let now = effective_now_utc(opts).timestamp();
    let exp = payload_val.get("exp").and_then(Value::as_i64);
    let iat = payload_val.get("iat").and_then(Value::as_i64);
    let nbf = payload_val.get("nbf").and_then(Value::as_i64);
    let expired = exp.map(|e| e < now);
    let ttl_remaining = exp.map(|e| e - now);

    let mut result = json!({
        "header": header_val,
        "payload": payload_val,
        "has_signature": sig.is_some_and(|s| !s.is_empty()),
        "expired": expired,
        "ttl_remaining_secs": ttl_remaining,
        "expires_at": exp.and_then(|e| chrono::DateTime::from_timestamp(e, 0)).map(|d| d.to_rfc3339()),
        "issued_at": iat.and_then(|i| chrono::DateTime::from_timestamp(i, 0)).map(|d| d.to_rfc3339()),
        "not_before": nbf.and_then(|n| chrono::DateTime::from_timestamp(n, 0)).map(|d| d.to_rfc3339()),
        "claims_info": describe_jwt_claims(&payload_val)
    });
    if let Some(secret) = str_field(input, &["secret", "key"]) {
        let alg = result["header"]
            .get("alg")
            .and_then(Value::as_str)
            .unwrap_or("");
        let signing_input = format!("{header}.{payload}");
        let valid = match sig.filter(|s| !s.is_empty()) {
            Some(s) => verify_jwt_hmac(alg, &signing_input, s, secret)?,
            None => false,
        };
        result["signature_valid"] = json!(valid);
    }
    Ok(result)
}

pub(super) fn audit_jwt(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let raw = str_field(input, &["token", "jwt", "text"])
        .ok_or_else(|| ToolError::field("token", "missing JWT"))?;
    let token = strip_bearer(raw);
    let parts: Vec<&str> = token.split('.').collect();
    let mut issues: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    if parts.len() != 3 || parts[0].is_empty() || parts[1].is_empty() {
        issues.push("JWT does not have the 3-part header.payload.signature structure".to_owned());
        return Ok(
            json!({"issues": issues, "warnings": warnings, "safe": false, "severity": "critical"}),
        );
    }

    let header = match decode_jwt_part(parts[0]) {
        Ok(v) => v,
        Err(e) => {
            issues.push(format!("Invalid JWT header: {}", e.message));
            Value::Null
        }
    };
    let payload = match decode_jwt_part(parts[1]) {
        Ok(v) => v,
        Err(e) => {
            issues.push(format!("Invalid JWT payload: {}", e.message));
            Value::Null
        }
    };

    let alg = header.get("alg").and_then(Value::as_str).unwrap_or("");
    if alg.is_empty() {
        issues.push("Missing `alg` field in header".to_owned());
    } else if alg.eq_ignore_ascii_case("none") {
        issues.push("alg=none rejected (allows forging unsigned tokens)".to_owned());
    }
    if header.get("jku").is_some() || header.get("x5u").is_some() {
        issues.push("Header contains `jku`/`x5u` (risk of SSRF / key injection)".to_owned());
    }
    if header.get("jwk").is_some() {
        warnings
            .push("Header embeds `jwk` directly — trust only if kid/key is allowlisted".to_owned());
    }
    if parts[2].is_empty() {
        issues.push("missing signature".to_owned());
    }

    let now = effective_now_utc(opts).timestamp();
    if payload.get("exp").is_none() {
        issues.push("missing exp (token does not expire automatically)".to_owned());
    } else if let Some(exp) = payload.get("exp").and_then(Value::as_i64) {
        if exp < now {
            issues.push("expired".to_owned());
        } else if let Some(iat) = payload.get("iat").and_then(Value::as_i64) {
            if exp - iat > 30 * 86_400 {
                warnings.push("TTL exceeds 30 days".to_owned());
            }
        }
    }
    if let Some(nbf) = payload.get("nbf").and_then(Value::as_i64) {
        if nbf > now {
            warnings.push("Token is not yet valid (`nbf` is in the future)".to_owned());
        }
    }
    if payload.get("iat").is_none() {
        warnings.push("Missing `iat` (issued-at timestamp)".to_owned());
    }
    if payload.get("iss").is_none() {
        warnings.push("Missing `iss` (issuer)".to_owned());
    }
    if payload.get("aud").is_none() {
        warnings.push("Missing `aud` (audience)".to_owned());
    }

    if let Some(obj) = payload.as_object() {
        for k in obj.keys() {
            let kl = k.to_ascii_lowercase();
            if matches!(
                kl.as_str(),
                "password"
                    | "passwd"
                    | "secret"
                    | "api_key"
                    | "apikey"
                    | "private_key"
                    | "national_id"
                    | "ssn"
            ) {
                issues.push(format!(
                    "Payload contains sensitive key `{k}` (JWT is Base64-encoded, not encrypted)"
                ));
            }
        }
    }

    let mut sig_valid: Option<bool> = None;
    if let Some(secret) = str_field(input, &["secret", "key"]) {
        if secret.len() < 16 {
            warnings.push(
                "HMAC secret is short (< 16 characters) and vulnerable to brute-force".to_owned(),
            );
        }
        if matches!(
            secret.to_ascii_lowercase().as_str(),
            "secret" | "s3cr3t" | "123456" | "password"
        ) {
            issues.push("Secret is in the common weak-password list".to_owned());
        }
        let valid = !parts[2].is_empty()
            && verify_jwt_hmac(alg, &format!("{}.{}", parts[0], parts[1]), parts[2], secret)?;
        sig_valid = Some(valid);
        if !valid {
            issues.push("HMAC signature does not match secret".to_owned());
        }
    }

    let severity = if !issues.is_empty() {
        "high"
    } else if !warnings.is_empty() {
        "medium"
    } else {
        "low"
    };
    Ok(json!({
        "issues": issues,
        "warnings": warnings,
        "safe": issues.is_empty(),
        "severity": severity,
        "signature_valid": sig_valid,
        "header": header,
        "payload": payload
    }))
}

pub(super) fn sign_jwt(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let secret = str_field(input, &["secret", "key"])
        .ok_or_else(|| ToolError::field("secret", "missing secret"))?;
    let now = effective_now_utc(opts).timestamp();

    let mut claims = if let Some(p) = input.get("payload").or_else(|| input.get("claims")) {
        if let Some(s) = p.as_str() {
            serde_json::from_str::<Value>(s)
                .map_err(|e| ToolError::field("payload", format!("invalid JSON payload: {e}")))?
        } else {
            p.clone()
        }
    } else {
        json!({"sub": "user", "iat": now})
    };

    if let Some(exp_secs) = input
        .get("exp_secs")
        .or_else(|| input.get("ttl"))
        .and_then(Value::as_i64)
    {
        if let Some(obj) = claims.as_object_mut() {
            obj.entry("iat".to_owned()).or_insert_with(|| json!(now));
            obj.entry("exp".to_owned())
                .or_insert_with(|| json!(now + exp_secs));
        }
    }

    let alg_str = str_field(input, &["alg", "algorithm"])
        .unwrap_or("HS256")
        .to_ascii_uppercase();
    let alg = match alg_str.as_str() {
        "HS256" => jsonwebtoken::Algorithm::HS256,
        "HS384" => jsonwebtoken::Algorithm::HS384,
        "HS512" => jsonwebtoken::Algorithm::HS512,
        other => {
            return Err(ToolError::field(
                "alg",
                format!("unsupported JWT algorithm `{other}`"),
            ))
        }
    };

    let mut header = jsonwebtoken::Header::new(alg);
    if let Some(kid) = str_field(input, &["kid"]) {
        header.kid = Some(kid.to_owned());
    }

    let token = jsonwebtoken::encode(
        &header,
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;

    Ok(json!({
        "token": token,
        "alg": alg_str,
        "header": json!({"typ": "JWT", "alg": alg_str, "kid": header.kid}),
        "payload": claims
    }))
}

// ---------------------------------------------------------------------------
// Asymmetric Key Pairs (Ed25519 / P-256 / P-384 / RSA) & SSH Keys
// ---------------------------------------------------------------------------

fn encode_pem(label: &str, der: &[u8]) -> String {
    let encoded = b64(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in encoded.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----\n"));
    out
}

pub(super) fn generate_keypair(input: &Value) -> Result<Value> {
    let alg = str_field(input, &["alg", "algorithm", "type", "curve"])
        .unwrap_or("ed25519")
        .to_ascii_lowercase();
    let mut csprng = rsa::rand_core::OsRng;

    match alg.as_str() {
        "ed25519" | "eddsa" => {
            use ed25519_dalek::SigningKey;
            let key = SigningKey::generate(&mut csprng);
            let priv_bytes = key.to_bytes();
            let pub_bytes = key.verifying_key().to_bytes();

            // RFC 8410 Ed25519 PKCS#8 v1 & SPKI DER
            const ED25519_PKCS8_PREFIX: [u8; 16] = [
                0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22,
                0x04, 0x20,
            ];
            const ED25519_SPKI_PREFIX: [u8; 12] = [
                0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
            ];
            let mut pkcs8_der = Vec::with_capacity(48);
            pkcs8_der.extend_from_slice(&ED25519_PKCS8_PREFIX);
            pkcs8_der.extend_from_slice(&priv_bytes);

            let mut spki_der = Vec::with_capacity(44);
            spki_der.extend_from_slice(&ED25519_SPKI_PREFIX);
            spki_der.extend_from_slice(&pub_bytes);

            let priv_pem = encode_pem("PRIVATE KEY", &pkcs8_der);
            let pub_pem = encode_pem("PUBLIC KEY", &spki_der);
            let pub_jwk = json!({"kty": "OKP", "crv": "Ed25519", "x": b64url(&pub_bytes)});
            let priv_jwk = json!({"kty": "OKP", "crv": "Ed25519", "x": b64url(&pub_bytes), "d": b64url(&priv_bytes)});

            Ok(json!({
                "algorithm": "Ed25519",
                "private_key": priv_pem,
                "public_key": pub_pem,
                "private_key_pem": priv_pem,
                "public_key_pem": pub_pem,
                "private_jwk": priv_jwk,
                "public_jwk": pub_jwk,
                "private_hex": hex::encode(priv_bytes),
                "public_hex": hex::encode(pub_bytes)
            }))
        }
        "ecdsa" | "p256" | "p-256" | "es256" | "secp256r1" => {
            use p256::elliptic_curve::sec1::ToEncodedPoint as _;
            use p256::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
            let sk = p256::SecretKey::random(&mut csprng);
            let pk = sk.public_key();
            let priv_pem = sk
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?
                .to_string();
            let pub_pem = pk
                .to_public_key_pem(LineEnding::LF)
                .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
            let pt = pk.to_encoded_point(false);
            let x = b64url(
                pt.x()
                    .ok_or_else(|| ToolError::new(ErrorCode::Internal, "ec x"))?,
            );
            let y = b64url(
                pt.y()
                    .ok_or_else(|| ToolError::new(ErrorCode::Internal, "ec y"))?,
            );
            let d = b64url(&sk.to_bytes());
            Ok(json!({
                "algorithm": "ECDSA P-256",
                "curve": "P-256",
                "private_key": priv_pem,
                "public_key": pub_pem,
                "private_key_pem": priv_pem,
                "public_key_pem": pub_pem,
                "public_jwk": {"kty": "EC", "crv": "P-256", "x": x, "y": y},
                "private_jwk": {"kty": "EC", "crv": "P-256", "x": x, "y": y, "d": d}
            }))
        }
        "p384" | "p-384" | "es384" | "secp384r1" => {
            use p384::elliptic_curve::sec1::ToEncodedPoint as _;
            use p384::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
            let sk = p384::SecretKey::random(&mut csprng);
            let pk = sk.public_key();
            let priv_pem = sk
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?
                .to_string();
            let pub_pem = pk
                .to_public_key_pem(LineEnding::LF)
                .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
            let pt = pk.to_encoded_point(false);
            let x = b64url(
                pt.x()
                    .ok_or_else(|| ToolError::new(ErrorCode::Internal, "ec x"))?,
            );
            let y = b64url(
                pt.y()
                    .ok_or_else(|| ToolError::new(ErrorCode::Internal, "ec y"))?,
            );
            let d = b64url(&sk.to_bytes());
            Ok(json!({
                "algorithm": "ECDSA P-384",
                "curve": "P-384",
                "private_key": priv_pem,
                "public_key": pub_pem,
                "private_key_pem": priv_pem,
                "public_key_pem": pub_pem,
                "public_jwk": {"kty": "EC", "crv": "P-384", "x": x, "y": y},
                "private_jwk": {"kty": "EC", "crv": "P-384", "x": x, "y": y, "d": d}
            }))
        }
        "rsa" | "rs256" => generate_rsa(input),
        other => Err(ToolError::field(
            "alg",
            format!("unsupported key algorithm `{other}` (ed25519, p256, p384, rsa)"),
        )),
    }
}

pub(super) fn generate_rsa(input: &Value) -> Result<Value> {
    use rsa::pkcs8::{EncodePrivateKey, EncodePublicKey};
    use rsa::traits::{PrivateKeyParts as _, PublicKeyParts as _};

    let bits = u64_or(input, "bits", 2048).clamp(1024, 4096) as usize;
    let mut rng = rsa::rand_core::OsRng;
    let mut key = rsa::RsaPrivateKey::new(&mut rng, bits)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
    let _ = key.precompute();

    let private = key
        .to_pkcs8_pem(rsa::pkcs8::LineEnding::LF)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?
        .to_string();
    let public = key
        .to_public_key()
        .to_public_key_pem(rsa::pkcs8::LineEnding::LF)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;

    let n = b64url(&key.n().to_bytes_be());
    let e = b64url(&key.e().to_bytes_be());
    let d = b64url(&key.d().to_bytes_be());
    let primes = key.primes();
    let p = primes
        .first()
        .map(|v| b64url(&v.to_bytes_be()))
        .unwrap_or_default();
    let q = primes
        .get(1)
        .map(|v| b64url(&v.to_bytes_be()))
        .unwrap_or_default();
    let dp = key
        .dp()
        .map(|v| b64url(&v.to_bytes_be()))
        .unwrap_or_default();
    let dq = key
        .dq()
        .map(|v| b64url(&v.to_bytes_be()))
        .unwrap_or_default();
    let qi = key
        .crt_coefficient()
        .map(|v| b64url(&v.to_bytes_be()))
        .unwrap_or_default();

    let pub_jwk = json!({"kty": "RSA", "n": n, "e": e});
    let priv_jwk = json!({
        "kty": "RSA", "n": n, "e": e, "d": d,
        "p": p, "q": q, "dp": dp, "dq": dq, "qi": qi
    });

    Ok(json!({
        "algorithm": "RSA",
        "private_key": private,
        "public_key": public,
        "private_key_pem": private,
        "public_key_pem": public,
        "public_jwk": pub_jwk,
        "private_jwk": priv_jwk,
        "bits": bits
    }))
}

pub(super) fn generate_ssh(input: &Value) -> Result<Value> {
    use ssh_key::{rand_core::OsRng, HashAlg, PrivateKey};

    let alg = str_field(input, &["alg", "algorithm", "type"])
        .unwrap_or("ed25519")
        .to_ascii_lowercase();
    let comment = str_field(input, &["comment", "label"]).unwrap_or("");

    let mut key = match alg.as_str() {
        "ed25519" => PrivateKey::random(&mut OsRng, ssh_key::Algorithm::Ed25519)
            .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?,
        "rsa" => {
            let bits = u64_or(input, "bits", 2048).clamp(2048, 4096) as usize;
            let mut rng = rsa::rand_core::OsRng;
            let rsa_priv = rsa::RsaPrivateKey::new(&mut rng, bits)
                .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
            let kp = ssh_key::private::RsaKeypair::try_from(&rsa_priv)
                .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
            PrivateKey::from(kp)
        }
        other => {
            return Err(ToolError::field(
                "alg",
                format!("unsupported SSH algorithm `{other}` (ed25519, rsa)"),
            ))
        }
    };

    if !comment.is_empty() {
        key.set_comment(comment);
    }

    let private = key
        .to_openssh(ssh_key::LineEnding::LF)
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?
        .to_string();
    let public = key
        .public_key()
        .to_openssh()
        .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?;
    let fp = key.public_key().fingerprint(HashAlg::Sha256);
    let md5_raw = md5::Md5::digest(
        key.public_key()
            .to_bytes()
            .map_err(|e| ToolError::new(ErrorCode::Internal, e.to_string()))?,
    );
    let fp_md5 = md5_raw
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":");

    Ok(json!({
        "algorithm": alg,
        "private_key": private,
        "public_key": public,
        "fingerprint_sha256": fp.to_string(),
        "fingerprint_md5": format!("MD5:{fp_md5}"),
        "randomart": fp.to_randomart(&format!("[{}]", alg.to_ascii_uppercase())).to_string()
    }))
}

// ---------------------------------------------------------------------------
// Random generators (string, secret, NanoID, UUID, base64, hex)
// ---------------------------------------------------------------------------

pub(super) fn random_tool(slug: &str, input: &Value) -> Result<Value> {
    let mut rng = rand::rng();
    let count = u64_or(input, "count", 1).clamp(1, 1000) as usize;

    match slug {
        "uuid-generator" => {
            let v = str_field(input, &["version"]).unwrap_or("v4");
            let upper = bool_or(input, "uppercase", false);
            let hyphens = bool_or(input, "hyphens", true);
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let u = if v == "v7" {
                    uuid::Uuid::now_v7()
                } else {
                    uuid::Uuid::new_v4()
                };
                let mut s = if hyphens {
                    u.hyphenated().to_string()
                } else {
                    u.simple().to_string()
                };
                if upper {
                    s = s.to_ascii_uppercase();
                }
                items.push(s);
            }
            if count == 1 {
                Ok(json!({"uuid": items[0], "version": v}))
            } else {
                Ok(json!({"uuid": items[0], "items": items, "count": count, "version": v}))
            }
        }
        "random-base64" => {
            let len = u64_or(input, "length", 32).clamp(1, 4096) as usize;
            let url_safe = bool_or(input, "url_safe", false);
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let mut bytes = vec![0u8; len];
                rng.fill(&mut bytes[..]);
                let s = if url_safe {
                    b64url(&bytes)
                } else {
                    b64(&bytes)
                };
                items.push(s);
            }
            Ok(json!({"value": items[0], "items": items, "length": len}))
        }
        "random-hex" => {
            let len = u64_or(input, "length", 32).clamp(1, 4096) as usize;
            let upper = bool_or(input, "uppercase", false);
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let mut bytes = vec![0u8; len];
                rng.fill(&mut bytes[..]);
                let mut s = hex::encode(bytes);
                if upper {
                    s = s.to_ascii_uppercase();
                }
                items.push(s);
            }
            Ok(json!({"value": items[0], "items": items, "length": len}))
        }
        "nanoid-generator" => {
            let len = u64_or(input, "length", 21).clamp(1, 4096) as usize;
            let custom = str_field(input, &["alphabet"]);
            let alphabet: Vec<char> = custom
                .unwrap_or("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-")
                .chars()
                .collect();
            if alphabet.is_empty() {
                return Err(ToolError::field("alphabet", "alphabet must not be empty"));
            }
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let s: String = (0..len)
                    .map(|_| alphabet[rng.random_range(0..alphabet.len())])
                    .collect();
                items.push(s);
            }
            Ok(json!({"value": items[0], "items": items, "length": len}))
        }
        "secret-key-generator" => {
            let preset = str_field(input, &["preset", "type"])
                .unwrap_or("api")
                .to_ascii_lowercase();
            let default_bytes = match preset.as_str() {
                "jwt" | "hmac" | "aes256" => 32,
                "webhook" => 24,
                _ => 32,
            };
            let byte_len = u64_or(input, "length", default_bytes).clamp(8, 512) as usize;
            let fmt = str_field(input, &["format"])
                .unwrap_or("base64url")
                .to_ascii_lowercase();
            let prefix = str_field(input, &["prefix"]).unwrap_or("");
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let mut bytes = vec![0u8; byte_len];
                rng.fill(&mut bytes[..]);
                let raw = match fmt.as_str() {
                    "hex" => hex::encode(&bytes),
                    "base64" => b64(&bytes),
                    _ => b64url(&bytes),
                };
                items.push(format!("{prefix}{raw}"));
            }
            Ok(
                json!({"value": items[0], "items": items, "length": items[0].len(), "preset": preset, "format": fmt}),
            )
        }
        _ => {
            // random-string-generator
            let len = u64_or(input, "length", 32).clamp(1, 4096) as usize;
            let mut pool = String::new();
            if let Some(custom) = str_field(input, &["alphabet"]) {
                pool.push_str(custom);
            } else {
                if bool_or(input, "upper", true) {
                    pool.push_str("ABCDEFGHIJKLMNOPQRSTUVWXYZ");
                }
                if bool_or(input, "lower", true) {
                    pool.push_str("abcdefghijklmnopqrstuvwxyz");
                }
                if bool_or(input, "digits", true) {
                    pool.push_str("0123456789");
                }
                if bool_or(input, "symbols", true) {
                    pool.push_str("!@#$%^&*-_=+");
                }
                if bool_or(input, "exclude_ambiguous", false) {
                    pool.retain(|c| !matches!(c, '0' | 'O' | 'o' | '1' | 'l' | 'I'));
                }
            }
            let chars: Vec<char> = pool.chars().collect();
            if chars.is_empty() {
                return Err(ToolError::field(
                    "alphabet",
                    "at least 1 character group is required",
                ));
            }
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                let s: String = (0..len)
                    .map(|_| chars[rng.random_range(0..chars.len())])
                    .collect();
                items.push(s);
            }
            Ok(json!({"value": items[0], "items": items, "length": len}))
        }
    }
}

// ---------------------------------------------------------------------------
// TOTP RFC 6238 (`otpauth://` URI, SHA1/SHA256/SHA512, random secret, window)
// ---------------------------------------------------------------------------

fn totp_code(
    secret_b32: &str,
    time: u64,
    digits: u32,
    step: u64,
    alg: &str,
) -> Result<(String, u64)> {
    if step == 0 {
        return Err(ToolError::field("period", "period must be > 0"));
    }
    if !(1..=9).contains(&digits) {
        return Err(ToolError::field("digits", "digits must be in 1..=9"));
    }
    let cleaned = secret_b32.trim().replace(' ', "").to_ascii_uppercase();
    if cleaned.is_empty() {
        return Err(ToolError::field("secret", "missing base32 secret"));
    }
    let secret = data_encoding::BASE32_NOPAD
        .decode(cleaned.trim_end_matches('=').as_bytes())
        .map_err(|_| ToolError::field("secret", "invalid base32"))?;
    if secret.is_empty() {
        return Err(ToolError::field("secret", "empty base32 secret"));
    }
    let counter = time / step;
    let hash: Vec<u8> = match alg.to_ascii_uppercase().as_str() {
        "SHA256" => {
            let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&secret)
                .map_err(|_| ToolError::new(ErrorCode::Internal, "HMAC key"))?;
            mac.update(&counter.to_be_bytes());
            mac.finalize().into_bytes().to_vec()
        }
        "SHA512" => {
            let mut mac = <Hmac<Sha512> as Mac>::new_from_slice(&secret)
                .map_err(|_| ToolError::new(ErrorCode::Internal, "HMAC key"))?;
            mac.update(&counter.to_be_bytes());
            mac.finalize().into_bytes().to_vec()
        }
        "SHA1" | "" => {
            let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(&secret)
                .map_err(|_| ToolError::new(ErrorCode::Internal, "HMAC key"))?;
            mac.update(&counter.to_be_bytes());
            mac.finalize().into_bytes().to_vec()
        }
        other => {
            return Err(ToolError::field(
                "algorithm",
                format!("unsupported TOTP algorithm `{other}`"),
            ))
        }
    };
    let off = (hash[hash.len() - 1] & 0x0f) as usize;
    let code = ((u32::from(hash[off]) & 0x7f) << 24)
        | (u32::from(hash[off + 1]) << 16)
        | (u32::from(hash[off + 2]) << 8)
        | u32::from(hash[off + 3]);
    let modulo = 10u32.pow(digits);
    Ok((
        format!("{:0width$}", code % modulo, width = digits as usize),
        step - time % step,
    ))
}

pub(super) fn totp_tool(input: &Value, opts: &ExecuteOptions) -> Result<Value> {
    let mut secret_str = str_field(input, &["uri", "otpauth", "secret"]).map(ToOwned::to_owned);
    let mut issuer = str_field(input, &["issuer"])
        .unwrap_or("Omni Utility")
        .to_owned();
    let mut account = str_field(input, &["account", "label"])
        .unwrap_or("user@example.com")
        .to_owned();
    let mut digits = u64_or(input, "digits", 6) as u32;
    let mut step = u64_or(input, "period", 30);
    let mut alg = str_field(input, &["algorithm", "algo"])
        .unwrap_or("SHA1")
        .to_ascii_uppercase();

    if let Some(raw) = &secret_str {
        if raw.trim().starts_with("otpauth://") {
            let parsed = url::Url::parse(raw.trim())
                .map_err(|e| ToolError::field("secret", format!("invalid otpauth URI: {e}")))?;
            if parsed.host_str() != Some("totp") {
                return Err(ToolError::field(
                    "secret",
                    "only otpauth://totp/... is supported",
                ));
            }
            let path = percent_encoding::percent_decode_str(parsed.path().trim_start_matches('/'))
                .decode_utf8_lossy()
                .into_owned();
            if let Some((iss, acc)) = path.split_once(':') {
                if !iss.is_empty() {
                    issuer = iss.to_owned();
                }
                if !acc.is_empty() {
                    account = acc.to_owned();
                }
            } else if !path.is_empty() {
                account = path;
            }
            let mut extracted_secret = None;
            for (k, v) in parsed.query_pairs() {
                match k.as_ref() {
                    "secret" => extracted_secret = Some(v.into_owned()),
                    "issuer" => issuer = v.into_owned(),
                    "algorithm" => alg = v.into_owned().to_ascii_uppercase(),
                    "digits" => {
                        if let Ok(d) = v.parse::<u32>() {
                            digits = d;
                        }
                    }
                    "period" => {
                        if let Ok(p) = v.parse::<u64>() {
                            step = p;
                        }
                    }
                    _ => {}
                }
            }
            secret_str = extracted_secret;
        }
    }

    let secret = if bool_or(input, "generate", false) || secret_str.is_none() {
        if bool_or(input, "generate", false) {
            let mut bytes = [0u8; 20];
            rand::rng().fill(&mut bytes);
            data_encoding::BASE32_NOPAD.encode(&bytes)
        } else {
            return Err(ToolError::field("secret", "missing base32 secret"));
        }
    } else {
        secret_str.unwrap_or_default()
    };

    let time = u64_or(
        input,
        "time",
        effective_now_utc(opts).timestamp().max(0) as u64,
    );
    let (code, remain) = totp_code(&secret, time, digits, step, &alg)?;
    let (prev_code, _) = totp_code(&secret, time.saturating_sub(step), digits, step, &alg)?;
    let (next_code, _) = totp_code(&secret, time.saturating_add(step), digits, step, &alg)?;

    let label_enc = percent_encoding::utf8_percent_encode(
        &format!("{issuer}:{account}"),
        percent_encoding::NON_ALPHANUMERIC,
    )
    .to_string();
    let iss_enc =
        percent_encoding::utf8_percent_encode(&issuer, percent_encoding::NON_ALPHANUMERIC)
            .to_string();
    let otpauth_uri = format!(
        "otpauth://totp/{label_enc}?secret={}&issuer={iss_enc}&algorithm={alg}&digits={digits}&period={step}",
        secret.trim().replace(' ', "").to_ascii_uppercase()
    );

    Ok(json!({
        "code": code,
        "prev_code": prev_code,
        "next_code": next_code,
        "remaining": remain,
        "period": step,
        "digits": digits,
        "algorithm": alg,
        "secret": secret.trim().to_ascii_uppercase(),
        "otpauth_uri": otpauth_uri
    }))
}
