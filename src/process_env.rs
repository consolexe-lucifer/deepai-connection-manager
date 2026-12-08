//! Environment construction and verification for the launched client.
//!
//! Only the child process receives the proxy variables; the manager never
//! changes system-wide proxy, DNS or routing settings. Verified behaviour of
//! DeepAI Code: it honours HTTP_PROXY/HTTPS_PROXY (node environment proxy),
//! so loopback bypass and stripped conflicting variables are mandatory.

use std::collections::BTreeMap;

use crate::util::{wipe_string, wipe_u16, LOCAL_LOOPBACK_BYPASS};

pub const PROXY_KEYS: [&str; 2] = ["HTTP_PROXY", "HTTPS_PROXY"];

/// Variables that would override, weaken or leak through the proxy channel.
pub const STRIPPED_KEYS: [&str; 7] = [
    "ALL_PROXY",
    "NODE_USE_ENV_PROXY",
    "NODE_TLS_REJECT_UNAUTHORIZED",
    "SSLKEYLOGFILE",
    "ELECTRON_RUN_AS_NODE",
    "NODE_OPTIONS",
    "ELECTRON_ENABLE_LOGGING",
];

/// Reads the current process environment as an upper-cased map.
pub fn snapshot() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let block = unsafe { windows_sys::Win32::System::Environment::GetEnvironmentStringsW() };
    if block.is_null() {
        return map;
    }
    let mut cursor = block;
    loop {
        let first = unsafe { *cursor };
        if first == 0 {
            break;
        }
        let mut len = 0usize;
        while unsafe { *cursor.add(len) } != 0 {
            len += 1;
        }
        let entry = unsafe { std::slice::from_raw_parts(cursor, len) };
        let text = String::from_utf16_lossy(entry);
        if let Some((key, value)) = text.split_once('=') {
            if !key.is_empty() {
                map.insert(key.to_ascii_uppercase(), value.to_string());
            }
        }
        cursor = unsafe { cursor.add(len + 1) };
    }
    unsafe {
        windows_sys::Win32::System::Environment::FreeEnvironmentStringsW(block);
    }
    map
}

pub struct EnvPlan {
    /// Environment block for CreateProcessW (already sorted case-insensitively).
    pub block: Vec<u16>,
}

impl EnvPlan {
    pub fn wipe(&mut self) {
        wipe_u16(&mut self.block);
        self.block.clear();
    }
}

impl Drop for EnvPlan {
    fn drop(&mut self) {
        self.wipe();
    }
}

/// Builds the child environment from a snapshot of the current environment.
pub fn build_child_env(base: &BTreeMap<String, String>, proxy_url: &str) -> EnvPlan {
    let mut entries: BTreeMap<String, String> = BTreeMap::new();
    for (key, value) in base {
        let upper = key.to_ascii_uppercase();
        if STRIPPED_KEYS.contains(&upper.as_str()) {
            continue;
        }
        if PROXY_KEYS.contains(&upper.as_str()) || upper == "NO_PROXY" {
            continue;
        }
        entries.insert(upper, value.clone());
    }
    for key in PROXY_KEYS {
        entries.insert(key.to_string(), proxy_url.to_string());
    }
    entries.insert("NO_PROXY".to_string(), LOCAL_LOOPBACK_BYPASS.to_string());

    let mut block: Vec<u16> = Vec::with_capacity(2048);
    for (key, value) in entries.iter() {
        for unit in format!("{key}={value}").encode_utf16() {
            block.push(unit);
        }
        block.push(0);
    }
    block.push(0);
    EnvPlan { block }
}

/// Case-insensitive lookup inside a UTF-16 environment block.
pub fn env_value(block: &[u16], key: &str) -> Option<String> {
    let mut i = 0usize;
    while i < block.len() {
        if block[i] == 0 {
            break;
        }
        let mut end = i;
        while end < block.len() && block[end] != 0 {
            end += 1;
        }
        let entry = String::from_utf16_lossy(&block[i..end]);
        if let Some((name, value)) = entry.split_once('=') {
            if name.eq_ignore_ascii_case(key) {
                return Some(value.to_string());
            }
        }
        i = end + 1;
    }
    None
}

/// Constant-time comparison; never reveals the secret material itself.
pub fn secret_equal(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvVerification {
    pub proxy_set: bool,
    pub proxy_ok: bool,
    pub bypass_ok: bool,
    pub stripped_ok: bool,
}

impl EnvVerification {
    pub fn all_ok(&self) -> bool {
        self.proxy_set && self.proxy_ok && self.bypass_ok && self.stripped_ok
    }

    pub fn describe(&self) -> String {
        if !self.proxy_set {
            "в окружении клиента нет HTTP_PROXY/HTTPS_PROXY".into()
        } else if !self.proxy_ok {
            "переменные прокси в окружении клиента не совпадают с профилем".into()
        } else if !self.bypass_ok {
            "NO_PROXY не ограничен loopback-адресами".into()
        } else if !self.stripped_ok {
            "в окружении клиента остались переопределяющие переменные".into()
        } else {
            "переменные прокси подтверждены".into()
        }
    }
}

/// Verifies the live child environment: proxy variables identical to the
/// expected URL, loopback-only bypass and no conflicting overrides.
pub fn verify_child_env(block: &[u16], expected_url: &str) -> EnvVerification {
    let mut proxy_set = true;
    let mut proxy_ok = true;
    for key in PROXY_KEYS {
        match env_value(block, key) {
            Some(value) => proxy_ok &= secret_equal(&value, expected_url),
            None => proxy_set = false,
        }
    }
    let bypass_ok = env_value(block, "NO_PROXY")
        .map(|v| v == LOCAL_LOOPBACK_BYPASS)
        .unwrap_or(false);
    let stripped_ok = env_value(block, "NODE_TLS_REJECT_UNAUTHORIZED").is_none()
        && env_value(block, "SSLKEYLOGFILE").is_none()
        && env_value(block, "ELECTRON_RUN_AS_NODE").is_none()
        && env_value(block, "ALL_PROXY").is_none()
        && env_value(block, "NODE_OPTIONS").is_none();
    EnvVerification {
        proxy_set,
        proxy_ok,
        bypass_ok,
        stripped_ok,
    }
}

pub fn wipe_owned(mut value: String) -> String {
    wipe_string(&mut value);
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_env() -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert("PATH".into(), "C:\\Windows".into());
        map.insert("HTTP_PROXY".into(), "http://old:1".into());
        map.insert("ALL_PROXY".into(), "socks5://x:1".into());
        map.insert("NO_PROXY".into(), "example.com".into());
        map.insert("NODE_TLS_REJECT_UNAUTHORIZED".into(), "0".into());
        map.insert("SSLKEYLOGFILE".into(), "C:\\k.log".into());
        map.insert("ELECTRON_RUN_AS_NODE".into(), "1".into());
        map.insert("NODE_USE_ENV_PROXY".into(), "0".into());
        map.insert("SystemRoot".into(), "C:\\Windows".into());
        map
    }

    #[test]
    fn child_env_replaces_proxy_and_strips_overrides() {
        let url = "http://user:p%40ss@198.51.100.42:8080";
        let plan = build_child_env(&base_env(), url);
        let verification = verify_child_env(&plan.block, url);
        assert!(verification.all_ok(), "{verification:?}");
        assert_eq!(
            env_value(&plan.block, "PATH").as_deref(),
            Some("C:\\Windows")
        );
        assert_eq!(
            env_value(&plan.block, "SystemRoot").as_deref(),
            Some("C:\\Windows")
        );
        assert!(env_value(&plan.block, "SSLKEYLOGFILE").is_none());
        assert!(env_value(&plan.block, "ALL_PROXY").is_none());
        assert!(env_value(&plan.block, "NODE_USE_ENV_PROXY").is_none());
        assert_eq!(
            env_value(&plan.block, "NO_PROXY").as_deref(),
            Some(LOCAL_LOOPBACK_BYPASS)
        );
        assert_eq!(&plan.block[plan.block.len() - 2..], &[0, 0]);
    }

    #[test]
    fn verification_detects_mismatch() {
        let url = "http://u:p@host:1";
        let plan = build_child_env(&BTreeMap::new(), url);
        let bad = verify_child_env(&plan.block, "http://u:q@host:1");
        assert!(!bad.proxy_ok);
        assert!(bad.bypass_ok);
        let empty = verify_child_env(&[], url);
        assert!(!empty.proxy_set);
        assert!(!empty.all_ok());
    }

    #[test]
    fn secret_comparison() {
        assert!(secret_equal("ab", "ab"));
        assert!(!secret_equal("ab", "ac"));
        assert!(!secret_equal("ab", "abc"));
    }
}
