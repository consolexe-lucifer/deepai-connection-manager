<div align="center">

# DeepAI Connection Manager

**A lightweight native Windows proxy connection manager for DeepAI Code, written in Rust.**

![Platform: Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4?style=flat-square)
![Language: Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-000000?style=flat-square&logo=rust)
![Release: v1.0.0](https://img.shields.io/badge/release-v1.0.0-177746?style=flat-square)

**English** · [Русский (README.ru.md)](README.ru.md) · [Security (SECURITY.md)](SECURITY.md) · [Changelog (CHANGELOG.md)](CHANGELOG.md)

</div>

---

**DeepAI Connection Manager** is an independent, lightweight native Windows utility written in Rust (`Win32` / `GDI+` / `WinHTTP` / `DPAPI`). It manages HTTP proxy profiles, checks proxy connectivity and exit IP details, and launches an existing installation of **DeepAI Code** with isolated per-process proxy environment variables — without changing Windows system proxy settings.

> [!IMPORTANT]
> - **Unofficial utility:** DeepAI Connection Manager is an independent third-party tool and is **not** an official DeepAI product or affiliated with DeepAI.
> - **No bundled client:** This repository and its releases do **not** include or redistribute `DeepAI Code.exe` or any closed-source DeepAI components. You must install DeepAI Code separately.
> - **No circumvention guarantees:** This utility only configures standard per-process `HTTP_PROXY` / `HTTPS_PROXY` environment variables. It does **not** bypass server-side rate limits, quotas, account checks, or guarantee access to any models.
> - **Unsigned executable:** The prebuilt release `.exe` is **not digitally signed** with an Authenticode certificate. Windows SmartScreen may display a warning on first run. Always verify the SHA-256 checksum against `SHA256SUMS.txt` or build from source.

## Screenshots

*All values shown below use documentation/placeholder addresses (`198.51.100.42:8080`, `AS64496`).*

<table>
  <tr>
    <th align="center">Light Theme</th>
    <th align="center">Dark Theme</th>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/screenshots/light.png" alt="DeepAI Connection Manager - Light Theme" width="420">
    </td>
    <td align="center">
      <img src="docs/screenshots/dark.png" alt="DeepAI Connection Manager - Dark Theme" width="420">
    </td>
  </tr>
</table>

## Features

| Area | Details |
| --- | --- |
| **Native Win32 UI** | Compact desktop window built with `GDI+` and DWM styling supporting **System**, **Light**, and **Dark** themes (UI text is in Russian). |
| **Proxy Profiles** | Create, edit, switch, and delete HTTP proxy profiles (IPv4, hostname, or `[IPv6]` with port and optional Basic credentials). |
| **Quick Import** | Paste `host:port`, `host:port:user:password`, or `http://user:pass@host:port` to fill profile fields in one click. |
| **Explicit Proxy Check** | 1) TCP reachability probe to the proxy.<br>2) Explicit HTTPS request *through* the proxy via WinHTTP (`WINHTTP_ACCESS_TYPE_NAMED_PROXY`, no direct fallback) to `ipinfo.io/json` (fallback `api.ipify.org`) showing exit IP, country, city, ASN/ISP, and latency. |
| **Per-Process Isolation** | Never alters system-wide proxy, DNS, or routing settings. Sets `HTTP_PROXY`, `HTTPS_PROXY`, and loopback-only `NO_PROXY` (`localhost,127.0.0.1,::1,[::1]`) solely for the launched child process. |
| **Override Stripping & PEB Check** | Strips conflicting variables (`ALL_PROXY`, `NODE_USE_ENV_PROXY`, `NODE_TLS_REJECT_UNAUTHORIZED`, `SSLKEYLOGFILE`, `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, `ELECTRON_ENABLE_LOGGING`) and reads back the child process PEB environment via `ReadProcessMemory`. |
| **DPAPI Storage** | Passwords are encrypted using Windows DPAPI (`CryptProtectData`, current-user scope) in `%LOCALAPPDATA%\DeepAI Connection Manager\secrets.bin`, separate from `settings.json`. |
| **Tray & Autostart** | Optional minimize-to-tray behavior, user-level Windows autostart (`--autostart`), and rotating credential-free diagnostic log (`manager.log`, max 256 KiB). |

## Installation

1. Download `DeepAI-Connection-Manager-v1.0.0-windows-x64.exe` (or `DeepAI-Connection-Manager-v1.0.0-windows-x64.zip`) and `SHA256SUMS.txt` from the [Releases](https://github.com/consolexe-lucifer/deepai-connection-manager/releases/tag/v1.0.0) page.
2. Verify the SHA-256 checksum in PowerShell:
   ```powershell
   Get-FileHash .\DeepAI-Connection-Manager-v1.0.0-windows-x64.exe -Algorithm SHA256
   ```
   Compare the hash with `SHA256SUMS.txt`.
3. Move the executable to any folder and launch it — no installer required.

> [!NOTE]
> Because the binary is not code-signed, Windows Defender SmartScreen may display **"Windows protected your PC"**. Click **More info** → **Run anyway** only after verifying the SHA-256 checksum.

## Setup & Usage

1. **Locate DeepAI Code:** On startup, the manager checks standard install directories (`%LOCALAPPDATA%\Programs\deepai-code-desktop`, `%ProgramFiles%\DeepAI Code`, `%ProgramFiles%\deepai-code-desktop`, `%ProgramFiles%\Programs\deepai-code-desktop`). Click **Обзор…** if you need to select `DeepAI Code.exe` manually.
2. **Add a Proxy Profile:** Click **Добавить**.
   - Paste a proxy string into **ИМПОРТ ПРОКСИ** (`host:port`, `host:port:user:password`, or `http://user:pass@host:port`) and click **Импорт**, or enter fields manually.
   - Click **Сохранить профиль**.
3. **Verify Connectivity:** Click **Проверить прокси** to test TCP reachability, proxy authentication, exit IP, geolocation, and latency.
4. **Launch DeepAI Code:** Ensure no existing `DeepAI Code.exe` instance is running (the manager focuses an existing window rather than force-closing it), then click **Запустить DeepAI Code**.

## Security

- Passwords are encrypted with Windows DPAPI (`CryptProtectData`) bound to the current Windows user and machine.
- Credentials and authenticated proxy URLs are wiped from memory after use and are never passed on the command line or written to `manager.log` or `settings.json`.
- See [SECURITY.md](SECURITY.md) for the full threat model and reporting instructions.

## Building from Source

### Requirements

- Windows 10 / 11 (x64)
- Rust **1.80+** (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (MSVC linker)
- Optional: Windows 10/11 SDK (`rc.exe`) to embed the application icon and `VERSIONINFO` resources (without `rc.exe`, Cargo still compiles the binary without shell icon resources).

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

Output binary: `target\release\deepai-connection-manager.exe`.

## Known Limitations

- **Windows x64 only:** Relies on Win32 APIs (`WinHTTP`, `DPAPI`, `GDI+`) and 64-bit PEB offsets in `ReadProcessMemory`.
- **HTTP proxies only:** SOCKS4/SOCKS5 proxies are not supported in `v1.0.0`.
- **UI language:** Interface labels and diagnostic messages are currently in Russian.
- **No code signature:** Prebuilt binaries are unsigned.

## License

No open-source license has been selected yet (`license = "proprietary"` in `Cargo.toml`, no `LICENSE` file). All rights are reserved by the repository author until an explicit license is chosen. Third-party dependencies (`serde`, `serde_json`, `windows-sys`) are fetched from crates.io under their respective licenses.
