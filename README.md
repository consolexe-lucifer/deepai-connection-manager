# DeepAI Connection Manager

[Русская версия (README.ru.md)](README.ru.md)

**DeepAI Connection Manager** is an independent, lightweight native Windows utility written in Rust (`Win32` / `GDI+` / `WinHTTP` / `DPAPI`). It manages HTTP proxy profiles, verifies proxy connectivity and exit IP details, and launches an existing installation of **DeepAI Code** with per-process proxy environment variables.

> [!IMPORTANT]
> - **Unofficial utility:** DeepAI Connection Manager is an independent third-party tool and is **not** an official DeepAI product or affiliated with DeepAI.
> - **No bundled client:** This repository and its releases do **not** include or redistribute `DeepAI Code.exe` or any closed-source DeepAI components. You must install DeepAI Code separately.
> - **No circumvention guarantees:** This utility only configures standard per-process `HTTP_PROXY` / `HTTPS_PROXY` environment variables. It does **not** bypass server-side rate limits, quotas, account checks, or guarantee access to any models.
> - **Unsigned executable:** The prebuilt release `.exe` is **not digitally signed** with an Authenticode certificate. Windows SmartScreen may display a warning on first run. Always verify the SHA-256 checksum against `SHA256SUMS.txt` or build from source.

## Features

- **Native Win32 UI:** Compact Windows desktop interface using `GDI+` and DWM styling with System, Light, and Dark themes (current UI text is in Russian).
- **HTTP Proxy Profiles:** Add, edit, switch, and delete HTTP proxy profiles (IPv4, hostname, or `[IPv6]` with port and optional username/password).
- **Quick Import:** Paste `host:port`, `host:port:user:password`, or `http://user:pass@host:port` to populate fields automatically.
- **Two-Stage Proxy Check (Explicit, No Direct Fallback):**
  1. Plain TCP reachability probe to the proxy endpoint.
  2. Explicit HTTPS request routed *through* the proxy via WinHTTP (`WINHTTP_ACCESS_TYPE_NAMED_PROXY` + Basic proxy auth) to `ipinfo.io/json` (with fallback to `api.ipify.org`) to inspect exit IP, country, city, ASN/ISP, and latency.
- **Per-Process Isolation (No System Proxy Changes):**
  - Never modifies Windows system-wide proxy, DNS, or routing settings.
  - Launches `DeepAI Code.exe` with `HTTP_PROXY` and `HTTPS_PROXY` set to the selected profile and `NO_PROXY` restricted to `localhost,127.0.0.1,::1,[::1]`.
  - Strips conflicting override variables (`ALL_PROXY`, `NODE_USE_ENV_PROXY`, `NODE_TLS_REJECT_UNAUTHORIZED`, `SSLKEYLOGFILE`, `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, `ELECTRON_ENABLE_LOGGING`).
  - Reads back the launched child process PEB environment via `ReadProcessMemory` to verify the proxy variables reached the process.
  - Never force-closes an already-running DeepAI Code instance.
- **Encrypted Credential Storage:** Proxy passwords are encrypted via Windows DPAPI (`CryptProtectData`, current-user scope) in `%LOCALAPPDATA%\DeepAI Connection Manager\secrets.bin`, separate from `settings.json`.
- **Tray & Autostart:** Optional minimize-to-tray behavior and Windows user-level autostart (`--autostart`).
- **Diagnostic Log:** Rotating log (`manager.log`, up to 256 KiB) recording state transitions and errors without proxy passwords.

## Installation

1. Download `DeepAI-Connection-Manager-v1.0.0-windows-x64.exe` (or `DeepAI-Connection-Manager-v1.0.0-windows-x64.zip`) and `SHA256SUMS.txt` from the [Releases](https://github.com/consolexe-lucifer/deepai-connection-manager/releases) page.
2. Verify the SHA-256 checksum in PowerShell:
   ```powershell
   Get-FileHash .\DeepAI-Connection-Manager-v1.0.0-windows-x64.exe -Algorithm SHA256
   ```
   Compare the output against `SHA256SUMS.txt`.
3. Place the executable in any folder of your choice and run it. No installer is required.

> [!NOTE]
> Because the binary is not code-signed, Windows Defender SmartScreen may prompt **"Windows protected your PC"**. Click **More info** → **Run anyway** only after verifying the SHA-256 hash.

## Setup & Usage

1. **Locate DeepAI Code:** On startup, the manager automatically checks standard installation paths (`%LOCALAPPDATA%\Programs\deepai-code-desktop`, `%ProgramFiles%\DeepAI Code`, `%ProgramFiles%\deepai-code-desktop`, `%ProgramFiles%\Programs\deepai-code-desktop`). If needed, click **Обзор…** (Browse) to select `DeepAI Code.exe` manually.
2. **Add a Proxy Profile:** Click **Добавить** (Add).
   - Either paste a proxy string into **ИМПОРТ ПРОКСИ** (`host:port`, `host:port:user:password`, or `http://user:pass@host:port`) and click **Импорт**, or fill in Profile Name, Host/IP, Port, Username, and Password manually.
   - Click **Сохранить профиль** (Save Profile).
3. **Check the Proxy:** Click **Проверить прокси** (Check Proxy) to verify TCP reachability, proxy authentication, exit IP, geolocation, and latency.
4. **Launch DeepAI Code:** Make sure no existing `DeepAI Code.exe` instance is running (the manager will focus an existing window rather than killing it), then click **Запустить DeepAI Code** (Launch DeepAI Code).

## Security

- Proxy passwords are protected with Windows DPAPI (`CryptProtectData`) bound to the current Windows user and machine.
- Passwords and authenticated proxy URLs are zeroed in memory after use and are never passed on the command line or written to `manager.log` or `settings.json`.
- See [SECURITY.md](SECURITY.md) for full details on the security model and vulnerability reporting.

## Building from Source

### Requirements

- Windows 10 / 11 (x64)
- Rust toolchain **1.80+** (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (MSVC linker)
- Optional: Windows 10/11 SDK (`rc.exe`) to embed the application icon and `VERSIONINFO` resources (if `rc.exe` is absent, Cargo still builds the binary without shell icon resources).

### Commands

```powershell
# Format check
cargo fmt --check

# Compile check and linter
cargo check --all-targets
cargo clippy --all-targets

# Isolated unit tests (no network calls)
cargo test --lib

# Release build (with path remapping to strip local filesystem paths)
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE\.cargo=/cargo --remap-path-prefix=$PWD=/workspace"
cargo build --release
```

The compiled executable is written to `target\release\deepai-connection-manager.exe`.

## Known Limitations

- **Windows x64 only:** Uses Win32 APIs (`WinHTTP`, `DPAPI`, `GDI+`) and 64-bit PEB offsets in `ReadProcessMemory`.
- **HTTP proxies only:** SOCKS4/SOCKS5 proxies are not supported in `v1.0.0`.
- **UI language:** Application interface and messages are currently in Russian.
- **No code signature:** Prebuilt binaries are unsigned.

## License

No open-source license has been selected yet (`license = "proprietary"` in `Cargo.toml`, no `LICENSE` file). All rights are reserved by the repository author until an explicit license is chosen. Third-party dependencies (`serde`, `serde_json`, `windows-sys`) are resolved from crates.io under their respective licenses.
