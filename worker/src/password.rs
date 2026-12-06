use argon2::Argon2;
use sha2::{Digest, Sha256};
use std::fmt::Write;
use subtle::ConstantTimeEq;
use worker::wasm_bindgen::JsCast;
use worker::{Error, Result, js_sys, web_sys};

pub(crate) fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let scope = js_sys::global().unchecked_into::<web_sys::WorkerGlobalScope>();
    let mut bytes = [0; N];
    scope
        .crypto()?
        .get_random_values_with_u8_array(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").expect("writing to a String succeeds");
    }
    result
}

pub(crate) fn hash_password(password: &str, salt: &str) -> Result<String> {
    let mut digest = vec![0; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt.as_bytes(), &mut digest)
        .map_err(|error| Error::RustError(format!("Password hashing failed: {error}")))?;
    Ok(hex(&digest))
}

pub(crate) fn verify_password(password: &str, salt: &str, digest: &str) -> Result<bool> {
    Ok(bool::from(
        hash_password(password, salt)?
            .as_bytes()
            .ct_eq(digest.as_bytes()),
    ))
}

pub(crate) fn hash_token(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}
