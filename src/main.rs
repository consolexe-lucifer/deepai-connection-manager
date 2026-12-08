#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use deepai_connection_manager::{
    checker, icon, launcher,
    logger::Logger,
    model::{self, CheckRecord, DraftInput, Profile, Protocol},
    storage::{self, SecretStore, Settings, ThemeMode},
    ui::{
        paint::{Align, GdiPlus, RectF, TextStyle},
        theme,
    },
    util,
};
use std::{
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        Gdi::{
            BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect,
            InvalidateRect, SetBkColor, SetTextColor, UpdateWindow, HBRUSH, HFONT, PAINTSTRUCT,
        },
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    },
    UI::{
        Controls::{
            Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW},
            DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED,
        },
        Input::KeyboardAndMouse::{EnableWindow, SetFocus},
        Shell::{
            Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
        },
        WindowsAndMessaging::*,
    },
};

const CLASS: &str = "DeepAIConnectionManagerWindow";
const W: i32 = 584;
const H: i32 = 735;
const TRAY_MSG: u32 = WM_APP + 1;
const PROFILE: i32 = 101;
const ADD: i32 = 102;
const EDIT: i32 = 103;
const DELETE: i32 = 104;
const CHECK: i32 = 105;
const LAUNCH: i32 = 106;
const EXE: i32 = 107;
const BROWSE: i32 = 108;
const THEME: i32 = 109;
const AUTOSTART: i32 = 110;
const TRAY: i32 = 111;
const LOG: i32 = 112;
const IMPORT: i32 = 201;
const PARSE: i32 = 202;
const NAME: i32 = 203;
const HOST: i32 = 204;
const PORT: i32 = 205;
const USER: i32 = 206;
const PASSWORD: i32 = 207;
const SAVE: i32 = 208;
const CANCEL: i32 = 209;

struct App {
    settings: Settings,
    secrets: SecretStore,
    logger: Logger,
    controls: Vec<(i32, HWND)>,
    editor: bool,
    edit_id: Option<String>,
    status: String,
    checking: Option<(
        String,
        Arc<AtomicBool>,
        mpsc::Receiver<checker::CheckOutcome>,
    )>,
    launched_pid: Option<u32>,
    ticks: u32,
    tray_icon: HICON,
    tray_added: bool,
    quitting: bool,
    fonts: Option<deepai_connection_manager::ui::paint::Fonts>,
    gdip: Option<GdiPlus>,
    ui_font: HFONT,
    edit_brush: HBRUSH,
}
impl App {
    fn new() -> Self {
        let logger = Logger::new(storage::log_path());
        let (mut settings, warning) = storage::load_settings();
        if let Some(w) = warning {
            logger.warn(&w);
        }
        let (secrets, warning) = SecretStore::load();
        if let Some(w) = warning {
            logger.warn(&w);
        }
        if settings.deepai_path.is_none() {
            settings.deepai_path =
                launcher::detect_default_install().map(|p| p.to_string_lossy().into_owned());
        }
        settings.autostart = launcher::autostart_enabled();
        let gdip = GdiPlus::start();
        let fonts = gdip.as_ref().and_then(GdiPlus::fonts);
        let ui_font = unsafe {
            CreateFontW(
                -16,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                0,
                0,
                util::wide("Segoe UI").as_ptr(),
            )
        };
        logger.info("Приложение запущено.");
        let dark = match settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => system_dark(),
        };
        let edit_brush = unsafe { CreateSolidBrush(if dark { 0x00292622 } else { 0x00FFFFFF }) };
        Self {
            settings,
            secrets,
            logger,
            controls: vec![],
            editor: false,
            edit_id: None,
            status: "Готово к подключению".into(),
            checking: None,
            launched_pid: None,
            ticks: 0,
            tray_icon: icon::app_icon(),
            tray_added: false,
            quitting: false,
            gdip,
            fonts,
            ui_font,
            edit_brush,
        }
    }
    fn c(&self, id: i32) -> HWND {
        self.controls
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, h)| *h)
            .unwrap_or(null_mut())
    }
    fn add(
        &mut self,
        parent: HWND,
        id: i32,
        class: &str,
        label: &str,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        let (style, x, y, w, h) = if class == "BUTTON" {
            ((style & !0x0F) | BS_OWNERDRAW as u32, x, y, w, h)
        } else if class == "EDIT" {
            (style & !WS_BORDER, x + 10, y + 5, w - 20, h - 10)
        } else {
            (style, x, y, w, h)
        };
        let handle = unsafe {
            CreateWindowExW(
                0,
                util::wide(class).as_ptr(),
                util::wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                w,
                h,
                parent,
                id as usize as HMENU,
                GetModuleHandleW(null()),
                null(),
            )
        };
        if !handle.is_null() {
            unsafe {
                SendMessageW(handle, WM_SETFONT, self.ui_font as WPARAM, 1);
            }
            self.controls.push((id, handle));
        }
    }
    fn text(&self, id: i32) -> String {
        let h = self.c(id);
        let mut buf = vec![0u16; unsafe { GetWindowTextLengthW(h) }.max(0) as usize + 1];
        unsafe {
            GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        }
        util::from_wide_lossy(&buf)
    }
    fn put(&self, id: i32, value: &str) {
        unsafe {
            SetWindowTextW(self.c(id), util::wide(value).as_ptr());
        }
    }
    fn selected(&self, id: i32) -> Option<usize> {
        match id {
            PROFILE => self.settings.active_index(),
            THEME => Some(match self.settings.theme {
                ThemeMode::System => 0,
                ThemeMode::Light => 1,
                ThemeMode::Dark => 2,
            }),
            _ => None,
        }
    }
    fn create_controls(&mut self, hwnd: HWND) {
        self.add(
            hwnd,
            PROFILE,
            "BUTTON",
            "Выберите профиль",
            WS_TABSTOP,
            24,
            117,
            342,
            32,
        );
        self.add(
            hwnd,
            ADD,
            "BUTTON",
            "Добавить",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            376,
            116,
            166,
            32,
        );
        self.add(
            hwnd,
            EDIT,
            "BUTTON",
            "Изменить",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            24,
            163,
            109,
            32,
        );
        self.add(
            hwnd,
            DELETE,
            "BUTTON",
            "Удалить",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            143,
            163,
            109,
            32,
        );
        self.add(
            hwnd,
            CHECK,
            "BUTTON",
            "Проверить прокси",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            24,
            370,
            175,
            38,
        );
        self.add(
            hwnd,
            LAUNCH,
            "BUTTON",
            "Запустить DeepAI Code",
            (BS_DEFPUSHBUTTON as u32) | WS_TABSTOP,
            209,
            370,
            333,
            38,
        );
        self.add(
            hwnd,
            EXE,
            "EDIT",
            "",
            (ES_AUTOHSCROLL as u32) | WS_BORDER | WS_TABSTOP,
            24,
            475,
            423,
            30,
        );
        self.add(
            hwnd,
            BROWSE,
            "BUTTON",
            "Обзор…",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            455,
            474,
            87,
            32,
        );
        self.add(
            hwnd,
            THEME,
            "BUTTON",
            self.settings.theme.label(),
            WS_TABSTOP,
            24,
            556,
            178,
            32,
        );
        self.add(
            hwnd,
            AUTOSTART,
            "BUTTON",
            "Автозапуск с Windows",
            (BS_AUTOCHECKBOX as u32) | WS_TABSTOP,
            216,
            548,
            255,
            31,
        );
        self.add(
            hwnd,
            TRAY,
            "BUTTON",
            "Сворачивать в трей",
            (BS_AUTOCHECKBOX as u32) | WS_TABSTOP,
            216,
            582,
            255,
            31,
        );
        self.add(
            hwnd,
            LOG,
            "BUTTON",
            "Открыть журнал",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            24,
            596,
            150,
            32,
        );
        self.add(
            hwnd,
            IMPORT,
            "EDIT",
            "",
            (ES_AUTOHSCROLL as u32) | WS_BORDER | WS_TABSTOP,
            24,
            136,
            405,
            30,
        );
        self.add(
            hwnd,
            PARSE,
            "BUTTON",
            "Импорт",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            436,
            135,
            106,
            32,
        );
        self.add(
            hwnd,
            NAME,
            "EDIT",
            "",
            (ES_AUTOHSCROLL as u32) | WS_BORDER | WS_TABSTOP,
            24,
            214,
            518,
            30,
        );
        self.add(
            hwnd,
            HOST,
            "EDIT",
            "",
            (ES_AUTOHSCROLL as u32) | WS_BORDER | WS_TABSTOP,
            24,
            280,
            390,
            30,
        );
        self.add(
            hwnd,
            PORT,
            "EDIT",
            "",
            (ES_NUMBER as u32) | WS_BORDER | WS_TABSTOP,
            426,
            280,
            116,
            30,
        );
        self.add(
            hwnd,
            USER,
            "EDIT",
            "",
            (ES_AUTOHSCROLL as u32) | WS_BORDER | WS_TABSTOP,
            24,
            346,
            518,
            30,
        );
        self.add(
            hwnd,
            PASSWORD,
            "EDIT",
            "",
            (ES_AUTOHSCROLL as u32) | (ES_PASSWORD as u32) | WS_BORDER | WS_TABSTOP,
            24,
            412,
            518,
            30,
        );
        self.add(
            hwnd,
            SAVE,
            "BUTTON",
            "Сохранить профиль",
            (BS_DEFPUSHBUTTON as u32) | WS_TABSTOP,
            24,
            500,
            306,
            40,
        );
        self.add(
            hwnd,
            CANCEL,
            "BUTTON",
            "Отмена",
            (BS_PUSHBUTTON as u32) | WS_TABSTOP,
            340,
            500,
            202,
            40,
        );
        self.put(EXE, self.settings.deepai_path.as_deref().unwrap_or(""));
        self.refresh();
        self.show_editor(hwnd, false);
    }
    fn show_editor(&mut self, hwnd: HWND, editing: bool) {
        self.editor = editing;
        for &(id, h) in &self.controls {
            let is_editor = (201..=209).contains(&id);
            unsafe {
                ShowWindow(
                    h,
                    if editing == is_editor {
                        SW_SHOW
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
        unsafe {
            InvalidateRect(hwnd, null(), 1);
        }
    }
    fn refresh(&self) {
        self.put(
            PROFILE,
            self.settings
                .active()
                .map(|p| p.name.as_str())
                .unwrap_or("Профилей пока нет"),
        );
        let has_profile = self.settings.active().is_some();
        unsafe {
            EnableWindow(self.c(PROFILE), i32::from(has_profile));
            for id in [EDIT, DELETE, CHECK, LAUNCH] {
                EnableWindow(self.c(id), i32::from(has_profile));
            }
        }
    }
    fn profile_menu(&mut self, hwnd: HWND) {
        if self.settings.profiles.is_empty() {
            return;
        }
        unsafe {
            let menu = CreatePopupMenu();
            for (i, p) in self.settings.profiles.iter().enumerate() {
                let flags = MF_STRING
                    | if self.settings.active_profile.as_deref() == Some(p.id.as_str()) {
                        MF_CHECKED
                    } else {
                        0
                    };
                AppendMenuW(
                    menu,
                    flags,
                    1000 + i,
                    util::wide(&format!("{}  ·  {}", p.name, p.address())).as_ptr(),
                );
            }
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(self.c(PROFILE), &mut r);
            SetForegroundWindow(hwnd);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN,
                r.left,
                r.bottom + 3,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
            if choice >= 1000 {
                if let Some(p) = self.settings.profiles.get(choice as usize - 1000) {
                    self.settings.active_profile = Some(p.id.clone());
                    if let Some((_, cancel, _)) = &self.checking {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    if let Err(e) = storage::save_settings(&self.settings) {
                        self.fail(hwnd, &e);
                    }
                    self.refresh();
                    InvalidateRect(hwnd, null(), 1);
                }
            }
        }
    }
    fn theme_menu(&mut self, hwnd: HWND) {
        unsafe {
            let menu = CreatePopupMenu();
            for (i, mode) in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark]
                .iter()
                .enumerate()
            {
                let flags = MF_STRING
                    | if self.settings.theme == *mode {
                        MF_CHECKED
                    } else {
                        0
                    };
                AppendMenuW(menu, flags, 1100 + i, util::wide(mode.label()).as_ptr());
            }
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(self.c(THEME), &mut r);
            SetForegroundWindow(hwnd);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN,
                r.left,
                r.bottom + 3,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
            self.settings.theme = match choice {
                1100 => ThemeMode::System,
                1101 => ThemeMode::Light,
                1102 => ThemeMode::Dark,
                _ => return,
            };
            self.put(THEME, self.settings.theme.label());
            self.settings_changed(hwnd, THEME);
        }
    }
    fn fail(&mut self, hwnd: HWND, msg: &str) {
        self.status = msg.into();
        self.logger.error(msg);
        unsafe {
            MessageBoxW(
                hwnd,
                util::wide(msg).as_ptr(),
                util::wide("DeepAI Connection Manager").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
            InvalidateRect(hwnd, null(), 1);
        }
    }
    fn notice(&mut self, hwnd: HWND, msg: &str) {
        self.status = msg.into();
        unsafe {
            InvalidateRect(hwnd, null(), 1);
        }
    }
    fn persist(&mut self, hwnd: HWND) -> bool {
        if let Err(e) = self.secrets.save() {
            self.fail(hwnd, &e);
            return false;
        }
        if let Err(e) = storage::save_settings(&self.settings) {
            self.fail(hwnd, &e);
            return false;
        }
        true
    }
    fn edit_profile(&mut self, hwnd: HWND, index: Option<usize>) {
        let p = index.and_then(|i| self.settings.profiles.get(i));
        self.edit_id = p.map(|p| p.id.clone());
        self.put(IMPORT, "");
        self.put(NAME, p.map(|p| p.name.as_str()).unwrap_or(""));
        self.put(
            HOST,
            &p.map(|p| {
                if p.host.contains(':') {
                    format!("[{}]", p.host)
                } else {
                    p.host.clone()
                }
            })
            .unwrap_or_default(),
        );
        self.put(PORT, &p.map(|p| p.port.to_string()).unwrap_or_default());
        self.put(USER, p.map(|p| p.username.as_str()).unwrap_or(""));
        let existing = p.is_some();
        self.put(
            PASSWORD,
            p.and_then(|p| self.secrets.get(&p.id)).unwrap_or(""),
        );
        self.show_editor(hwnd, true);
        unsafe {
            SetFocus(self.c(if existing { NAME } else { IMPORT }));
        }
    }
    fn import(&mut self, hwnd: HWND) {
        let mut raw = self.text(IMPORT);
        match model::parse_import(&raw) {
            Ok(mut p) => {
                self.put(
                    HOST,
                    &if p.host.contains(':') {
                        format!("[{}]", p.host)
                    } else {
                        p.host.clone()
                    },
                );
                self.put(PORT, &p.port.to_string());
                self.put(USER, &p.username);
                self.put(PASSWORD, &p.password);
                if self.text(NAME).is_empty() {
                    self.put(NAME, &p.host);
                }
                util::wipe_string(&mut p.password);
                self.put(IMPORT, "");
                self.notice(hwnd, "Данные импортированы. Сохраните профиль.");
            }
            Err(e) => self.fail(hwnd, &e),
        }
        util::wipe_string(&mut raw);
    }
    fn save_profile(&mut self, hwnd: HWND) {
        let mut d = DraftInput {
            name: self.text(NAME),
            host: self.text(HOST),
            port: self.text(PORT),
            username: self.text(USER),
            password: self.text(PASSWORD),
        };
        if let Some(issue) = model::validate_draft(&d).first() {
            self.fail(hwnd, issue.message);
            util::wipe_string(&mut d.password);
            return;
        }
        let id = self.edit_id.clone().unwrap_or_else(|| {
            format!(
                "{}-{}",
                util::now_unix(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos())
                    .unwrap_or(0)
            )
        });
        let host = d
            .host
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_string();
        let mut p = Profile {
            id: id.clone(),
            name: d.name.trim().into(),
            protocol: Protocol::Http,
            host,
            port: d.port.parse().unwrap_or(0),
            username: d.username.trim().into(),
            last_check: None,
        };
        if let Some(old) = self.settings.profiles.iter_mut().find(|p| p.id == id) {
            if old.host == p.host
                && old.port == p.port
                && old.username == p.username
                && self.secrets.get(&id) == Some(d.password.as_str())
            {
                p.last_check = old.last_check.take();
            }
            *old = p;
        } else {
            self.settings.profiles.push(p);
        }
        self.secrets.set(&id, &d.password);
        util::wipe_string(&mut d.password);
        self.put(PASSWORD, "");
        self.settings.active_profile = Some(id);
        if !self.persist(hwnd) {
            return;
        }
        self.logger.info("Профиль сохранён.");
        self.refresh();
        self.show_editor(hwnd, false);
        self.notice(hwnd, "Профиль сохранён");
    }
    fn delete_profile(&mut self, hwnd: HWND) {
        let Some(i) = self.selected(PROFILE) else {
            return;
        };
        let answer = unsafe {
            MessageBoxW(
                hwnd,
                util::wide("Удалить выбранный профиль?").as_ptr(),
                util::wide("Подтверждение").as_ptr(),
                MB_YESNO | MB_ICONQUESTION,
            )
        };
        if answer != IDYES {
            return;
        }
        let id = self.settings.profiles.remove(i).id;
        self.secrets.remove(&id);
        self.settings.ensure_active();
        if self.persist(hwnd) {
            self.refresh();
            self.logger.info("Профиль удалён.");
            self.notice(hwnd, "Профиль удалён");
        }
    }
    fn start_check(&mut self, hwnd: HWND) {
        if self.checking.is_some() {
            self.notice(hwnd, "Проверка уже выполняется");
            return;
        }
        let Some(p) = self.settings.active().cloned() else {
            self.fail(hwnd, "Добавьте прокси-профиль.");
            return;
        };
        let mut password = self.secrets.get(&p.id).unwrap_or("").to_string();
        if !p.username.is_empty() && password.is_empty() {
            self.fail(hwnd, "Для выбранного профиля не задан пароль.");
            return;
        }
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let id = p.id.clone();
        std::thread::spawn(move || {
            let result = checker::run(&p, &password, worker_cancel);
            util::wipe_string(&mut password);
            let _ = tx.send(result);
        });
        self.checking = Some((id, cancel, rx));
        self.logger.info("Ручная проверка прокси начата.");
        self.notice(hwnd, "Проверка прокси…");
    }
    fn poll_check(&mut self, hwnd: HWND) {
        let result = self
            .checking
            .as_ref()
            .and_then(|(_, _, rx)| rx.try_recv().ok());
        let Some(r) = result else { return };
        let (id, cancel, _) = self.checking.take().unwrap();
        if r.cancelled || cancel.load(Ordering::Relaxed) {
            return;
        }
        let Some(p) = self.settings.profiles.iter_mut().find(|p| p.id == id) else {
            return;
        };
        let succeeded = r.succeeded();
        p.last_check = Some(CheckRecord {
            at_unix: util::now_unix(),
            ok: succeeded,
            ip: r.exit_ip.clone(),
            country: r.country.clone(),
            country_code: r.country_code,
            city: r.city,
            asn: r.asn,
            isp: r.isp,
            latency_ms: r.latency_ms,
            error: r.error.clone().unwrap_or_default(),
            note: r.note.unwrap_or_default(),
        });
        if succeeded {
            self.status = format!("Прокси доступен · {} · {} мс", r.exit_ip, r.latency_ms);
            self.logger.info("Проверка прокси успешна.");
        } else {
            self.status = r.error.unwrap_or_else(|| "Проверка не удалась".into());
            self.logger.warn("Проверка прокси завершилась с ошибкой.");
        }
        let _ = storage::save_settings(&self.settings);
        unsafe {
            InvalidateRect(hwnd, null(), 1);
        }
    }
    fn launch(&mut self, hwnd: HWND) {
        let Some(p) = self.settings.active().cloned() else {
            self.fail(hwnd, "Добавьте прокси-профиль.");
            return;
        };
        let exe = PathBuf::from(self.text(EXE).trim());
        if !exe.is_file() {
            self.fail(
                hwnd,
                "Файл DeepAI Code.exe не найден. Укажите правильный путь.",
            );
            return;
        }
        if let Some(pid) = launcher::find_processes(launcher::PROCESS_NAME)
            .into_iter()
            .next()
        {
            if let Some(window) = launcher::find_window(pid) {
                launcher::focus_window(window);
            }
            self.notice(hwnd, "DeepAI Code уже запущен. Прокси процесса не изменён.");
            return;
        }
        let mut pass = self.secrets.get(&p.id).unwrap_or("").to_string();
        if !p.username.is_empty() && pass.is_empty() {
            self.fail(hwnd, "Для выбранного профиля не задан пароль.");
            return;
        }
        let mut url = model::proxy_url(&p, &pass);
        let result = launcher::launch(launcher::LaunchRequest {
            exe: &exe,
            proxy_url: &url,
        });
        util::wipe_string(&mut url);
        util::wipe_string(&mut pass);
        match result {
            Ok(outcome) => {
                self.launched_pid = Some(outcome.pid);
                if outcome.verification.all_ok() {
                    self.logger
                        .info("DeepAI Code запущен; переменные прокси подтверждены.");
                    self.notice(hwnd, "DeepAI Code запущен · прокси передан процессу");
                } else {
                    self.logger
                        .warn("DeepAI Code запущен; подтверждение прокси недоступно.");
                    self.notice(
                        hwnd,
                        "DeepAI Code запущен · подтверждение прокси недоступно",
                    );
                }
            }
            Err(e) => self.fail(hwnd, &e),
        }
    }
    fn choose_exe(&mut self, hwnd: HWND) {
        let mut file = [0u16; 1024];
        for (dst, src) in file.iter_mut().zip(self.text(EXE).encode_utf16()) {
            *dst = src;
        }
        let filter: Vec<u16> = "Приложение (*.exe)\0*.exe\0Все файлы\0*.*\0\0"
            .encode_utf16()
            .collect();
        let mut d: OPENFILENAMEW = unsafe { std::mem::zeroed() };
        d.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        d.hwndOwner = hwnd;
        d.lpstrFilter = filter.as_ptr();
        d.lpstrFile = file.as_mut_ptr();
        d.nMaxFile = file.len() as u32;
        d.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
        if unsafe { GetOpenFileNameW(&mut d) } != 0 {
            let chosen = util::from_wide_lossy(&file);
            self.put(EXE, &chosen);
            self.settings.deepai_path = Some(chosen);
            if let Err(e) = storage::save_settings(&self.settings) {
                self.fail(hwnd, &e);
            }
        }
    }
    fn settings_changed(&mut self, hwnd: HWND, id: i32) {
        match id {
            TRAY => self.settings.minimize_to_tray = !self.settings.minimize_to_tray,
            AUTOSTART => {
                let wanted = !self.settings.autostart;
                if let Err(e) =
                    launcher::set_autostart(&std::env::current_exe().unwrap_or_default(), wanted)
                {
                    self.fail(hwnd, &e);
                    return;
                }
                self.settings.autostart = wanted;
            }
            EXE => self.settings.deepai_path = Some(self.text(EXE)),
            _ => {}
        }
        if let Err(e) = storage::save_settings(&self.settings) {
            self.fail(hwnd, &e);
        }
        if id == THEME {
            unsafe {
                DeleteObject(self.edit_brush);
            }
            self.edit_brush =
                unsafe { CreateSolidBrush(if self.dark() { 0x00292622 } else { 0x00FFFFFF }) };
            self.apply_dwm(hwnd);
            unsafe {
                InvalidateRect(hwnd, null(), 1);
                for &(_, h) in &self.controls {
                    InvalidateRect(h, null(), 1);
                }
            }
        }
        if id == AUTOSTART || id == TRAY {
            unsafe {
                InvalidateRect(self.c(id), null(), 1);
            }
        }
    }
    fn dark(&self) -> bool {
        match self.settings.theme {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => system_dark(),
        }
    }
    fn apply_dwm(&self, hwnd: HWND) {
        let dark = self.dark() as i32;
        let corner = 2i32;
        let backdrop = 2i32;
        unsafe {
            DwmSetWindowAttribute(hwnd, 20, &dark as *const _ as _, 4);
            DwmSetWindowAttribute(hwnd, 33, &corner as *const _ as _, 4);
            DwmSetWindowAttribute(hwnd, 38, &backdrop as *const _ as _, 4);
        }
    }
    fn tray_data(&self, hwnd: HWND) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = hwnd;
        d.uID = 1;
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        d.uCallbackMessage = TRAY_MSG;
        d.hIcon = self.tray_icon;
        for (dst, src) in d
            .szTip
            .iter_mut()
            .zip(util::wide("DeepAI Connection Manager"))
        {
            *dst = src;
        }
        d
    }
    fn tray_menu(&self, hwnd: HWND) {
        unsafe {
            let menu = CreatePopupMenu();
            AppendMenuW(menu, MF_STRING, 301, util::wide("Открыть").as_ptr());
            AppendMenuW(menu, MF_STRING, 302, util::wide("Выход").as_ptr());
            let mut point: POINT = std::mem::zeroed();
            GetCursorPos(&mut point);
            SetForegroundWindow(hwnd);
            TrackPopupMenu(menu, TPM_RIGHTBUTTON, point.x, point.y, 0, hwnd, null());
            DestroyMenu(menu);
        }
    }
    fn draw_control(&self, item: &DRAWITEMSTRUCT) {
        let id = item.CtlID as i32;
        let r = item.rcItem;
        let rect = RectF::new(
            r.left as f32,
            r.top as f32,
            (r.right - r.left) as f32,
            (r.bottom - r.top) as f32,
        );
        let dark = self.dark();
        let palette = if dark { theme::dark() } else { theme::light() };
        let bg = unsafe { CreateSolidBrush(if dark { 0x001B1714 } else { 0x00F7F5F2 }) };
        unsafe {
            FillRect(item.hDC, &r, bg);
            DeleteObject(bg);
        }
        let (Some(g), Some(fonts)) = (&self.gdip, &self.fonts) else {
            return;
        };
        let Some(mut p) = g.ui_surface(item.hDC, W as f32, H as f32, fonts) else {
            return;
        };
        let disabled = item.itemState & ODS_DISABLED != 0;
        let pressed = item.itemState & ODS_SELECTED != 0;
        let focused = item.itemState & ODS_FOCUS != 0;
        let primary = id == LAUNCH || id == SAVE;
        let destructive = id == DELETE;
        let toggle = id == AUTOSTART || id == TRAY;
        let selected = if id == AUTOSTART {
            self.settings.autostart
        } else {
            self.settings.minimize_to_tray
        };
        if toggle {
            let track = RectF::new(rect.right() - 44.0, rect.y + 5.0, 37.0, 20.0);
            p.fill_round_rect(
                track,
                10.0,
                if selected {
                    palette.accent
                } else if dark {
                    0xFF414954
                } else {
                    0xFFD4D9DF
                },
            );
            p.fill_ellipse(
                RectF::new(
                    track.x + if selected { 20.0 } else { 3.0 },
                    track.y + 3.0,
                    14.0,
                    14.0,
                ),
                0xFFFFFFFF,
            );
            p.text(
                &self.text(id),
                RectF::new(rect.x + 2.0, rect.y + 5.0, rect.w - 51.0, rect.h - 3.0),
                TextStyle::new(13.0, false, palette.text),
            );
            return;
        }
        let fill = if primary {
            palette.primary_from
        } else if destructive {
            if dark {
                0xFF36272A
            } else {
                0xFFFFF3F3
            }
        } else if pressed {
            if dark {
                0xFF39414A
            } else {
                0xFFE6EAEE
            }
        } else {
            if dark {
                0xFF292E36
            } else {
                0xFFFDFEFF
            }
        };
        let radius = if id == PROFILE || id == THEME {
            11.0
        } else {
            10.0
        };
        p.fill_round_rect(rect.shrink(1.0), radius, fill);
        p.stroke_round_rect(
            rect.shrink(1.5),
            radius,
            1.0,
            if focused {
                palette.accent
            } else if primary {
                fill
            } else {
                palette.field_border
            },
        );
        let color = if disabled {
            palette.text_tertiary
        } else if primary {
            palette.primary_text
        } else if destructive {
            palette.error
        } else {
            palette.text
        };
        let y = rect.y + ((rect.h - 19.0) * 0.5).max(0.0);
        let is_selector = id == PROFILE || id == THEME;
        let text_rect = if is_selector {
            RectF::new(rect.x + 14.0, y, rect.w - 40.0, 23.0)
        } else {
            RectF::new(rect.x + 8.0, y, rect.w - 16.0, 23.0)
        };
        p.text(
            &self.text(id),
            text_rect,
            TextStyle::new(if primary { 14.0 } else { 13.0 }, primary, color).align(
                if is_selector {
                    Align::Start
                } else {
                    Align::Center
                },
            ),
        );
        if is_selector {
            let cx = rect.right() - 20.0;
            let cy = rect.y + rect.h * 0.5;
            p.line(cx - 4.0, cy - 2.0, cx, cy + 2.0, 1.5, color, true);
            p.line(cx, cy + 2.0, cx + 4.0, cy - 2.0, 1.5, color, true);
        }
    }
    fn draw(&mut self, hwnd: HWND) {
        let palette = if self.dark() {
            theme::dark()
        } else {
            theme::light()
        };
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        if hdc.is_null() {
            return;
        }
        let brush = unsafe { CreateSolidBrush(if self.dark() { 0x001B1714 } else { 0x00F7F5F2 }) };
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            GetClientRect(hwnd, &mut rect);
            FillRect(hdc, &rect, brush);
            DeleteObject(brush);
        }
        if let (Some(g), Some(fonts)) = (&self.gdip, &self.fonts) {
            if let Some(mut p) = g.ui_surface(hdc, W as f32, H as f32, fonts) {
                p.text(
                    "DeepAI",
                    RectF::new(24.0, 23.0, 290.0, 35.0),
                    TextStyle::new(27.0, true, palette.text),
                );
                p.text(
                    "CONNECTION MANAGER",
                    RectF::new(25.0, 58.0, 400.0, 20.0),
                    TextStyle::new(10.0, true, palette.text_tertiary),
                );
                p.fill_round_rect(RectF::new(24.0, 87.0, 518.0, 1.0), 0.0, palette.hairline);
                if self.editor {
                    for field in [
                        RectF::new(24.0, 136.0, 405.0, 30.0),
                        RectF::new(24.0, 214.0, 518.0, 30.0),
                        RectF::new(24.0, 280.0, 390.0, 30.0),
                        RectF::new(426.0, 280.0, 116.0, 30.0),
                        RectF::new(24.0, 346.0, 518.0, 30.0),
                        RectF::new(24.0, 412.0, 518.0, 30.0),
                    ] {
                        p.fill_round_rect(
                            field,
                            10.0,
                            if self.dark() { 0xFF222629 } else { 0xFFFFFFFF },
                        );
                        p.stroke_round_rect(field.shrink(0.5), 10.0, 1.0, palette.field_border);
                    }
                    for (s, x, y) in [
                        ("ИМПОРТ ПРОКСИ", 24.0, 108.0),
                        ("НАЗВАНИЕ ПРОФИЛЯ", 24.0, 186.0),
                        ("ХОСТ / IP", 24.0, 253.0),
                        ("ПОРТ", 426.0, 253.0),
                        ("ЛОГИН", 24.0, 319.0),
                        ("ПАРОЛЬ", 24.0, 385.0),
                    ] {
                        p.text(
                            s,
                            RectF::new(x, y, 340.0, 22.0),
                            TextStyle::new(11.0, true, palette.text_secondary),
                        );
                    }
                    p.text(
                        "Пароль хранится локально в DPAPI и не записывается в журнал.",
                        RectF::new(24.0, 455.0, 518.0, 28.0),
                        TextStyle::new(11.0, false, palette.text_tertiary),
                    );
                } else {
                    let field = RectF::new(24.0, 475.0, 423.0, 30.0);
                    p.fill_round_rect(
                        field,
                        10.0,
                        if self.dark() { 0xFF222629 } else { 0xFFFFFFFF },
                    );
                    p.stroke_round_rect(field.shrink(0.5), 10.0, 1.0, palette.field_border);
                    p.text(
                        "АКТИВНЫЙ ПРОФИЛЬ",
                        RectF::new(24.0, 98.0, 350.0, 19.0),
                        TextStyle::new(11.0, true, palette.text_secondary),
                    );
                    p.fill_round_rect(RectF::new(24.0, 211.0, 518.0, 143.0), 17.0, palette.card);
                    p.stroke_round_rect(
                        RectF::new(24.0, 211.0, 518.0, 143.0),
                        17.0,
                        1.0,
                        palette.card_border,
                    );
                    if let Some(active) = self.settings.active() {
                        p.text(
                            &active.name,
                            RectF::new(42.0, 225.0, 465.0, 26.0),
                            TextStyle::new(18.0, true, palette.text),
                        );
                        p.text(
                            &format!(
                                "HTTP  ·  {}  ·  {}",
                                active.address(),
                                active.masked_username()
                            ),
                            RectF::new(42.0, 257.0, 465.0, 24.0),
                            TextStyle::new(13.0, false, palette.text_secondary),
                        );
                        if let Some(c) = &active.last_check {
                            let line = if c.ok {
                                format!("{}  ·  {}  ·  {} мс", c.ip, c.country, c.latency_ms)
                            } else {
                                format!("Проверка: {}", c.error)
                            };
                            p.text(
                                &line,
                                RectF::new(42.0, 291.0, 465.0, 25.0),
                                TextStyle::new(
                                    12.0,
                                    false,
                                    if c.ok { palette.success } else { palette.error },
                                ),
                            );
                            if c.ok {
                                p.text(
                                    &format!("{}  ·  {}", c.asn, c.isp),
                                    RectF::new(42.0, 321.0, 465.0, 25.0),
                                    TextStyle::new(11.0, false, palette.text_secondary),
                                );
                            }
                        } else {
                            p.text(
                                "Прокси ещё не проверен",
                                RectF::new(42.0, 301.0, 465.0, 26.0),
                                TextStyle::new(12.0, false, palette.text_tertiary),
                            );
                        }
                    } else {
                        p.text(
                            "Добавьте прокси-профиль",
                            RectF::new(42.0, 255.0, 465.0, 30.0),
                            TextStyle::new(16.0, false, palette.text_secondary),
                        );
                    }
                    p.text(
                        "ПУТЬ К DEEPAI CODE",
                        RectF::new(24.0, 447.0, 430.0, 20.0),
                        TextStyle::new(11.0, true, palette.text_secondary),
                    );
                    p.text(
                        "НАСТРОЙКИ",
                        RectF::new(24.0, 525.0, 350.0, 20.0),
                        TextStyle::new(11.0, true, palette.text_secondary),
                    );
                }
                p.fill_round_rect(RectF::new(24.0, 644.0, 518.0, 1.0), 0.0, palette.hairline);
                p.text(
                    &self.status,
                    RectF::new(24.0, 650.0, 518.0, 28.0),
                    TextStyle::new(11.0, false, palette.text_secondary),
                );
            }
        }
        unsafe {
            EndPaint(hwnd, &ps);
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if !self.edit_brush.is_null() {
            unsafe {
                DeleteObject(self.edit_brush);
            }
        }
        if !self.ui_font.is_null() {
            unsafe {
                DeleteObject(self.ui_font);
            }
        }
        if !self.tray_icon.is_null() {
            icon::destroy(self.tray_icon);
        }
    }
}
fn system_dark() -> bool {
    let mut value = 1u32;
    let mut size = 4u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            util::wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
                .as_ptr(),
            util::wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut value as *mut _ as _,
            &mut size,
        )
    };
    result == 0 && value == 0
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(l as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        return 1;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, w, l);
    }
    let app = &mut *ptr;
    match msg {
        WM_CREATE => {
            app.create_controls(hwnd);
            app.apply_dwm(hwnd);
            app.tray_added = Shell_NotifyIconW(NIM_ADD, &app.tray_data(hwnd)) != 0;
            SetTimer(hwnd, 1, 350, None);
            0
        }
        WM_PAINT => {
            app.draw(hwnd);
            0
        }
        WM_DRAWITEM => {
            if l != 0 {
                app.draw_control(&*(l as *const DRAWITEMSTRUCT));
            }
            1
        }
        WM_CTLCOLOREDIT => {
            let hdc = w as windows_sys::Win32::Graphics::Gdi::HDC;
            SetTextColor(hdc, if app.dark() { 0x00F8F4F2 } else { 0x001C1714 });
            SetBkColor(hdc, if app.dark() { 0x00292622 } else { 0x00FFFFFF });
            app.edit_brush as LRESULT
        }
        WM_SETTINGCHANGE if app.settings.theme == ThemeMode::System => {
            app.settings_changed(hwnd, THEME);
            0
        }
        WM_TIMER => {
            app.poll_check(hwnd);
            app.ticks = app.ticks.wrapping_add(1);
            if app.ticks % 10 == 0 {
                if let Some(pid) = app.launched_pid {
                    if !launcher::find_processes(launcher::PROCESS_NAME).contains(&pid) {
                        app.launched_pid = None;
                        app.notice(hwnd, "DeepAI Code завершил работу");
                    }
                }
            }
            0
        }
        WM_COMMAND => {
            let id = (w & 0xFFFF) as i32;
            let notify = ((w >> 16) & 0xFFFF) as u16;
            match id {
                ADD => app.edit_profile(hwnd, None),
                EDIT => app.edit_profile(hwnd, app.selected(PROFILE)),
                DELETE => app.delete_profile(hwnd),
                PROFILE => app.profile_menu(hwnd),
                CHECK => app.start_check(hwnd),
                LAUNCH => app.launch(hwnd),
                BROWSE => app.choose_exe(hwnd),
                THEME => app.theme_menu(hwnd),
                AUTOSTART | TRAY => app.settings_changed(hwnd, id),
                EXE if notify == EN_KILLFOCUS as u16 => app.settings_changed(hwnd, EXE),
                LOG => {
                    let _ = std::process::Command::new("notepad.exe")
                        .arg(storage::log_path())
                        .spawn();
                }
                PARSE => app.import(hwnd),
                SAVE => app.save_profile(hwnd),
                CANCEL => {
                    app.put(PASSWORD, "");
                    app.put(IMPORT, "");
                    app.show_editor(hwnd, false);
                }
                301 => {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                302 => {
                    app.quitting = true;
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        TRAY_MSG => {
            match l as u32 {
                WM_LBUTTONDBLCLK => {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                WM_RBUTTONUP => app.tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_SYSCOMMAND if (w as u32 & 0xFFF0) == SC_MINIMIZE && app.settings.minimize_to_tray => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_CLOSE => {
            if app.settings.minimize_to_tray && !app.quitting {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            if let Some((_, cancel, _)) = &app.checking {
                cancel.store(true, Ordering::Relaxed);
            }
            KillTimer(hwnd, 1);
            if app.tray_added {
                Shell_NotifyIconW(NIM_DELETE, &app.tray_data(hwnd));
            }
            app.logger.info("Приложение закрыто.");
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
fn main() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = util::wide(CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance;
        wc.lpszClassName = name.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let ptr = Box::into_raw(Box::new(App::new()));
        let hwnd = CreateWindowExW(
            0,
            name.as_ptr(),
            util::wide("DeepAI Connection Manager").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            W,
            H,
            null_mut(),
            null_mut(),
            instance,
            ptr as _,
        );
        if hwnd.is_null() {
            drop(Box::from_raw(ptr));
            return;
        }
        SendMessageW(
            hwnd,
            WM_SETICON,
            ICON_BIG as usize,
            (*ptr).tray_icon as LPARAM,
        );
        SendMessageW(
            hwnd,
            WM_SETICON,
            ICON_SMALL as usize,
            (*ptr).tray_icon as LPARAM,
        );
        if !std::env::args().any(|a| a == "--autostart") {
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        drop(Box::from_raw(ptr));
    }
}
