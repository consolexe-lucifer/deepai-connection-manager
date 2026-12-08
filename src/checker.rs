//! Explicit proxy check.
//!
//! Two independent stages keep the result honest:
//!  1. a plain TCP connect to the proxy itself (transport reachability);
//!  2. an HTTPS request sent *through* the proxy with WinHTTP, using the
//!     proxy's Basic credentials. There is no direct fallback: if the proxy is
//!     down or rejects the credentials the check fails.
//!
//! Blocking WinHTTP calls cannot be aborted safely; cancellation therefore
//! marks the run stale and its result is discarded by the caller.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetCredentials, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_NAMED_PROXY,
    WINHTTP_AUTH_SCHEME_BASIC, WINHTTP_AUTH_TARGET_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

use crate::model::Profile;
use crate::util::{split_org, wide};

const TCP_TIMEOUT: Duration = Duration::from_secs(8);
const CONNECT_TIMEOUT_MS: i32 = 10_000;
const IO_TIMEOUT_MS: i32 = 15_000;
const MAX_BODY: usize = 64 * 1024;

#[derive(Clone, Debug, Default)]
pub struct GeoInfo {
    pub ok: bool,
    pub ip: String,
    pub country: String,
    pub country_code: String,
    pub city: String,
    pub asn: String,
    pub isp: String,
}

#[derive(Clone, Debug)]
pub struct CheckOutcome {
    /// Proxy answered on TCP (even if authentication failed later).
    pub transport_ok: bool,
    pub transport_error: Option<String>,
    pub exit_ip: String,
    pub country: String,
    pub country_code: String,
    pub city: String,
    pub isp: String,
    pub asn: String,
    pub latency_ms: u32,
    pub geo_ok: bool,
    /// Fatal problem with the proxy channel, in Russian.
    pub error: Option<String>,
    /// Non-fatal remark (for example: geo lookup unavailable).
    pub note: Option<String>,
    pub cancelled: bool,
}

impl CheckOutcome {
    pub fn succeeded(&self) -> bool {
        self.error.is_none() && !self.exit_ip.is_empty() && !self.cancelled
    }
}

fn describe_transport_error(err: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    let text = match err.kind() {
        ConnectionRefused => "прокси отклонил подключение (порт закрыт)",
        TimedOut => "превышено время ожидания подключения",
        NetworkUnreachable | HostUnreachable => "сеть до прокси недоступна",
        ConnectionReset | ConnectionAborted => "соединение сброшено",
        _ => "не удалось подключиться",
    };
    match err.kind() {
        TimedOut => format!("Транспорт: {text}."),
        _ => format!(
            "Транспорт: {text} (код {}).",
            err.raw_os_error().unwrap_or(0)
        ),
    }
}

fn win_http_error(code: u32) -> String {
    match code {
        12007 => "прокси не найден по имени (DNS).".into(),
        12029 | 12030 => "прокси не принял соединение.".into(),
        12002 | 12001 => "превышено время ожидания ответа прокси.".into(),
        12015 => "прокси отклонил логин или пароль.".into(),
        12019 => "внутренняя ошибка состояния соединения.".into(),
        12006 => "прокси вернул некорректный ответ.".into(),
        12017 | 12018 | 12044 | 12175 => {
            "прокси не смог установить защищённое соединение с целевым сайтом.".into()
        }
        12180 | 12181 => "прокси вернул некорректный ответ на CONNECT.".into(),
        12152 => "прокси прервал ответ.".into(),
        12156 => "ошибка перенаправления от прокси.".into(),
        other => format!("ошибка WinHTTP {other}."),
    }
}

fn tcp_probe(profile: &Profile, cancel: &AtomicBool) -> Result<Duration, String> {
    let host = profile
        .host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    let addrs = (host.as_str(), profile.port)
        .to_socket_addrs()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "Транспорт: прокси не найден по имени (DNS).".to_string()
            } else {
                format!(
                    "Транспорт: не удалось определить адрес прокси (код {}).",
                    e.raw_os_error().unwrap_or(0)
                )
            }
        })?;
    let mut last = String::from("Транспорт: прокси недоступен.");
    for addr in addrs {
        if cancel.load(Ordering::Relaxed) {
            return Err("Транспорт: проверка отменена.".into());
        }
        let started = Instant::now();
        match TcpStream::connect_timeout(&addr, TCP_TIMEOUT) {
            Ok(stream) => {
                drop(stream);
                return Ok(started.elapsed());
            }
            Err(err) => last = describe_transport_error(&err),
        }
    }
    Err(last)
}

struct Handle(*mut std::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Returns the response body, or an error message with an "auth failure" flag.
fn fetch_via_proxy(
    profile: &Profile,
    password: &str,
    url_host: &str,
    path: &str,
) -> Result<String, (String, bool)> {
    // A SOCKS-style proxy is not used here; only HTTP proxies are supported.
    let proxy_host = profile
        .host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']');
    let proxy_w = wide(&format!("{proxy_host}:{}", profile.port));
    let agent_w = wide("DeepAI Connection Manager/1.0");
    let empty_w = wide("");
    let session = unsafe {
        WinHttpOpen(
            agent_w.as_ptr(),
            WINHTTP_ACCESS_TYPE_NAMED_PROXY,
            proxy_w.as_ptr(),
            empty_w.as_ptr(),
            0,
        )
    };
    if session.is_null() {
        let code = unsafe { GetLastError() };
        return Err((win_http_error(code), false));
    }
    let session = Handle(session);
    let io = IO_TIMEOUT_MS;
    unsafe {
        WinHttpSetTimeouts(session.0, io / 2, CONNECT_TIMEOUT_MS, io, io);
    }
    let host_w = wide(url_host);
    let connect = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), 443, 0) };
    if connect.is_null() {
        let code = unsafe { GetLastError() };
        return Err((win_http_error(code), false));
    }
    let connect = Handle(connect);
    let verb = wide("GET");
    let object = wide(path);
    let request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            object.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        let code = unsafe { GetLastError() };
        return Err((win_http_error(code), false));
    }
    let request = Handle(request);
    if !profile.username.is_empty() || !password.is_empty() {
        let user = wide(&profile.username);
        let pass = wide(password);
        let ok = unsafe {
            WinHttpSetCredentials(
                request.0,
                WINHTTP_AUTH_TARGET_PROXY,
                WINHTTP_AUTH_SCHEME_BASIC,
                user.as_ptr(),
                pass.as_ptr(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            return Err((win_http_error(code), false));
        }
    }
    let last_code = {
        let sent = unsafe {
            WinHttpSendRequest(request.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0)
        };
        if sent == 0 {
            let code = unsafe { GetLastError() };
            return Err((win_http_error(code), false));
        }
        let received = unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) };
        if received == 0 {
            let code = unsafe { GetLastError() };
            return Err((win_http_error(code), code == 12015));
        }
        let mut status = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let ok = unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status as *mut u32 as *mut std::ffi::c_void,
                &mut size,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            return Err((win_http_error(code), false));
        }
        status
    };
    if last_code == 407 {
        return Err((
            "Прокси требует авторизацию: проверьте логин и пароль.".into(),
            true,
        ));
    }
    if last_code == 200 {
        outcome_body(request.0).map_err(|message| (message, false))
    } else {
        Err((
            format!("Прокси вернул HTTP {last_code} вместо ответа сервиса проверки."),
            false,
        ))
    }
}

fn outcome_body(request: *mut std::ffi::c_void) -> Result<String, String> {
    let mut body: Vec<u8> = Vec::new();
    loop {
        let mut available = 0u32;
        let ok = unsafe { WinHttpQueryDataAvailable(request, &mut available) };
        if ok == 0 || available == 0 {
            break;
        }
        let want = (available as usize)
            .min(8192)
            .min(MAX_BODY.saturating_sub(body.len()));
        if want == 0 {
            break;
        }
        let mut chunk = vec![0u8; want];
        let mut read = 0u32;
        let ok = unsafe {
            WinHttpReadData(
                request,
                chunk.as_mut_ptr() as *mut std::ffi::c_void,
                want as u32,
                &mut read,
            )
        };
        if ok == 0 || read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read as usize]);
        if body.len() >= MAX_BODY {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn json_field(text: &str, key: &str) -> String {
    let pattern = format!("\"{key}\"");
    let Some(pos) = text.find(&pattern) else {
        return String::new();
    };
    let rest = &text[pos + pattern.len()..];
    let Some(colon) = rest.find(':') else {
        return String::new();
    };
    let rest = rest[colon + 1..].trim_start();
    if let Some(stripped) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = stripped.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => out.push(' '),
                    Some('t') => out.push(' '),
                    Some(other) => out.push(other),
                    None => break,
                },
                other => out.push(other),
            }
        }
        out
    } else if let Some(stripped) = rest.strip_prefix("null") {
        let _ = stripped;
        String::new()
    } else {
        String::new()
    }
}

fn parse_ipinfo(text: &str) -> Option<GeoInfo> {
    let ip = json_field(text, "ip");
    if ip.is_empty() {
        return None;
    }
    let country = json_field(text, "country");
    let country_name = json_field(text, "country_name");
    let (asn, isp) = split_org(&json_field(text, "org"));
    Some(GeoInfo {
        ok: true,
        ip,
        country: if country_name.is_empty() {
            country.clone()
        } else {
            country_name
        },
        country_code: country,
        city: json_field(text, "city"),
        asn,
        isp,
    })
}

fn parse_ipify(text: &str) -> Option<GeoInfo> {
    let ip = text.trim();
    if ip.is_empty()
        || ip.len() > 64
        || !ip
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':')
    {
        return None;
    }
    Some(GeoInfo {
        ok: false,
        ip: ip.to_string(),
        ..Default::default()
    })
}

pub fn run(profile: &Profile, password: &str, cancel: Arc<AtomicBool>) -> CheckOutcome {
    let mut outcome = CheckOutcome {
        transport_ok: false,
        transport_error: None,
        exit_ip: String::new(),
        country: String::new(),
        country_code: String::new(),
        city: String::new(),
        isp: String::new(),
        asn: String::new(),
        latency_ms: 0,
        geo_ok: false,
        error: None,
        note: None,
        cancelled: false,
    };

    let transport = tcp_probe(profile, &cancel);
    if cancel.load(Ordering::Relaxed) {
        outcome.cancelled = true;
        return outcome;
    }
    match &transport {
        Ok(elapsed) => {
            outcome.transport_ok = true;
            outcome.latency_ms = elapsed.as_millis().min(u32::MAX as u128) as u32;
        }
        Err(message) => {
            outcome.transport_error = Some(message.clone());
            outcome.error = Some(message.clone());
            return outcome;
        }
    }

    let started = Instant::now();
    let body = match fetch_via_proxy(profile, password, "ipinfo.io", "/json") {
        Ok(value) => value,
        Err((message, auth_failed)) => {
            outcome.error = Some(if auth_failed {
                "Прокси отклонил логин или пароль.".to_string()
            } else {
                message
            });
            return outcome;
        }
    };
    outcome.latency_ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;

    if let Some(geo) = parse_ipinfo(&body) {
        outcome.geo_ok = true;
        outcome.exit_ip = geo.ip;
        outcome.country = geo.country;
        outcome.country_code = geo.country_code;
        outcome.city = geo.city;
        outcome.isp = geo.isp;
        outcome.asn = geo.asn;
        return outcome;
    }

    // Fallback: exit IP only. Geo details stay empty and are reported honestly.
    match fetch_via_proxy(profile, password, "api.ipify.org", "/") {
        Ok(text2) => match parse_ipify(&text2) {
            Some(geo) => {
                outcome.exit_ip = geo.ip;
                outcome.note = Some("Геоданные недоступны: сервис ipinfo.io не ответил.".into());
            }
            None => {
                outcome.error =
                    Some("Прокси ответил, но не вернул корректные данные о выходном IP.".into());
            }
        },
        Err((message, _)) => {
            outcome.error = Some(message);
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipinfo_json() {
        let text = r#"{"ip":"198.51.100.42","city":"Tokyo","region":"Tokyo","country":"JP","loc":"35.6,139.6","org":"AS4713 NTT Communications","timezone":"Asia/Tokyo","country_name":"Japan"}"#;
        let geo = parse_ipinfo(text).expect("json");
        assert_eq!(geo.ip, "198.51.100.42");
        assert_eq!(geo.country_code, "JP");
        assert_eq!(geo.country, "Japan");
        assert_eq!(geo.city, "Tokyo");
        assert_eq!(geo.asn, "AS4713");
        assert_eq!(geo.isp, "NTT Communications");
    }

    #[test]
    fn rejects_bad_payloads() {
        assert!(parse_ipinfo("{\"ip\":null}").is_none());
        assert!(parse_ipinfo("not json").is_none());
        assert!(parse_ipify("<html>bad gateway</html>").is_none());
        assert_eq!(parse_ipify(" 203.0.113.9\n").unwrap().ip, "203.0.113.9");
    }

    #[test]
    fn escaped_json_strings() {
        assert_eq!(json_field(r#"{"a":"x\"y"}"#, "a"), "x\"y".replace("\\", ""));
        assert_eq!(json_field(r#"{"a":"line\nbreak"}"#, "a"), "line break");
    }
}
