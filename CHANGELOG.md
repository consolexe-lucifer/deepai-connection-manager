# Changelog

## [1.0.0] - 2026-12-08

### Added
- Native Windows (`Win32` / `GDI+`) proxy profile manager for launching an installed `DeepAI Code.exe` with isolated per-process proxy environment variables.
- Profile CRUD and quick import (`host:port`, `host:port:user:password`, `http://user:pass@host:port`) with IPv4, hostname, and `[IPv6]` support.
- Windows DPAPI (`CryptProtectData`, current-user scope) credential storage in `%LOCALAPPDATA%\DeepAI Connection Manager\secrets.bin`, separated from `settings.json`.
- Explicit two-stage proxy health check (TCP connect + WinHTTP HTTPS check with Basic proxy auth and no direct fallback) displaying exit IP, country, city, ASN/ISP, and latency.
- Per-process environment isolation (`HTTP_PROXY`, `HTTPS_PROXY`, loopback-restricted `NO_PROXY`) with stripping of conflicting Node/Electron/TLS variables and PEB environment verification via `ReadProcessMemory`.
- System, Light, and Dark UI theme modes, system tray integration, optional Windows user autostart (`--autostart`), and rotating credential-free diagnostic logging.
- Embedded application icon (`assets/app.ico`) and `VERSIONINFO` resources via `build.rs` when Windows SDK `rc.exe` is available.
- Isolated unit tests (`cargo test --lib`) and GitHub Actions CI workflow for Windows x64.

### Notes
- Release binaries are **not** Authenticode code-signed; verify downloads using `SHA256SUMS.txt`.
