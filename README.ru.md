<div align="center">

# DeepAI Connection Manager

**Лёгкий нативный менеджер прокси-подключений для DeepAI Code под Windows, написанный на Rust.**

![Platform: Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4?style=flat-square)
![Language: Rust 1.80+](https://img.shields.io/badge/rust-1.80%2B-000000?style=flat-square&logo=rust)
![Release: v1.0.0](https://img.shields.io/badge/release-v1.0.0-177746?style=flat-square)

[English (README.md)](README.md) · **Русский** · [Безопасность (SECURITY.md)](SECURITY.md) · [Изменения (CHANGELOG.md)](CHANGELOG.md)

</div>

---

**DeepAI Connection Manager** — независимая лёгкая нативная Windows-утилита на Rust (`Win32` / `GDI+` / `WinHTTP` / `DPAPI`). Она управляет профилями HTTP-прокси, проверяет их доступность и выходной IP, а также запускает установленный у пользователя клиент **DeepAI Code** с изолированными переменными окружения — не изменяя системные настройки прокси Windows.

> [!IMPORTANT]
> - **Неофициальная утилита:** DeepAI Connection Manager — независимый сторонний инструмент, который **не является** официальным продуктом DeepAI и не связан с компанией DeepAI.
> - **Без закрытых компонентов:** Репозиторий и релизы **не содержат** `DeepAI Code.exe` или каких-либо закрытых компонентов оригинального DeepAI Code. Клиент должен быть установлен отдельно.
> - **Без обхода ограничений:** Утилита лишь передаёт стандартные переменные окружения `HTTP_PROXY` / `HTTPS_PROXY` дочернему процессу. Она **не обещает** обход серверных лимитов, квот или гарантированный доступ к каким-либо моделям.
> - **Нет цифровой подписи:** Готовый EXE из релиза **не подписан** цифровой подписью (Authenticode). Windows SmartScreen может показать предупреждение при первом запуске. Всегда проверяйте SHA-256 по `SHA256SUMS.txt` или собирайте проект из исходников.

## Скриншоты

*На скриншотах показаны исключительно вымышленные и обезличенные данные (`198.51.100.42:8080`, `AS64496`).*

<table>
  <tr>
    <th align="center">Светлая тема</th>
    <th align="center">Тёмная тема</th>
  </tr>
  <tr>
    <td align="center">
      <img src="docs/screenshots/light.png" alt="DeepAI Connection Manager — светлая тема" width="420">
    </td>
    <td align="center">
      <img src="docs/screenshots/dark.png" alt="DeepAI Connection Manager — тёмная тема" width="420">
    </td>
  </tr>
</table>

## Возможности

| Раздел | Описание |
| --- | --- |
| **Нативный интерфейс Win32** | Компактное окно на `GDI+` и DWM с поддержкой **Системной**, **Светлой** и **Тёмной** тем оформления. |
| **Профили HTTP-прокси** | Добавление, редактирование, переключение и удаление профилей (IPv4, домен или `[IPv6]`, порт, необязательные логин и пароль). |
| **Быстрый импорт** | Вставка строк формата `host:port`, `host:port:user:password` и `http://user:pass@host:port` в один клик. |
| **Явная проверка прокси** | 1) Проверка TCP-доступности прокси.<br>2) Явный HTTPS-запрос *через* прокси с помощью WinHTTP (`WINHTTP_ACCESS_TYPE_NAMED_PROXY`, без прямого fallback) к `ipinfo.io/json` (резерв `api.ipify.org`) для вывода IP, страны, города, ASN/провайдера и задержки. |
| **Изоляция на уровне процесса** | Не меняет системный прокси Windows, DNS или маршрутизацию. Передаёт `HTTP_PROXY`, `HTTPS_PROXY` и `NO_PROXY=localhost,127.0.0.1,::1,[::1]` только запущенному дочернему процессу. |
| **Очистка окружения и PEB-проверка** | Удаляет конфликтующие переменные (`ALL_PROXY`, `NODE_USE_ENV_PROXY`, `NODE_TLS_REJECT_UNAUTHORIZED`, `SSLKEYLOGFILE`, `ELECTRON_RUN_AS_NODE`, `NODE_OPTIONS`, `ELECTRON_ENABLE_LOGGING`) и проверяет блок окружения процесса через `ReadProcessMemory`. |
| **Шифрование в DPAPI** | Пароли шифруются через Windows DPAPI (`CryptProtectData`, область текущего пользователя) в `%LOCALAPPDATA%\DeepAI Connection Manager\secrets.bin`, отдельно от `settings.json`. |
| **Трей и автозапуск** | Сворачивание в трей, пользовательский автозапуск с Windows (`--autostart`) и ротируемый журнал диагностики без паролей (`manager.log`, до 256 КиБ). |

## Установка

1. Скачайте `DeepAI-Connection-Manager-v1.0.0-windows-x64.exe` (или `DeepAI-Connection-Manager-v1.0.0-windows-x64.zip`) и `SHA256SUMS.txt` со страницы [Releases](https://github.com/consolexe-lucifer/deepai-connection-manager/releases/tag/v1.0.0).
2. Проверьте контрольную сумму SHA-256 в PowerShell:
   ```powershell
   Get-FileHash .\DeepAI-Connection-Manager-v1.0.0-windows-x64.exe -Algorithm SHA256
   ```
   Сверьте результат со значением в `SHA256SUMS.txt`.
3. Поместите исполняемый файл в любую удобную папку и запустите его. Установщик не требуется.

> [!NOTE]
> Так как EXE не имеет цифровой подписи, Windows SmartScreen может показать окно защиты. Нажмите **Подробнее** → **Выполнить в любом случае** только после проверки контрольной суммы SHA-256.

## Настройка и запуск

1. **Путь к DeepAI Code:** При запуске менеджер автоматически ищет `DeepAI Code.exe` в стандартных каталогах (`%LOCALAPPDATA%\Programs\deepai-code-desktop`, `%ProgramFiles%\DeepAI Code`, `%ProgramFiles%\deepai-code-desktop`, `%ProgramFiles%\Programs\deepai-code-desktop`). При необходимости выберите файл вручную кнопкой **Обзор…**.
2. **Добавление профиля прокси:** Нажмите **Добавить**.
   - Вставьте строку в поле **ИМПОРТ ПРОКСИ** (`host:port`, `host:port:user:password` или `http://user:pass@host:port`) и нажмите **Импорт**, либо заполните поля вручную.
   - Нажмите **Сохранить профиль**.
3. **Проверка прокси:** Нажмите **Проверить прокси** для проверки TCP-подключения, авторизации, выходного IP, геолокации и задержки.
4. **Запуск DeepAI Code:** Убедитесь, что `DeepAI Code.exe` ещё не запущен (менеджер не закрывает чужой процесс принудительно, а переводит фокус на его окно), и нажмите **Запустить DeepAI Code**.

## Безопасность

- Пароли шифруются Windows DPAPI (`CryptProtectData`) с привязкой к текущему пользователю Windows и текущему компьютеру.
- Пароли и URL с авторизацией затираются в памяти после использования, не передаются в аргументах командной строки и не попадают в `settings.json` или `manager.log`.
- Подробности модели угроз описаны в [SECURITY.md](SECURITY.md).

## Сборка из исходников

### Требования

- Windows 10 / 11 (x64)
- Rust **1.80+** (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (линковщик MSVC)
- Опционально: Windows 10/11 SDK (`rc.exe`) для встраивания иконки и `VERSIONINFO` (если `rc.exe` не найден, сборка всё равно пройдёт успешно, но без ресурсов иконки).

### Команды

```powershell
# Проверка форматирования
cargo fmt --check

# Проверка компиляции и линтер
cargo check --all-targets
cargo clippy --all-targets

# Изолированные unit-тесты (без сетевых вызовов)
cargo test --lib

# Release-сборка (с переназначением путей для исключения локальных путей разработчика)
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE\.cargo=/cargo --remap-path-prefix=$PWD=/workspace"
cargo build --release
```

Готовый файл появится по пути `target\release\deepai-connection-manager.exe`.

## Известные ограничения

- **Только Windows x64:** Используются нативные Win32 API и 64-битные смещения PEB при проверке окружения процесса.
- **Только HTTP-прокси:** Протоколы SOCKS4/SOCKS5 в версии `v1.0.0` не поддерживаются.
- **Язык интерфейса:** Интерфейс и сообщения приложения выполнены на русском языке.
- **Без цифровой подписи:** Опубликованный EXE не подписан сертификатом подписи кода.

## Лицензия

Открытая лицензия пока не выбрана (`license = "proprietary"` в `Cargo.toml`, файл `LICENSE` отсутствует). Все права сохраняются за автором до явного выбора лицензии. Сторонние Rust-зависимости (`serde`, `serde_json`, `windows-sys`) загружаются из crates.io при сборке под их собственными лицензиями.
