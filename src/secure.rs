//! Windows DPAPI wrapper (current-user scope). Secrets are never written in
//! plain text and are always freed with LocalFree.

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};

const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

fn take_blob(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if out.pbData.is_null() {
        return Vec::new();
    }
    let data = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(out.pbData as *mut std::ffi::c_void);
    }
    data
}

pub fn protect(plain: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
    let input = blob(plain);
    let entropy_blob = blob(entropy);
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            &entropy_blob,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Не удалось защитить данные через Windows DPAPI.".into());
    }
    let result = take_blob(output);
    if result.is_empty() {
        return Err("Windows DPAPI вернул пустые данные.".into());
    }
    Ok(result)
}

pub fn unprotect(cipher: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
    let input = blob(cipher);
    let entropy_blob = blob(entropy);
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            &entropy_blob,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("Не удалось расшифровать сохранённые учётные данные. Возможно, они созданы другим пользователем Windows.".into());
    }
    let result = take_blob(output);
    if result.is_empty() {
        return Err("Windows DPAPI вернул пустые данные.".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_and_restores() {
        let data = b"proxy password \xD0\xBF\xD0\xB0\xD1\x80\xD0\xBE\xD0\xBB\xD1\x8C";
        let entropy = b"DeepAI Connection Manager test";
        let protected = protect(data, entropy).expect("protect");
        assert_ne!(protected.as_slice(), data.as_slice());
        let restored = unprotect(&protected, entropy).expect("unprotect");
        assert_eq!(restored, data);
    }

    #[test]
    fn wrong_entropy_fails() {
        let protected = protect(b"secret", b"a").expect("protect");
        assert!(unprotect(&protected, b"b").is_err());
    }
}
