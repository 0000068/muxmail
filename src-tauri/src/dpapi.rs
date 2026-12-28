const LEGACY_PREFIX: &str = "dpapi:";

pub fn is_supported() -> bool {
    cfg!(windows)
}

pub fn strip_legacy_prefix(value: &str) -> Option<&str> {
    value.strip_prefix(LEGACY_PREFIX)
}

#[cfg(windows)]
fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn b64_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub fn decode_b64_utf8(input: &str) -> Result<String, String> {
    let bytes = b64_decode(input)?;
    String::from_utf8(bytes).map_err(|_| "无效的 UTF-8 文本".into())
}

fn b64_decode(input: &str) -> Result<Vec<u8>, String> {
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return Err("无效的加密凭证编码".into());
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let v0 = b64_val(chunk[0]).ok_or("无效的加密凭证编码")?;
        let v1 = b64_val(chunk[1]).ok_or("无效的加密凭证编码")?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        let v2 = if pad2 {
            0
        } else {
            b64_val(chunk[2]).ok_or("无效的加密凭证编码")?
        };
        let v3 = if pad3 {
            0
        } else {
            b64_val(chunk[3]).ok_or("无效的加密凭证编码")?
        };
        if pad2 && !pad3 {
            return Err("无效的加密凭证编码".into());
        }
        let triple = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((triple >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

#[cfg(windows)]
mod win {
    use std::{ffi::c_void, ptr};

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x01;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn protect_bytes(plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut buf = plain.to_vec();
        let len = u32::try_from(buf.len()).map_err(|_| "凭证数据过长")?;
        let input = DataBlob {
            cb_data: len,
            pb_data: buf.as_mut_ptr(),
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        buf.fill(0);
        if ok == 0 || output.pb_data.is_null() {
            return Err("Windows DPAPI 加密凭证失败".into());
        }
        let protected = unsafe {
            let slice = std::slice::from_raw_parts(output.pb_data, output.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(output.pb_data as *mut c_void);
            vec
        };
        Ok(protected)
    }

    pub fn unprotect_bytes(cipher: &[u8]) -> Result<Vec<u8>, String> {
        let mut buf = cipher.to_vec();
        let len = u32::try_from(buf.len()).map_err(|_| "加密凭证长度无效")?;
        let input = DataBlob {
            cb_data: len,
            pb_data: buf.as_mut_ptr(),
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("Windows DPAPI 解密凭证失败（请确认在原 Windows 用户下运行或重新连接）".into());
        }
        let plain = unsafe {
            let slice = std::slice::from_raw_parts(output.pb_data, output.cb_data as usize);
            let vec = slice.to_vec();
            ptr::write_bytes(output.pb_data, 0, output.cb_data as usize);
            LocalFree(output.pb_data as *mut c_void);
            vec
        };
        Ok(plain)
    }
}

/// Always encrypts `plain` as raw plaintext bytes (even if it starts with `"dpapi:"`),
/// returning the raw base64 DPAPI blob without ambiguous string prefixes.
pub fn protect_plaintext(plain: &str) -> Result<String, String> {
    if plain.is_empty() {
        return Ok(String::new());
    }
    #[cfg(windows)]
    {
        let cipher = win::protect_bytes(plain.as_bytes())?;
        let encoded = b64_encode(&cipher);
        let check = unprotect_b64(&encoded)?;
        if check != plain {
            return Err("凭证加密回环校验不一致".into());
        }
        Ok(encoded)
    }
    #[cfg(not(windows))]
    {
        Ok(plain.to_owned())
    }
}

pub fn unprotect_b64(encoded: &str) -> Result<String, String> {
    if encoded.is_empty() {
        return Ok(String::new());
    }
    #[cfg(windows)]
    {
        let cipher = b64_decode(encoded)?;
        let plain = win::unprotect_bytes(&cipher)?;
        String::from_utf8(plain).map_err(|_| "解密后的凭证不是有效的 UTF-8 文本".into())
    }
    #[cfg(not(windows))]
    {
        let _ = b64_decode;
        Err("当前平台无法解密 Windows DPAPI 凭证，请重新连接邮局".into())
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_b64_utf8, strip_legacy_prefix};

    #[test]
    fn decodes_base64_utf8_and_strips_legacy_prefix() {
        assert_eq!(decode_b64_utf8("aGVsbG8=").unwrap(), "hello");
        assert_eq!(decode_b64_utf8("  aGVs\nbG8g d29ybGQ= ").unwrap(), "hello world");
        assert!(decode_b64_utf8("").is_err());
        assert!(decode_b64_utf8("abc").is_err());
        assert!(decode_b64_utf8("ab=c").is_err());
        assert_eq!(strip_legacy_prefix("dpapi:abc"), Some("abc"));
        assert_eq!(strip_legacy_prefix("plain"), None);
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_roundtrip_handles_ambiguous_prefix_plaintext() {
        let secret = "dpapi:literal-password-123";
        let blob = super::protect_plaintext(secret).unwrap();
        assert!(!blob.is_empty());
        assert_ne!(blob, secret);
        assert_eq!(super::unprotect_b64(&blob).unwrap(), secret);
    }
}
