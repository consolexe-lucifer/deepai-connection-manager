//! Finds, launches and tracks the original DeepAI Code client.
//!
//! Launch mechanism (verified against the reference scripts): DeepAI Code is
//! started with an environment that contains HTTP_PROXY/HTTPS_PROXY pointing at
//! the authenticated HTTP proxy, NO_PROXY restricted to loopback and no
//! conflicting overrides. Credentials never appear in the command line, and
//! the child environment is read back from the process PEB to confirm that the
//! proxy really reached the app. Existing instances are never force-closed.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, CREATE_NO_WINDOW,
    CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    STARTUPINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow,
    ShowWindow, SW_RESTORE,
};

use crate::process_env::{build_child_env, env_value, snapshot, verify_child_env, EnvVerification};
use crate::util::wide;

pub const PROCESS_NAME: &str = "DeepAI Code.exe";

/// Checks whether a process is still running.
fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return false;
    }
    let mut code = 0u32;
    let ok = unsafe { GetExitCodeProcess(handle, &mut code) };
    unsafe { CloseHandle(handle) };
    ok != 0 && code == 259
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRecord {
    pub pid: u32,
    pub exe: PathBuf,
    pub started_unix: i64,
    pub profile_id: String,
    pub profile_name: String,
}

pub struct RunningClient {
    pub pid: u32,
    pub window: Option<HWND>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningState {
    /// The client we started is gone.
    NotRunning,
    /// Our client runs.
    Running,
    /// A DeepAI Code instance we did not start is running.
    Foreign,
}

pub fn find_processes(exe_name: &str) -> Vec<u32> {
    let mut pids = Vec::new();
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot.is_null() || snapshot == (-1isize) as HANDLE {
        return pids;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) };
    while ok != 0 {
        let name_end = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..name_end]);
        if name.eq_ignore_ascii_case(exe_name) && entry.th32ProcessID != 0 {
            pids.push(entry.th32ProcessID);
        }
        ok = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    unsafe { CloseHandle(snapshot) };
    pids
}

pub fn process_exe(pid: u32) -> Option<PathBuf> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
    unsafe { CloseHandle(handle) };
    if ok == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buf[..size as usize],
    )))
}

fn same_exe(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

pub fn state(record: Option<&LaunchRecord>, expected_exe: &Path) -> (RunningState, Option<u32>) {
    if let Some(record) = record {
        if pid_alive(record.pid) {
            return (RunningState::Running, Some(record.pid));
        }
    }
    if let Some(pid) = find_processes(PROCESS_NAME).into_iter().next() {
        if process_exe(pid)
            .map(|p| same_exe(&p, expected_exe))
            .unwrap_or(false)
        {
            return (RunningState::Foreign, Some(pid));
        }
    }
    (RunningState::NotRunning, None)
}

// ---- window discovery -------------------------------------------------------

struct WindowSearch {
    pid: u32,
    found: HWND,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, param: LPARAM) -> BOOL {
    let search = &mut *(param as *mut WindowSearch);
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == search.pid && unsafe { IsWindowVisible(hwnd) } != 0 {
        let mut title = [0u16; 256];
        let len = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
        if len > 0 {
            search.found = hwnd;
            return 0;
        }
    }
    1
}

pub fn find_window(pid: u32) -> Option<HWND> {
    let mut search = WindowSearch {
        pid,
        found: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(
            Some(enum_windows_proc),
            &mut search as *mut WindowSearch as LPARAM,
        );
    }
    if search.found.is_null() {
        None
    } else {
        Some(search.found)
    }
}

#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn focus_window(hwnd: HWND) -> bool {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd) != 0
    }
}

/// Waits briefly for the client's main window after launch.
pub fn wait_for_window(pid: u32, timeout: Duration) -> Option<HWND> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(hwnd) = find_window(pid) {
            return Some(hwnd);
        }
        if !pid_alive(pid) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    find_window(pid)
}

/// Is the client still alive (our process tree or our main process)?
pub fn still_running(record: &LaunchRecord) -> bool {
    if pid_alive(record.pid) {
        return true;
    }
    find_processes(PROCESS_NAME).into_iter().any(|pid| {
        process_exe(pid)
            .map(|p| same_exe(&p, &record.exe))
            .unwrap_or(false)
    })
}

// ---- locating the executable ------------------------------------------------

const EXE_NAME: &str = "DeepAI Code.exe";

fn exists(exe: &Path) -> bool {
    exe.is_file()
}

pub fn from_version_folder(version_dir: &Path) -> Option<PathBuf> {
    let candidate = version_dir.join(EXE_NAME);
    if exists(&candidate) {
        Some(candidate)
    } else {
        None
    }
}

fn newest_version_dir(root: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.retain(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| {
                n.chars()
                    .next()
                    .map(|c| c.is_ascii_digit())
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    });
    dirs.sort_by_key(|a| version_key(a));
    dirs.pop()
}

fn version_key(path: &Path) -> Vec<u32> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|name| {
            let mut parts: Vec<u32> = name
                .split('-')
                .next()
                .unwrap_or(name)
                .split('.')
                .map(|part| {
                    part.chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse::<u32>()
                        .unwrap_or(0)
                })
                .collect();
            parts.push(u32::from(!name.contains('-')));
            parts
        })
        .unwrap_or_default()
}

pub fn install_roots(local_app_data: &Path, program_files: &Path) -> Vec<PathBuf> {
    vec![
        local_app_data.join("Programs").join("deepai-code-desktop"),
        program_files.join("DeepAI Code"),
        program_files.join("deepai-code-desktop"),
        program_files.join("Programs").join("deepai-code-desktop"),
    ]
}

pub fn detect_install(local_app_data: &Path, program_files: &Path) -> Option<PathBuf> {
    for root in install_roots(local_app_data, program_files) {
        if let Some(exe) = from_version_folder(&root) {
            return Some(exe);
        }
        if let Some(dir) = newest_version_dir(&root) {
            if let Some(exe) = from_version_folder(&dir) {
                return Some(exe);
            }
        }
    }
    None
}

pub fn default_local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\"))
}

pub fn default_program_files() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Program Files"))
}

pub fn detect_default_install() -> Option<PathBuf> {
    detect_install(&default_local_app_data(), &default_program_files())
}

// ---- global proxy setting notice -------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemProxy {
    Disabled,
    Enabled(String),
    Unknown,
}

pub fn system_proxy() -> SystemProxy {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
    let mut enable = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            wide("ProxyEnable").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut enable as *mut u32 as *mut std::ffi::c_void,
            &mut size,
        )
    };
    if status != 0 {
        return SystemProxy::Unknown;
    }
    if enable == 0 {
        return SystemProxy::Disabled;
    }
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            wide("ProxyServer").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut std::ffi::c_void,
            &mut size,
        )
    };
    if status != 0 {
        return SystemProxy::Unknown;
    }
    let text = String::from_utf16_lossy(&buf);
    let text = text.trim_end_matches('\0').to_string();
    SystemProxy::Enabled(mask_proxy_setting(&text))
}

/// Removes any userinfo from the system proxy string before it is logged.
pub fn mask_proxy_setting(value: &str) -> String {
    value
        .split(';')
        .map(|item| {
            let (prefix, endpoint) = item
                .split_once('=')
                .map_or(("", item), |(key, rest)| (key, rest));
            let masked = match endpoint.rfind('@') {
                Some(pos) => format!("***@{}", &endpoint[pos + 1..]),
                None => endpoint.to_string(),
            };
            if prefix.is_empty() {
                masked
            } else {
                format!("{prefix}={masked}")
            }
        })
        .collect::<Vec<_>>()
        .join(";")
}

// ---- autostart --------------------------------------------------------------

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "DeepAI Connection Manager";

pub fn autostart_enabled() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(RUN_VALUE).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut std::ffi::c_void,
            &mut size,
        )
    };
    status == 0
}

pub fn set_autostart(exe: &Path, enabled: bool) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };
    let mut key: windows_sys::Win32::System::Registry::HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if status != 0 {
        return Err("Не удалось открыть раздел автозапуска Windows.".into());
    }
    let result = if enabled {
        let command = format!("\"{}\" --autostart", exe.display());
        let data = wide(&command);
        unsafe {
            RegSetValueExW(
                key,
                wide(RUN_VALUE).as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteValueW(key, wide(RUN_VALUE).as_ptr()) }
    };
    unsafe { RegCloseKey(key) };
    if result != 0 && !(!enabled && result == 2) {
        return Err(format!("Не удалось обновить автозапуск (код {result})."));
    }
    Ok(())
}

// ---- launching --------------------------------------------------------------

pub struct LaunchRequest<'a> {
    pub exe: &'a Path,
    pub proxy_url: &'a str,
}

pub struct LaunchOutcome {
    pub pid: u32,
    pub verification: EnvVerification,
}

fn read_child_environment(pid: u32) -> Option<Vec<u16>> {
    extern "system" {
        fn NtQueryInformationProcess(
            process_handle: HANDLE,
            process_information_class: u32,
            process_information: *mut std::ffi::c_void,
            process_information_length: u32,
            return_length: *mut u32,
        ) -> i32;
    }
    // PROCESS_BASIC_INFORMATION (x64): PebBaseAddress is the second pointer.
    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const PROCESS_VM_READ_FLAG: u32 = 0x0010;
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ_FLAG, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut info = [0usize; 6];
    let mut returned = 0u32;
    let status = unsafe {
        NtQueryInformationProcess(
            handle,
            0,
            info.as_mut_ptr() as *mut std::ffi::c_void,
            (info.len() * std::mem::size_of::<usize>()) as u32,
            &mut returned,
        )
    };
    if status != 0 || info[1] == 0 {
        unsafe { CloseHandle(handle) };
        return None;
    }
    let peb = info[1];
    let read_ptr = |address: usize| -> Option<usize> {
        let mut value = 0usize;
        let mut read = 0usize;
        let ok = unsafe {
            ReadProcessMemory(
                handle,
                address as *const std::ffi::c_void,
                &mut value as *mut usize as *mut std::ffi::c_void,
                std::mem::size_of::<usize>(),
                &mut read,
            )
        };
        if ok == 0 || read != std::mem::size_of::<usize>() {
            None
        } else {
            Some(value)
        }
    };
    // PEB->ProcessParameters (offset 0x20) then ProcessParameters->Environment
    // (RTL_USER_PROCESS_PARAMETERS, UNICODE_STRING at 0x80): buffer pointer.
    let result = (|| {
        let params = read_ptr(peb + 0x20)?;
        let env_ptr = read_ptr(params + 0x80)?;
        if env_ptr == 0 {
            return None;
        }
        let mut block: Vec<u16> = Vec::new();
        let mut address = env_ptr;
        loop {
            let mut chunk = [0u16; 4096];
            let mut read = 0usize;
            let ok = unsafe {
                ReadProcessMemory(
                    handle,
                    address as *const std::ffi::c_void,
                    chunk.as_mut_ptr() as *mut std::ffi::c_void,
                    chunk.len() * 2,
                    &mut read,
                )
            };
            if ok == 0 {
                break;
            }
            let units = read / 2;
            if units == 0 {
                break;
            }
            block.extend_from_slice(&chunk[..units]);
            if block.windows(2).any(|pair| pair == [0, 0]) {
                break;
            }
            address += units * 2;
            if block.len() > 1 << 20 {
                break;
            }
        }
        if block.is_empty() {
            None
        } else {
            Some(block)
        }
    })();
    unsafe { CloseHandle(handle) };
    result
}

pub fn read_env_of(pid: u32) -> Option<Vec<u16>> {
    read_child_environment(pid)
}

pub fn env_value_of(pid: u32, key: &str) -> Option<String> {
    read_child_environment(pid).and_then(|block| env_value(&block, key))
}

pub fn launch(request: LaunchRequest<'_>) -> Result<LaunchOutcome, String> {
    if !request.exe.is_file() {
        return Err("Исполняемый файл DeepAI Code не найден. Укажите путь в настройках.".into());
    }
    let working_dir = request.exe.parent().map(|dir| wide(&dir.to_string_lossy()));
    let base = snapshot();
    let mut plan = build_child_env(&base, request.proxy_url);
    let mut app = wide(&request.exe.to_string_lossy());
    let mut cmd: Vec<u16> = format!("\"{}\"", request.exe.display())
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut startup: STARTUPINFOW = unsafe { std::mem::zeroed() };
    startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        CreateProcessW(
            app.as_mut_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
            plan.block.as_ptr() as *const std::ffi::c_void,
            working_dir
                .as_ref()
                .map_or(std::ptr::null(), |dir| dir.as_ptr()),
            &startup,
            &mut info,
        )
    };
    plan.wipe();
    if ok == 0 {
        let code = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        return Err(format!(
            "Windows не смогла запустить DeepAI Code (код {code})."
        ));
    }
    unsafe {
        CloseHandle(info.hThread);
    }
    let pid = info.dwProcessId;
    unsafe { CloseHandle(info.hProcess) };

    // Verify that the proxy environment actually reached the child process.
    let mut verification = read_env_of(pid)
        .map(|block| verify_child_env(&block, request.proxy_url))
        .unwrap_or(EnvVerification {
            proxy_set: false,
            proxy_ok: false,
            bypass_ok: false,
            stripped_ok: false,
        });
    if !verification.all_ok() {
        let deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < deadline {
            if let Some(block) = read_env_of(pid) {
                verification = verify_child_env(&block, request.proxy_url);
                if verification.all_ok() {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
    Ok(LaunchOutcome { pid, verification })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_dirs_sort_numerically() {
        let a = PathBuf::from("0.1.9");
        let b = PathBuf::from("0.1.10");
        assert!(version_key(&a) < version_key(&b));
        assert!(version_key(&PathBuf::from("1.0.0")) > version_key(&PathBuf::from("1.0.0-beta")));
    }

    #[test]
    fn detection_prefers_direct_exe() {
        let temp = std::env::temp_dir().join(format!("dcm-test-{}", std::process::id()));
        let root = temp.join("Programs").join("deepai-code-desktop");
        std::fs::create_dir_all(root.join("0.9.0")).unwrap();
        std::fs::write(root.join("0.9.0").join(EXE_NAME), b"x").unwrap();
        std::fs::create_dir_all(root.join("0.10.0")).unwrap();
        std::fs::write(root.join("0.10.0").join(EXE_NAME), b"x").unwrap();
        let found = detect_install(&temp, &temp.join("none")).expect("detected");
        assert!(
            found.ends_with("0.10.0\\DeepAI Code.exe") || found.ends_with("0.10.0/DeepAI Code.exe")
        );
        std::fs::write(root.join(EXE_NAME), b"x").unwrap();
        let direct = detect_install(&temp, &temp.join("none")).expect("direct");
        assert!(direct.ends_with(EXE_NAME) && direct.parent() == Some(root.as_path()));
        std::fs::remove_dir_all(&temp).ok();
    }

    #[test]
    fn proxy_setting_is_masked() {
        assert_eq!(
            mask_proxy_setting("http=u:p@1.2.3.4:80;https=1.2.3.4:443"),
            "http=***@1.2.3.4:80;https=1.2.3.4:443"
        );
    }
}
