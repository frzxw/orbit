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

pub fn usage(provider: &str, profile: &Value) -> Result<Value, &'static str> {
    let name = format!(
        "{} {}",
        provider,
        profile["email"].as_str().ok_or("No account email")?
    );
    if crate::cooldown::remaining(&name) > 0 {
        return Err("Rate limited");
    }
    let access = profile["access"].as_str().ok_or("Sign in required")?;
    let (host, path, extra) = if provider == "Claude" {
        (
            w!("api.anthropic.com"),
            w!("/api/oauth/usage"),
            "anthropic-beta: oauth-2025-04-20".to_string(),
        )
    } else {
        let id = profile["account"].as_str().ok_or("No account ID")?;
        if id.contains(['\r', '\n']) {
            return Err("Invalid profile");
        }
        (
            w!("chatgpt.com"),
            w!("/backend-api/wham/usage"),
            format!("ChatGPT-Account-Id: {id}"),
        )
    };
    if access.contains(['\r', '\n']) {
        return Err("Invalid session");
    }
    let headers: Vec<u16> =
        format!("Authorization: Bearer {access}\r\n{extra}\r\nAccept: application/json\r\n")
            .encode_utf16()
            .collect();
    serde_json::from_slice(&get(host, path, &headers, Some(&name))?).map_err(|_| "Invalid response")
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
