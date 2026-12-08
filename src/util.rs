//! Small shared helpers: UTF-16 conversions, RFC 3986 encoding, base64,
//! Russian date formatting and country names.

use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

pub const LOCAL_LOOPBACK_BYPASS: &str = "localhost,127.0.0.1,::1,[::1]";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide_lossy(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Best-effort wipe of secret material held in a String.
pub fn wipe_string(s: &mut String) {
    if s.is_empty() {
        return;
    }
    unsafe {
        std::ptr::write_bytes(s.as_mut_ptr(), 0, s.len());
    }
    s.clear();
}

pub fn wipe_u16(buf: &mut [u16]) {
    unsafe {
        std::ptr::write_bytes(buf.as_mut_ptr(), 0, buf.len());
    }
}

pub fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for &b in value.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn percent_decode(value: &str) -> Result<String, String> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err("Некорректная последовательность процентов в строке прокси.".into());
            }
            let hi = hex_value(bytes[i + 1])
                .ok_or("Некорректная последовательность процентов в строке прокси.")?;
            let lo = hex_value(bytes[i + 2])
                .ok_or("Некорректная последовательность процентов в строке прокси.")?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|_| "Строка прокси содержит некорректную UTF-8 последовательность.".to_string())
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(text: &str) -> Result<Vec<u8>, String> {
    let mut table = [255u8; 256];
    for (i, &c) in B64.iter().enumerate() {
        table[c as usize] = i as u8;
    }
    let cleaned: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.len() % 4 != 0 {
        return Err("Повреждённые данные учётных данных.".into());
    }
    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
    for chunk in cleaned.chunks(4) {
        let mut n = 0u32;
        let mut pad = 0;
        for (i, &b) in chunk.iter().enumerate() {
            let v = if b == b'=' {
                if i < 2 {
                    return Err("Повреждённые данные учётных данных.".into());
                }
                pad += 1;
                0
            } else {
                let v = table[b as usize];
                if v == 255 {
                    return Err("Повреждённые данные учётных данных.".into());
                }
                v as u32
            };
            n = (n << 6) | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug)]
pub struct LocalStamp {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub weekday: u16,
}

#[cfg(test)]
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Converts a UNIX timestamp into local wall-clock time.
pub fn local_from_unix(unix: i64) -> Option<LocalStamp> {
    let ticks = unix
        .checked_mul(10_000_000)?
        .checked_add(116_444_736_000_000_000)?;
    let file_time = FILETIME {
        dwLowDateTime: (ticks & 0xFFFF_FFFF) as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
    if unsafe { FileTimeToSystemTime(&file_time, &mut utc) } == 0 {
        return None;
    }
    let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) } == 0 {
        return None;
    }
    Some(LocalStamp {
        year: local.wYear,
        month: local.wMonth,
        day: local.wDay,
        hour: local.wHour,
        minute: local.wMinute,
        second: local.wSecond,
        weekday: local.wDayOfWeek,
    })
}

pub fn local_now() -> LocalStamp {
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    LocalStamp {
        year: st.wYear,
        month: st.wMonth,
        day: st.wDay,
        hour: st.wHour,
        minute: st.wMinute,
        second: st.wSecond,
        weekday: st.wDayOfWeek,
    }
}

pub fn local_date_days(stamp: LocalStamp) -> i64 {
    days_from_civil(stamp.year as i64, stamp.month as u32, stamp.day as u32)
}

pub fn day_difference(a: LocalStamp, b: LocalStamp) -> i64 {
    local_date_days(b) - local_date_days(a)
}

const MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

pub fn month_name(month: u16) -> &'static str {
    MONTHS[(month.clamp(1, 12) - 1) as usize]
}

/// "сегодня в 14:32", "вчера в 09:10", "12 марта в 18:04" or "12 марта 2024".
pub fn format_moment(unix: i64) -> String {
    let Some(stamp) = local_from_unix(unix) else {
        return "неизвестно".into();
    };
    let now = local_now();
    let diff = day_difference(stamp, now);
    let time = format!("{:02}:{:02}", stamp.hour, stamp.minute);
    if diff == 0 {
        format!("сегодня в {time}")
    } else if diff == 1 {
        format!("вчера в {time}")
    } else if stamp.year == now.year {
        format!("{} {} в {time}", stamp.day, month_name(stamp.month))
    } else {
        format!("{} {} {}", stamp.day, month_name(stamp.month), stamp.year)
    }
}

pub fn format_stamp(stamp: LocalStamp) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute, stamp.second
    )
}

pub fn country_name(code: &str) -> String {
    let upper = code.trim().to_ascii_uppercase();
    let name = match upper.as_str() {
        "JP" => "Япония",
        "RU" => "Россия",
        "US" => "США",
        "GB" => "Великобритания",
        "DE" => "Германия",
        "NL" => "Нидерланды",
        "FR" => "Франция",
        "SG" => "Сингапур",
        "HK" => "Гонконг",
        "KR" => "Южная Корея",
        "CN" => "Китай",
        "TW" => "Тайвань",
        "CA" => "Канада",
        "AU" => "Австралия",
        "SE" => "Швеция",
        "CH" => "Швейцария",
        "FI" => "Финляндия",
        "NO" => "Норвегия",
        "DK" => "Дания",
        "PL" => "Польша",
        "CZ" => "Чехия",
        "AT" => "Австрия",
        "BE" => "Бельгия",
        "IE" => "Ирландия",
        "IT" => "Италия",
        "ES" => "Испания",
        "PT" => "Португалия",
        "TR" => "Турция",
        "AE" => "ОАЭ",
        "IL" => "Израиль",
        "IN" => "Индия",
        "ID" => "Индонезия",
        "TH" => "Таиланд",
        "VN" => "Вьетнам",
        "MY" => "Малайзия",
        "PH" => "Филиппины",
        "BR" => "Бразилия",
        "MX" => "Мексика",
        "AR" => "Аргентина",
        "CL" => "Чили",
        "ZA" => "ЮАР",
        "EG" => "Египет",
        "UA" => "Украина",
        "KZ" => "Казахстан",
        "BY" => "Беларусь",
        "GE" => "Грузия",
        "AM" => "Армения",
        "AZ" => "Азербайджан",
        "LT" => "Литва",
        "LV" => "Латвия",
        "EE" => "Эстония",
        "MD" => "Молдова",
        "RO" => "Румыния",
        "BG" => "Болгария",
        "HU" => "Венгрия",
        "GR" => "Греция",
        "HR" => "Хорватия",
        "RS" => "Сербия",
        "SK" => "Словакия",
        "SI" => "Словения",
        "IS" => "Исландия",
        "LU" => "Люксембург",
        "NZ" => "Новая Зеландия",
        "SA" => "Саудовская Аравия",
        "QA" => "Катар",
        "PK" => "Пакистан",
        "BD" => "Бангладеш",
        "LK" => "Шри-Ланка",
        "NP" => "Непал",
        "MN" => "Монголия",
        "KH" => "Камбоджа",
        "LA" => "Лаос",
        "MM" => "Мьянма",
        "BN" => "Бруней",
        "MO" => "Макао",
        "PR" => "Пуэрто-Рико",
        "CO" => "Колумбия",
        "PE" => "Перу",
        "VE" => "Венесуэла",
        "UY" => "Уругвай",
        "PY" => "Парагвай",
        "BO" => "Боливия",
        "EC" => "Эквадор",
        "CR" => "Коста-Рика",
        "PA" => "Панама",
        "DO" => "Доминикана",
        "GT" => "Гватемала",
        "NG" => "Нигерия",
        "KE" => "Кения",
        "MA" => "Марокко",
        "TN" => "Тунис",
        "DZ" => "Алжир",
        "GH" => "Гана",
        "ET" => "Эфиопия",
        "TZ" => "Танзания",
        "UG" => "Уганда",
        "MU" => "Маврикий",
        _ => "",
    };
    if name.is_empty() {
        upper
    } else {
        name.to_string()
    }
}

/// Splits an ipinfo-style organization string into ASN and provider name.
pub fn split_org(org: &str) -> (String, String) {
    let trimmed = org.trim();
    if let Some(rest) = trimmed.strip_prefix("AS") {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let asn = format!("AS{digits}");
            let isp = rest[digits.len()..].trim().to_string();
            return (asn, isp);
        }
    }
    (String::new(), trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_roundtrip() {
        let raw = "p@ss:w/rd%+# ";
        let encoded = percent_encode(raw);
        assert!(!encoded.contains(':'));
        assert_eq!(percent_decode(&encoded).unwrap(), raw);
    }

    #[test]
    fn base64_roundtrip() {
        for data in [
            b"".as_slice(),
            b"a",
            b"ab",
            b"abc",
            b"abcdef",
            &[0u8, 255, 1, 2, 3],
        ] {
            let text = base64_encode(data);
            assert_eq!(base64_decode(&text).unwrap(), data.to_vec());
        }
    }

    #[test]
    fn org_split() {
        let (asn, isp) = split_org("AS4713 NTT DOCOMO BUSINESS");
        assert_eq!(asn, "AS4713");
        assert_eq!(isp, "NTT DOCOMO BUSINESS");
        assert_eq!(split_org("Just ISP").0, "");
    }

    #[test]
    fn months_and_dates() {
        let days = days_from_civil(2025, 12, 7);
        let (y, m, d) = civil_from_days(days);
        assert_eq!((y, m, d), (2025, 12, 7));
        assert_eq!(month_name(3), "марта");
    }
}
