//! Windows-only credential access and fixed-host, read-only requests.
use serde_json::Value;
use std::{
    ffi::c_void,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{Foundation::LocalFree, Networking::WinHttp::*, Security::Cryptography::*},
    core::w,
};

pub fn profiles() -> Option<Vec<Value>> {
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("QuotaIsland/profiles.dpapi");
    let mut bytes = std::fs::read(path).ok()?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().ok()?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: the encrypted buffer lives through the synchronous DPAPI call.
    // The returned allocation belongs to this process until LocalFree.
    unsafe {
        if CryptUnprotectData(
            &input,
            null_mut(),
            null(),
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        ) == 0
            || output.pbData.is_null()
        {
            return None;
        }
        let plain = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let result = serde_json::from_slice(plain)
            .ok()
            .and_then(crate::accounts::normalize);
        for byte in plain {
            std::ptr::write_volatile(byte, 0);
        }
        LocalFree(output.pbData.cast());
        result
    }
}

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, &'static str> {
        if raw.is_null() {
            Err("Network unavailable")
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each handle is uniquely owned and closed exactly once.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

fn zeroize_bytes(buf: &mut [u8]) {
    for byte in buf {
        // SAFETY: volatile write to owned live slice prevents dead-store elimination.
        unsafe {
            std::ptr::write_volatile(byte, 0);
        }
    }
}

fn zeroize_u16(buf: &mut [u16]) {
    for unit in buf {
        // SAFETY: volatile write to owned live slice prevents dead-store elimination.
        unsafe {
            std::ptr::write_volatile(unit, 0);
        }
    }
}

pub fn usage(provider: &str, profile: &Value) -> Result<Value, &'static str> {
    let name = format!(
        "{} {}",
        provider,
        profile["email"].as_str().ok_or("No account email")?
    );
    if crate::cooldown::remaining(&name) > 0 {
        return Err("Rate limited");
    }
    if provider == "Claude" {
        return claude_usage(profile, &name);
    }
    let access = profile["access"].as_str().ok_or("Sign in required")?;
    let id = profile["account"].as_str().ok_or("No account ID")?;
    if id.contains(['\r', '\n']) {
        return Err("Invalid profile");
    }
    if access.contains(['\r', '\n']) {
        return Err("Invalid session");
    }
    let mut headers: Vec<u16> = format!(
        "Authorization: Bearer {access}\r\nChatGPT-Account-Id: {id}\r\nAccept: application/json\r\n"
    )
    .encode_utf16()
    .collect();
    let res = get(
        w!("chatgpt.com"),
        w!("/backend-api/wham/usage"),
        &headers,
        Some(&name),
    );
    zeroize_u16(&mut headers);
    serde_json::from_slice(&res?).map_err(|_| "Invalid response")
}

fn claude_request(access: &str, name: &str) -> Result<Value, &'static str> {
    if access.contains(['\r', '\n']) {
        return Err("Invalid session");
    }
    let mut headers: Vec<u16> = format!(
        "Authorization: Bearer {access}\r\nanthropic-beta: oauth-2025-04-20\r\nAccept: application/json\r\n"
    )
    .encode_utf16()
    .collect();
    let res = get(
        w!("api.anthropic.com"),
        w!("/api/oauth/usage"),
        &headers,
        Some(name),
    );
    zeroize_u16(&mut headers);
    serde_json::from_slice(&res?).map_err(|_| "Invalid response")
}

fn claude_usage(profile: &Value, name: &str) -> Result<Value, &'static str> {
    let refresh = profile["refresh"].as_str().filter(|s| !s.is_empty());
    let now_ms = chrono::Utc::now().timestamp_millis();
    let expiring = profile["expires_at"]
        .as_i64()
        .is_some_and(|exp| exp <= now_ms + 60_000);
    if !expiring && let Some(access) = profile["access"].as_str().filter(|s| !s.is_empty()) {
        match claude_request(access, name) {
            Ok(data) => return Ok(data),
            Err("Sign in required") if refresh.is_some() => {}
            Err(err) => return Err(err),
        }
    }
    let token = refresh.ok_or("Sign in required")?;
    let (access, next_refresh, expires_at) = refresh_claude(token)?;
    crate::accounts::update_claude_tokens(profile, &access, next_refresh.as_deref(), expires_at);
    claude_request(&access, name)
}

pub fn exchange_claude_code(
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Value, &'static str> {
    let body = serde_json::json!({
        "grant_type": "authorization_code",
        "code": code,
        "redirect_uri": redirect_uri,
        "client_id": crate::oauth::CLAUDE_CLIENT_ID,
        "code_verifier": verifier,
    });
    let mut payload = serde_json::to_vec(&body).map_err(|_| "Invalid session")?;
    let res = post_json(w!("platform.claude.com"), w!("/v1/oauth/token"), &payload);
    zeroize_bytes(&mut payload);
    let mut bytes = res?;
    let parsed: Result<Value, _> = serde_json::from_slice(&bytes);
    zeroize_bytes(&mut bytes);
    parsed.map_err(|_| "Invalid response")
}

fn refresh_claude(refresh_token: &str) -> Result<(String, Option<String>, i64), &'static str> {
    const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
    let body = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh_token,
        "client_id": CLIENT_ID,
    });
    let mut payload = serde_json::to_vec(&body).map_err(|_| "Invalid session")?;
    let res = post_json(w!("platform.claude.com"), w!("/v1/oauth/token"), &payload);
    zeroize_bytes(&mut payload);
    let mut bytes = res?;
    let parsed: Result<Value, _> = serde_json::from_slice(&bytes);
    zeroize_bytes(&mut bytes);
    let parsed = parsed.map_err(|_| "Invalid response")?;
    let access = parsed["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("Sign in required")?
        .to_string();
    let next_refresh = parsed["refresh_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let expires_in = parsed["expires_in"].as_i64().unwrap_or(28800).max(60);
    let expires_at = chrono::Utc::now().timestamp_millis() + expires_in * 1000;
    Ok((access, next_refresh, expires_at))
}

fn post_json(host: *const u16, path: *const u16, body: &[u8]) -> Result<Vec<u8>, &'static str> {
    const FAIL: &str = "Unable to refresh";
    let headers: Vec<u16> = "Content-Type: application/json\r\nAccept: application/json\r\n"
        .encode_utf16()
        .collect();
    // SAFETY: all WinHTTP calls are synchronous and buffers live through the call.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Orbit"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 6000, 8000, 8000);
        let connection = Handle::new(WinHttpConnect(session.0, host, 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("POST"),
            path,
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        let len = u32::try_from(body.len()).map_err(|_| "Invalid session")?;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(
                req.0,
                headers.as_ptr(),
                headers.len() as u32,
                body.as_ptr().cast_mut().cast(),
                len,
                len,
                0,
            ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(FAIL);
        }
        let mut status = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut size,
            null_mut(),
        ) == 0
        {
            return Err(FAIL);
        }
        match status {
            200 => {}
            400 | 401 | 403 => return Err("Sign in required"),
            429 => return Err("Rate limited"),
            _ => return Err(FAIL),
        }
        let mut result = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let mut count = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut count,
            ) == 0
            {
                return Err(FAIL);
            }
            if count == 0 {
                break;
            }
            result.extend_from_slice(&chunk[..count as usize]);
            if result.len() > 256 * 1024 {
                return Err("Unexpected response");
            }
        }
        Ok(result)
    }
}

pub fn exchange_rates() -> Result<String, &'static str> {
    let bytes = get(
        w!("www.ecb.europa.eu"),
        w!("/stats/eurofxref/eurofxref-daily.xml"),
        &[],
        None,
    )?;
    String::from_utf8(bytes).map_err(|_| "Invalid exchange rates")
}

fn get(
    host: *const u16,
    path: *const u16,
    headers: &[u16],
    account: Option<&str>,
) -> Result<Vec<u8>, &'static str> {
    const FAIL: &str = "Unable to refresh";
    // SAFETY: all WinHTTP operations are synchronous. Request buffers remain valid
    // for each call and response chunks are limited to their allocated size.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Orbit"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 6000, 8000, 8000);
        let connection = Handle::new(WinHttpConnect(session.0, host, 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            path,
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(
                req.0,
                if headers.is_empty() {
                    null()
                } else {
                    headers.as_ptr()
                },
                headers.len() as u32,
                null(),
                0,
                0,
                0,
            ) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return Err(FAIL);
        }
        let mut status = 0u32;
        let mut len = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut len,
            null_mut(),
        ) == 0
        {
            return Err(FAIL);
        }
        match status {
            200 => {}
            401 | 403 => return Err("Sign in required"),
            429 => {
                if let Some(name) = account {
                    let mut buf = [0u16; 128];
                    let mut size = std::mem::size_of_val(&buf) as u32;
                    let header = if WinHttpQueryHeaders(
                        req.0,
                        WINHTTP_QUERY_RETRY_AFTER,
                        null(),
                        buf.as_mut_ptr().cast(),
                        &mut size,
                        null_mut(),
                    ) != 0
                    {
                        String::from_utf16_lossy(&buf[..(size as usize / 2).min(buf.len())])
                    } else {
                        String::new()
                    };
                    crate::cooldown::record(name, header.trim_end_matches('\0'));
                }
                return Err("Rate limited");
            }
            _ => return Err(FAIL),
        }
        let mut result = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let mut count = 0;
            if WinHttpReadData(
                req.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut count,
            ) == 0
            {
                return Err(FAIL);
            }
            if count == 0 {
                break;
            }
            result.extend_from_slice(&chunk[..count as usize]);
            if result.len() > 1024 * 1024 {
                return Err("Unexpected response");
            }
        }
        Ok(result)
    }
}

pub fn encrypt(profiles: &[Value]) -> Result<Vec<u8>, &'static str> {
    let mut bytes = serde_json::to_vec(profiles).map_err(|_| "Cannot encode accounts")?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().map_err(|_| "Invalid size")?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI reads the live input synchronously. Copy and release its allocation once.
    unsafe {
        let ok = CryptProtectData(
            &input,
            null(),
            null(),
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        );
        for byte in &mut bytes {
            std::ptr::write_volatile(byte, 0);
        }
        if ok == 0 || output.pbData.is_null() {
            return Err("Windows could not protect the account");
        }
        let blob = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(blob)
    }
}
