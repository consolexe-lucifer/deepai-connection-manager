//! Proxy profile model, field validation, import parsing and proxy URL
//! construction. No I/O and no secrets are persisted here.

use serde::{Deserialize, Serialize};

use crate::util::{percent_decode, percent_encode};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    #[default]
    Http,
}

impl Protocol {
    pub fn label(self) -> &'static str {
        match self {
            Protocol::Http => "HTTP",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CheckRecord {
    #[serde(default)]
    pub at_unix: i64,
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub country_code: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub asn: String,
    #[serde(default)]
    pub isp: String,
    #[serde(default)]
    pub latency_ms: u32,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub protocol: Protocol,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_check: Option<CheckRecord>,
}

impl Profile {
    pub fn new_draft() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            protocol: Protocol::Http,
            host: String::new(),
            port: 0,
            username: String::new(),
            last_check: None,
        }
    }

    pub fn address(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        format!("{host}:{}", self.port)
    }

    pub fn masked_username(&self) -> &'static str {
        if self.username.is_empty() {
            "без авторизации"
        } else {
            "логин задан"
        }
    }

    pub fn last_check_fresh(&self, max_age_secs: i64) -> bool {
        match &self.last_check {
            Some(record) => {
                record.ok
                    && record.at_unix > 0
                    && crate::util::now_unix().saturating_sub(record.at_unix) <= max_age_secs
            }
            None => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Name,
    Host,
    Port,
    Username,
    Password,
}

impl Field {
    pub fn all() -> [Field; 5] {
        [
            Field::Name,
            Field::Host,
            Field::Port,
            Field::Username,
            Field::Password,
        ]
    }
}

#[derive(Clone, Debug)]
pub struct FieldIssue {
    pub field: Field,
    pub message: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct DraftInput {
    pub name: String,
    pub host: String,
    pub port: String,
    pub username: String,
    pub password: String,
}

pub fn is_valid_host(host: &str) -> bool {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    if host.parse::<std::net::IpAddr>().is_ok() {
        return true;
    }
    if host.contains(':') || host.contains(' ') {
        return false;
    }
    let host = host.strip_suffix('.').unwrap_or(host);
    if host.is_empty() {
        return false;
    }
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        if label.starts_with('-') || label.ends_with('-') {
            return false;
        }
        if !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return false;
        }
    }
    true
}

pub fn parse_port(value: &str) -> Option<u16> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 5 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match trimmed.parse::<u16>() {
        Ok(port) if port > 0 => Some(port),
        _ => None,
    }
}

pub fn validate_draft(input: &DraftInput) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    let name = input.name.trim();
    if name.is_empty() {
        issues.push(FieldIssue {
            field: Field::Name,
            message: "Укажите название профиля.",
        });
    } else if name.chars().count() > 48 {
        issues.push(FieldIssue {
            field: Field::Name,
            message: "Не длиннее 48 символов.",
        });
    }
    let host = input.host.trim();
    if host.is_empty() {
        issues.push(FieldIssue {
            field: Field::Host,
            message: "Укажите хост или IP-адрес.",
        });
    } else if host.contains(':') && !host.starts_with('[') {
        issues.push(FieldIssue {
            field: Field::Host,
            message: "IPv6-адрес укажите в квадратных скобках.",
        });
    } else if !is_valid_host(host) {
        issues.push(FieldIssue {
            field: Field::Host,
            message: "Некорректный адрес прокси.",
        });
    }
    if parse_port(&input.port).is_none() {
        issues.push(FieldIssue {
            field: Field::Port,
            message: "Порт должен быть от 1 до 65535.",
        });
    }
    if input.username.trim().is_empty() && !input.password.is_empty() {
        issues.push(FieldIssue {
            field: Field::Username,
            message: "Укажите логин или очистите пароль.",
        });
    }
    if input.username.contains(':') {
        issues.push(FieldIssue {
            field: Field::Username,
            message: "Логин не должен содержать двоеточие.",
        });
    }
    if input.username.chars().any(|c| c.is_control())
        || input.password.chars().any(|c| c.is_control())
    {
        issues.push(FieldIssue {
            field: Field::Username,
            message: "Управляющие символы недопустимы.",
        });
    }
    issues
}

/// Import result carried back into the profile editor.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedProfile {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
}

pub fn parse_import(raw: &str) -> Result<ImportedProfile, String> {
    let input = raw.trim();
    if input.is_empty() {
        return Err("Вставьте строку прокси.".into());
    }
    if input.chars().any(|c| c.is_control()) {
        return Err("Строка содержит недопустимые символы.".into());
    }
    if let Some(scheme_end) = input.find("://") {
        let scheme = input[..scheme_end].to_ascii_lowercase();
        if scheme != "http" {
            return Err(format!(
                "Схема «{}» не поддерживается. В этой версии доступен только HTTP-прокси.",
                scheme.to_ascii_uppercase()
            ));
        }
        let rest = &input[scheme_end + 3..];
        if rest.is_empty() {
            return Err("В строке прокси не указан адрес.".into());
        }
        if rest.contains('/') || rest.contains('?') || rest.contains('#') {
            return Err("Уберите путь и параметры из строки прокси.".into());
        }
        let (userinfo, host_port) = match rest.rfind('@') {
            Some(pos) => (Some(&rest[..pos]), &rest[pos + 1..]),
            None => (None, rest),
        };
        let (host, port) = split_host_port(host_port)?;
        let (username, password) = match userinfo {
            Some(info) if !info.is_empty() => {
                let (user, pass) = match info.split_once(':') {
                    Some((u, p)) => (u, p),
                    None => (info, ""),
                };
                (percent_decode(user)?, percent_decode(pass)?)
            }
            _ => (String::new(), String::new()),
        };
        let draft = ImportedProfile {
            host,
            port,
            username,
            password,
        };
        validate_import(&draft)?;
        return Ok(draft);
    }

    // host:port[:username[:password]], with optional [IPv6] host.
    let (host, rest) =
        if let Some(stripped) = input.strip_prefix('[') {
            let close = stripped
                .find(']')
                .ok_or("Не найдена закрывающая скобка IPv6-адреса.")?;
            let host = stripped[..close].to_string();
            let after = &stripped[close + 1..];
            let after = after
                .strip_prefix(':')
                .ok_or("После IPv6-адреса должен идти порт.")?;
            (host, after)
        } else {
            match input.split_once(':') {
                Some((host, rest)) => (host.to_string(), rest),
                None => return Err(
                    "Формат: host:port, host:port:user:password или http://user:pass@host:port."
                        .into(),
                ),
            }
        };
    let mut parts = rest.splitn(3, ':');
    let port_text = parts.next().unwrap_or("");
    let username = parts.next().unwrap_or("").to_string();
    let password = parts.next().unwrap_or("").to_string();
    let port = parse_port(port_text).ok_or("Порт должен быть числом от 1 до 65535.")?;
    let draft = ImportedProfile {
        host,
        port,
        username,
        password,
    };
    validate_import(&draft)?;
    Ok(draft)
}

fn split_host_port(value: &str) -> Result<(String, u16), String> {
    if let Some(stripped) = value.strip_prefix('[') {
        let close = stripped
            .find(']')
            .ok_or("Не найдена закрывающая скобка IPv6-адреса.")?;
        let host = stripped[..close].to_string();
        let after = &stripped[close + 1..];
        let port_text = after
            .strip_prefix(':')
            .ok_or("Укажите порт прокси после IPv6-адреса.")?;
        let port = parse_port(port_text).ok_or("Порт должен быть числом от 1 до 65535.")?;
        return Ok((host, port));
    }
    let (host, port_text) = value
        .rsplit_once(':')
        .ok_or("Укажите порт прокси: host:port.")?;
    let port = parse_port(port_text).ok_or("Порт должен быть числом от 1 до 65535.")?;
    Ok((host.to_string(), port))
}

fn validate_import(draft: &ImportedProfile) -> Result<(), String> {
    if !is_valid_host(&draft.host) {
        return Err("Некорректный адрес прокси.".into());
    }
    if draft.username.contains(':') {
        return Err("Логин не должен содержать двоеточие.".into());
    }
    if draft.username.chars().any(|c| c.is_control())
        || draft.password.chars().any(|c| c.is_control())
    {
        return Err("Управляющие символы в учётных данных недопустимы.".into());
    }
    Ok(())
}

/// Builds an authenticated proxy URL for the child process environment.
/// The caller must wipe the returned string after use.
pub fn proxy_url(profile: &Profile, password: &str) -> String {
    let host = if profile.host.contains(':') {
        format!("[{}]", profile.host)
    } else {
        profile.host.clone()
    };
    if profile.username.is_empty() {
        format!("http://{host}:{}", profile.port)
    } else {
        format!(
            "http://{}:{}@{host}:{}",
            percent_encode(&profile.username),
            percent_encode(password),
            profile.port
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(name: &str, host: &str, port: &str, user: &str, pass: &str) -> DraftInput {
        DraftInput {
            name: name.into(),
            host: host.into(),
            port: port.into(),
            username: user.into(),
            password: pass.into(),
        }
    }

    #[test]
    fn validates_plain_profile() {
        assert!(
            validate_draft(&draft("Tokyo", "198.51.100.42", "8080", "user", "pass")).is_empty()
        );
        assert_eq!(validate_draft(&draft("", "host", "0", "", "")).len(), 2);
        assert!(validate_draft(&draft("A", "bad host", "70000", "", "")).len() >= 2);
    }

    #[test]
    fn imports_colon_and_url_forms() {
        let a = parse_import("198.51.100.42:8080:alice:s3cret").unwrap();
        assert_eq!(a.host, "198.51.100.42");
        assert_eq!(a.port, 8080);
        assert_eq!(a.username, "alice");
        assert_eq!(a.password, "s3cret");

        let b = parse_import("http://alice:p%40ss%3Aword@gate.example.com:8080").unwrap();
        assert_eq!(b.host, "gate.example.com");
        assert_eq!(b.port, 8080);
        assert_eq!(b.username, "alice");
        assert_eq!(b.password, "p@ss:word");

        let c = parse_import("10.0.0.1:8080").unwrap();
        assert!(c.username.is_empty());
        assert!(parse_import("socks5://u:p@h:1").is_err());
    }

    #[test]
    fn handles_ipv6() {
        let a = parse_import("[2001:db8::1]:8080:user:pass").unwrap();
        assert_eq!(a.host, "2001:db8::1");
        let p = Profile {
            id: "1".into(),
            name: "v6".into(),
            protocol: Protocol::Http,
            host: "2001:db8::1".into(),
            port: 8080,
            username: "u s".into(),
            last_check: None,
        };
        assert_eq!(p.address(), "[2001:db8::1]:8080");
        assert_eq!(
            proxy_url(&p, "p@ss"),
            "http://u%20s:p%40ss@[2001:db8::1]:8080"
        );
    }

    #[test]
    fn fresh_check_age() {
        let mut p = Profile {
            id: "1".into(),
            name: "x".into(),
            protocol: Protocol::Http,
            host: "h".into(),
            port: 1,
            username: String::new(),
            last_check: None,
        };
        assert!(!p.last_check_fresh(900));
        p.last_check = Some(CheckRecord {
            at_unix: crate::util::now_unix(),
            ok: true,
            ..Default::default()
        });
        assert!(p.last_check_fresh(900));
    }
}
