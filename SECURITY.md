# Security Policy

## Security Architecture

DeepAI Connection Manager is designed around local-only storage and process-level proxy isolation:

1. **Credential Encryption (Windows DPAPI)**
   - Proxy passwords are never saved in `settings.json` or `manager.log`.
   - Passwords are encrypted with `CryptProtectData` (`CRYPTPROTECT_UI_FORBIDDEN`, current-user scope) and application-specific entropy, then stored in `%LOCALAPPDATA%\DeepAI Connection Manager\secrets.bin`.
   - Encrypted credentials can only be decrypted by the same Windows user account on the same machine.

2. **In-Memory Handling**
   - Passwords and authenticated proxy URLs are zeroed (`wipe_string` / `wipe_u16` / `EnvPlan::drop`) immediately after WinHTTP checks or `CreateProcessW`.
   - Proxy credentials are never passed as command-line arguments.

3. **Process Environment Isolation**
   - System-wide Windows proxy, DNS, and routing settings are never modified.
   - Only the launched `DeepAI Code.exe` child process receives `HTTP_PROXY` and `HTTPS_PROXY`.
   - `NO_PROXY` is locked to `localhost,127.0.0.1,::1,[::1]`.
   - Conflicting or security-weakening variables (`ALL_PROXY`, `NODE_USE_ENV_PROXY`, `NODE_TLS_REJECT_UNAUTHORIZED`, `SSLKEYLOGFILE`, `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, `ELECTRON_ENABLE_LOGGING`) are stripped from the child environment.
   - The child process PEB environment block is read back via `ReadProcessMemory` to verify that the proxy configuration was applied cleanly.

4. **Explicit Proxy Checks**
   - Health checks connect over TCP to the proxy and issue an explicit WinHTTP request with `WINHTTP_ACCESS_TYPE_NAMED_PROXY`. There is no direct fallback if the proxy is unreachable or rejects authentication.

5. **Binary Distribution & Verification**
   - Release binaries are compiled with `--remap-path-prefix` so local build machine paths are not embedded in the executable.
   - Prebuilt `.exe` artifacts for `v1.0.0` are **not digitally signed** (no Authenticode certificate). Always verify downloaded files using the published `SHA256SUMS.txt` before running them.

## Reporting a Vulnerability

If you discover a security vulnerability in DeepAI Connection Manager, please do **not** open a public issue containing sensitive details or exploit material. Use GitHub's private vulnerability reporting (Security Advisories) on this repository when public, or contact the repository owner privately.
