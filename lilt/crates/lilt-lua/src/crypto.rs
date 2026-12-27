//! The `host.crypto` spec-table implementation (local primitives only).
//!
//! Supported: md5, sha1, sha256, hmac (md5/sha1/sha256), base64,
//! base64_decode, xor, zlib_deflate, zlib_inflate, AES-128/192/256 CBC/ECB
//! (PKCS7), and RSA modular exponentiation. KRC is not implemented and returns
//! an explicit unsupported-operation error.

use crate::md5::{hmac_md5, md5_hex};
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyInit, KeyIvInit, block_padding::Pkcs7};
use aes::{Aes128, Aes192, Aes256};
use cbc::{Decryptor, Encryptor};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use hmac::{Hmac, Mac};
use mlua::{Table, Value};
use num_bigint::BigUint;
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::io::{Read, Write};

const MAX_CRYPTO_BYTES: usize = 8 * 1024 * 1024;

fn field_bytes(spec: &Table, key: &str) -> Result<Option<Vec<u8>>, String> {
    let value: Value = spec
        .get(key)
        .map_err(|error| format!("invalid field `{key}`: {error}"))?;
    match value {
        Value::Nil => Ok(None),
        Value::String(text) => Ok(Some(text.as_bytes().to_vec())),
        _ => Err(format!("field `{key}` must be a string")),
    }
}

fn field_string(spec: &Table, key: &str) -> Result<Option<String>, String> {
    match field_bytes(spec, key)? {
        None => Ok(None),
        Some(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| format!("field `{key}` must be UTF-8 text")),
    }
}

fn input_bytes(spec: &Table) -> Result<Vec<u8>, String> {
    if let Some(bytes) = field_bytes(spec, "text")? {
        return Ok(bytes);
    }
    field_bytes(spec, "input")?.ok_or_else(|| "missing `text` (or `input`)".into())
}

fn normalized_name(value: &str) -> String {
    value
        .chars()
        .filter(|c| *c != '-' && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let first = chunk[0];
        let second = *chunk.get(1).unwrap_or(&0);
        let third = *chunk.get(2).unwrap_or(&0);
        output.push(ALPHABET[(first >> 2) as usize] as char);
        output.push(ALPHABET[(((first & 0x03) << 4) | (second >> 4)) as usize] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[(third & 0x3f) as usize] as char);
        } else {
            output.push('=');
        }
    }
    output
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub(crate) fn base64_decode(text: &[u8]) -> Result<Vec<u8>, String> {
    let mut cleaned: Vec<u8> = text
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if cleaned.len() % 4 == 1 {
        return Err("invalid base64 length".into());
    }
    while !cleaned.len().is_multiple_of(4) {
        cleaned.push(b'=');
    }
    let groups = cleaned.len() / 4;
    let mut output = Vec::with_capacity(groups * 3);
    for (group_index, chunk) in cleaned.as_chunks::<4>().0.iter().enumerate() {
        let has_padding = chunk[2] == b'=' || chunk[3] == b'=';
        if has_padding && group_index + 1 != groups {
            return Err("base64 padding is only allowed at the end".into());
        }
        let a = base64_value(chunk[0]).ok_or("invalid base64 character")?;
        let b = base64_value(chunk[1]).ok_or("invalid base64 character")?;
        output.push((a << 2) | (b >> 4));
        if chunk[2] == b'=' {
            if chunk[3] != b'=' {
                return Err("invalid base64 padding".into());
            }
            if b & 0x0f != 0 {
                return Err("non-zero base64 padding bits".into());
            }
            continue;
        }
        let c = base64_value(chunk[2]).ok_or("invalid base64 character")?;
        output.push(((b & 0x0f) << 4) | (c >> 2));
        if chunk[3] == b'=' {
            if c & 0x03 != 0 {
                return Err("non-zero base64 padding bits".into());
            }
            continue;
        }
        let d = base64_value(chunk[3]).ok_or("invalid base64 character")?;
        output.push(((c & 0x03) << 6) | d);
    }
    Ok(output)
}

fn hmac_sha1(key: &[u8], data: &[u8]) -> Result<String, String> {
    let mut mac =
        <Hmac<Sha1> as Mac>::new_from_slice(key).map_err(|_| "invalid HMAC key".to_string())?;
    mac.update(data);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Result<String, String> {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(key).map_err(|_| "invalid HMAC key".to_string())?;
    mac.update(data);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

fn invalid_aes(message: impl Into<String>) -> String {
    format!("AES: {}", message.into())
}

fn aes_cbc_encrypt(key: &[u8], iv: &[u8], input: &[u8]) -> Result<Vec<u8>, String> {
    if iv.len() != 16 {
        return Err(invalid_aes("CBC requires a 16-byte IV"));
    }
    match key.len() {
        16 => {
            let key: [u8; 16] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let iv: [u8; 16] = iv.try_into().map_err(|_| invalid_aes("invalid IV"))?;
            let cipher = Encryptor::<Aes128>::new(&key.into(), &iv.into());
            Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(input))
        }
        24 => {
            let key: [u8; 24] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let iv: [u8; 16] = iv.try_into().map_err(|_| invalid_aes("invalid IV"))?;
            let cipher = Encryptor::<Aes192>::new(&key.into(), &iv.into());
            Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(input))
        }
        32 => {
            let key: [u8; 32] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let iv: [u8; 16] = iv.try_into().map_err(|_| invalid_aes("invalid IV"))?;
            let cipher = Encryptor::<Aes256>::new(&key.into(), &iv.into());
            Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(input))
        }
        _ => Err(invalid_aes("CBC key must be 16, 24 or 32 bytes")),
    }
}

fn aes_cbc_decrypt(key: &[u8], iv: &[u8], input: &[u8]) -> Result<Vec<u8>, String> {
    if iv.len() != 16 {
        return Err(invalid_aes("CBC requires a 16-byte IV"));
    }
    match key.len() {
        16 => {
            let key: [u8; 16] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let iv: [u8; 16] = iv.try_into().map_err(|_| invalid_aes("invalid IV"))?;
            let cipher = Decryptor::<Aes128>::new(&key.into(), &iv.into());
            cipher
                .decrypt_padded_vec_mut::<Pkcs7>(input)
                .map_err(|_| invalid_aes("invalid ciphertext or PKCS7 padding"))
        }
        24 => {
            let key: [u8; 24] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let iv: [u8; 16] = iv.try_into().map_err(|_| invalid_aes("invalid IV"))?;
            let cipher = Decryptor::<Aes192>::new(&key.into(), &iv.into());
            cipher
                .decrypt_padded_vec_mut::<Pkcs7>(input)
                .map_err(|_| invalid_aes("invalid ciphertext or PKCS7 padding"))
        }
        32 => {
            let key: [u8; 32] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let iv: [u8; 16] = iv.try_into().map_err(|_| invalid_aes("invalid IV"))?;
            let cipher = Decryptor::<Aes256>::new(&key.into(), &iv.into());
            cipher
                .decrypt_padded_vec_mut::<Pkcs7>(input)
                .map_err(|_| invalid_aes("invalid ciphertext or PKCS7 padding"))
        }
        _ => Err(invalid_aes("CBC key must be 16, 24 or 32 bytes")),
    }
}

fn aes_ecb_encrypt(key: &[u8], input: &[u8]) -> Result<Vec<u8>, String> {
    match key.len() {
        16 => {
            let key: [u8; 16] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let cipher = Aes128::new(&key.into());
            Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(input))
        }
        24 => {
            let key: [u8; 24] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let cipher = Aes192::new(&key.into());
            Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(input))
        }
        32 => {
            let key: [u8; 32] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let cipher = Aes256::new(&key.into());
            Ok(cipher.encrypt_padded_vec_mut::<Pkcs7>(input))
        }
        _ => Err(invalid_aes("ECB key must be 16, 24 or 32 bytes")),
    }
}

fn aes_ecb_decrypt(key: &[u8], input: &[u8]) -> Result<Vec<u8>, String> {
    match key.len() {
        16 => {
            let key: [u8; 16] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let cipher = Aes128::new(&key.into());
            cipher
                .decrypt_padded_vec_mut::<Pkcs7>(input)
                .map_err(|_| invalid_aes("invalid ciphertext or PKCS7 padding"))
        }
        24 => {
            let key: [u8; 24] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let cipher = Aes192::new(&key.into());
            cipher
                .decrypt_padded_vec_mut::<Pkcs7>(input)
                .map_err(|_| invalid_aes("invalid ciphertext or PKCS7 padding"))
        }
        32 => {
            let key: [u8; 32] = key.try_into().map_err(|_| invalid_aes("invalid key"))?;
            let cipher = Aes256::new(&key.into());
            cipher
                .decrypt_padded_vec_mut::<Pkcs7>(input)
                .map_err(|_| invalid_aes("invalid ciphertext or PKCS7 padding"))
        }
        _ => Err(invalid_aes("ECB key must be 16, 24 or 32 bytes")),
    }
}

fn encrypted_encoding(spec: &Table) -> Result<String, String> {
    Ok(field_string(spec, "encoding")?.unwrap_or_else(|| "base64".into()))
}

fn encode_ciphertext(data: &[u8], encoding: &str) -> Vec<u8> {
    if encoding.eq_ignore_ascii_case("hex") {
        hex::encode(data).into_bytes()
    } else {
        base64_encode(data).into_bytes()
    }
}

fn decode_ciphertext(input: &[u8], encoding: &str) -> Result<Vec<u8>, String> {
    if encoding.eq_ignore_ascii_case("hex") {
        hex::decode(input).map_err(|_| "invalid hex ciphertext".to_string())
    } else {
        base64_decode(input)
    }
}

fn aes(spec: &Table) -> Result<Vec<u8>, String> {
    let input = input_bytes(spec)?;
    let key = field_bytes(spec, "key")?.ok_or_else(|| "missing `key`".to_string())?;
    let mode = field_string(spec, "mode")?.unwrap_or_else(|| "cbc".into());
    let decrypt = spec
        .get::<Option<bool>>("decrypt")
        .map_err(|error| format!("invalid `decrypt`: {error}"))?
        .unwrap_or(false);
    let encoding = encrypted_encoding(spec)?;
    if decrypt {
        let ciphertext = decode_ciphertext(&input, &encoding)?;
        if mode.eq_ignore_ascii_case("cbc") {
            let iv = field_bytes(spec, "iv")?.ok_or_else(|| "missing `iv` for CBC".to_string())?;
            aes_cbc_decrypt(&key, &iv, &ciphertext)
        } else if mode.eq_ignore_ascii_case("ecb") {
            aes_ecb_decrypt(&key, &ciphertext)
        } else {
            Err(format!("unsupported AES mode `{mode}`"))
        }
    } else if mode.eq_ignore_ascii_case("cbc") {
        let iv = field_bytes(spec, "iv")?.ok_or_else(|| "missing `iv` for CBC".to_string())?;
        let ciphertext = aes_cbc_encrypt(&key, &iv, &input)?;
        Ok(encode_ciphertext(&ciphertext, &encoding))
    } else if mode.eq_ignore_ascii_case("ecb") {
        let ciphertext = aes_ecb_encrypt(&key, &input)?;
        Ok(encode_ciphertext(&ciphertext, &encoding))
    } else {
        Err(format!("unsupported AES mode `{mode}`"))
    }
}

fn rsa_modpow(spec: &Table) -> Result<Vec<u8>, String> {
    let input = input_bytes(spec)?;
    let input_encoding = field_string(spec, "inputEncoding")?.unwrap_or_else(|| "utf8".into());
    let mut bytes = if input_encoding.eq_ignore_ascii_case("hex") {
        hex::decode(&input).map_err(|_| "invalid hex input".to_string())?
    } else {
        input
    };
    if spec
        .get::<Option<bool>>("reverse")
        .map_err(|error| format!("invalid `reverse`: {error}"))?
        .unwrap_or(false)
    {
        bytes.reverse();
    }
    let modulus_text =
        field_string(spec, "modulus")?.ok_or_else(|| "missing `modulus`".to_string())?;
    let modulus_text = modulus_text
        .trim()
        .strip_prefix("0x")
        .unwrap_or(modulus_text.trim());
    let modulus = BigUint::parse_bytes(modulus_text.as_bytes(), 16)
        .ok_or_else(|| "invalid `modulus`".to_string())?;
    if modulus == BigUint::from(0u8) {
        return Err("modulus must not be zero".into());
    }
    let exponent = spec
        .get::<Option<u64>>("exponent")
        .map_err(|error| format!("invalid `exponent`: {error}"))?
        .unwrap_or(65537);
    let width = spec
        .get::<Option<u32>>("width")
        .map_err(|error| format!("invalid `width`: {error}"))?
        .unwrap_or(256) as usize;
    if width == 0 || width > 16_384 {
        return Err("`width` must be between 1 and 16384".into());
    }
    let result = BigUint::from_bytes_be(&bytes).modpow(&BigUint::from(exponent), &modulus);
    let mut encoded = result.to_str_radix(16);
    if encoded.len() < width {
        encoded = format!("{}{}", "0".repeat(width - encoded.len()), encoded);
    }
    Ok(encoded.into_bytes())
}

/// Run a `host.crypto(spec)` call. The result is always a byte string.
pub(crate) fn run(spec: &Table) -> Result<Vec<u8>, String> {
    let operation =
        field_string(spec, "operation")?.ok_or_else(|| "missing `operation`".to_string())?;
    match normalized_name(&operation).as_str() {
        "sha1" => {
            let input = input_bytes(spec)?;
            Ok(hex::encode(Sha1::digest(&input)).into_bytes())
        }
        "sha256" => {
            let input = input_bytes(spec)?;
            Ok(hex::encode(Sha256::digest(&input)).into_bytes())
        }
        "md5" => {
            let input = input_bytes(spec)?;
            Ok(md5_hex(&input).into_bytes())
        }
        "hmac" => {
            let input = input_bytes(spec)?;
            let key = field_bytes(spec, "key")?.ok_or_else(|| "missing `key`".to_string())?;
            let algorithm = field_string(spec, "algorithm")?.unwrap_or_else(|| "sha256".into());
            let digest = match normalized_name(&algorithm).as_str() {
                "sha1" => hmac_sha1(&key, &input)?,
                "sha256" => hmac_sha256(&key, &input)?,
                "md5" => hex::encode(hmac_md5(&key, &input)),
                other => return Err(format!("unsupported HMAC algorithm `{other}`")),
            };
            Ok(digest.into_bytes())
        }
        "base64" => {
            let input = input_bytes(spec)?;
            Ok(base64_encode(&input).into_bytes())
        }
        "base64decode" => {
            let input = input_bytes(spec)?;
            base64_decode(&input)
        }
        "xor" => {
            let input = input_bytes(spec)?;
            let key = field_bytes(spec, "key")?.ok_or_else(|| "missing `key`".to_string())?;
            // Official Lazer behavior: an empty key returns the input text
            // untouched, without applying the input/output encodings.
            if key.is_empty() {
                return Ok(input);
            }
            let encoding = field_string(spec, "encoding")?.unwrap_or_else(|| "base64".into());
            let decoded = if encoding.eq_ignore_ascii_case("hex") {
                hex::decode(&input).map_err(|_| "invalid hex input".to_string())?
            } else {
                base64_decode(&input)?
            };
            let mut output: Vec<u8> = decoded
                .iter()
                .enumerate()
                .map(|(index, byte)| byte ^ key[index % key.len()])
                .collect();
            let output_encoding =
                field_string(spec, "outputEncoding")?.unwrap_or_else(|| "base64".into());
            match output_encoding.to_ascii_lowercase().as_str() {
                "hex" => output = hex::encode(&output).into_bytes(),
                "utf8" => {}
                _ => output = base64_encode(&output).into_bytes(),
            }
            Ok(output)
        }
        "zlibdeflate" => {
            let input = input_bytes(spec)?;
            if input.len() > MAX_CRYPTO_BYTES {
                return Ok(Vec::new());
            }
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder
                .write_all(&input)
                .map_err(|error| format!("zlib deflate failed: {error}"))?;
            let compressed = encoder
                .finish()
                .map_err(|error| format!("zlib deflate failed: {error}"))?;
            Ok(base64_encode(&compressed).into_bytes())
        }
        "zlibinflate" => {
            let input = input_bytes(spec)?;
            let Ok(compressed) = base64_decode(&input) else {
                // Lazer documents zlib_* failures as an empty string.
                return Ok(Vec::new());
            };
            if compressed.len() > MAX_CRYPTO_BYTES {
                return Ok(Vec::new());
            }
            let mut decoder = ZlibDecoder::new(compressed.as_slice());
            let mut output = Vec::new();
            // `take` bounds decompression even for a malicious small input.
            if decoder
                .by_ref()
                .take(MAX_CRYPTO_BYTES as u64 + 1)
                .read_to_end(&mut output)
                .is_err()
                || output.len() > MAX_CRYPTO_BYTES
            {
                output.clear();
            }
            Ok(output)
        }
        "aes" => aes(spec),
        "rsa_modpow" | "rsamodpow" => rsa_modpow(spec),
        "krc_decode" | "krcdecode" => {
            Err("operation `krc_decode` is not implemented in this build".to_string())
        }
        other => Err(format!("unsupported operation `{other}`")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip_and_errors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_decode(b"Zm9vYmFy").unwrap(), b"foobar");
        assert_eq!(base64_decode(b" Zm9v\nYmFy ").unwrap(), b"foobar");
        assert_eq!(base64_decode(b"Zg").unwrap(), b"f");
        assert!(base64_decode(b"%").is_err());
        assert!(base64_decode(b"Zg=").is_err() || base64_decode(b"Zg=").unwrap() == b"f");
        assert!(base64_decode(b"Zm9v= mFy").is_err());
    }

    #[test]
    fn aes_cbc_matches_the_rustcrypto_vector_and_roundtrips() {
        let key = [0x42u8; 16];
        let iv = [0x24u8; 16];
        let plaintext = b"hello world! this is my plaintext.";
        let expected = hex::decode(concat!(
            "c7fe247ef97b21f07cbdd26cb5d346bf",
            "d27867cb00d9486723e159978fb9a5f9",
            "14cfb228a710de4171e396e7b6cf859e",
        ))
        .unwrap();
        let encrypted = aes_cbc_encrypt(&key, &iv, plaintext).unwrap();
        assert_eq!(encrypted, expected);
        assert_eq!(aes_cbc_decrypt(&key, &iv, &encrypted).unwrap(), plaintext);
    }

    #[test]
    fn aes_ecb_matches_the_nist_aes128_vector() {
        let key = hex::decode("2b7e151628aed2a6abf7158809cf4f3c").unwrap();
        let plaintext = hex::decode("6bc1bee22e409f96e93d7e117393172a").unwrap();
        let expected = hex::decode("3ad77bb40d7a3660a89ecaf32466ef97").unwrap();
        let encrypted = aes_ecb_encrypt(&key, &plaintext).unwrap();
        // PKCS7 adds a full padding block after the 16-byte plaintext; the
        // ciphertext of the original block still matches NIST SP 800-38A.
        assert_eq!(encrypted[..16], expected);
        assert_eq!(encrypted.len(), 32);
        assert_eq!(aes_ecb_decrypt(&key, &encrypted).unwrap(), plaintext);
    }

    #[test]
    fn rsa_modpow_reverses_input_and_pads_to_requested_width() {
        // Reversed "ab" is 0x6261; 0x6261^3 mod 0x65 = 0x5f.
        let lua = mlua::Lua::new();
        let table: Table = lua
            .load(r#"{ input = "ab", reverse = true, modulus = "65", exponent = 3, width = 4 }"#)
            .eval()
            .unwrap();
        let result = rsa_modpow(&table).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "005f");
    }
}
