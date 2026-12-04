use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(windows)]
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_ESCAPE, VK_LWIN, VK_RWIN,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, HHOOK,
    KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub hold_duration_ms: u64,
    pub language: String,
    #[serde(default = "default_blur_px")]
    pub blur_px: u64,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_position")]
    pub position: String,
    #[serde(default = "default_palette")]
    pub palette: String,
    #[serde(default = "default_icon_style")]
    pub icon_style: String,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
}

fn default_blur_px() -> u64 {
    18
}

fn default_theme() -> String {
    "light".to_string()
}

fn default_position() -> String {
    "right".to_string()
}

fn default_palette() -> String {
    "colorful".to_string()
}

fn default_icon_style() -> String {
    "color".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            hold_duration_ms: 400,
            language: "ru".to_string(),
            blur_px: 18,
            theme: "light".to_string(),
            position: "right".to_string(),
            palette: "colorful".to_string(),
            icon_style: "color".to_string(),
            window_x: None,
            window_y: None,
        }
    }
}

struct SharedState {
    settings: Mutex<AppSettings>,
    config_path: PathBuf,
    hold_duration_ms: AtomicU64,
    overlay_visible: AtomicBool,
}

static HOLD_MS_GLOBAL: AtomicU64 = AtomicU64::new(400);
static OVERLAY_OPEN_GLOBAL: AtomicBool = AtomicBool::new(false);
static WIN_PRESSED_GLOBAL: AtomicBool = AtomicBool::new(false);
static OTHER_KEY_PRESSED_GLOBAL: AtomicBool = AtomicBool::new(false);
static PRESS_EPOCH_GLOBAL: AtomicU64 = AtomicU64::new(0);
static APP_HANDLE_GLOBAL: Mutex<Option<AppHandle>> = Mutex::new(None);

#[cfg(windows)]
#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[cfg(windows)]
#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut std::ffi::c_void,
    cb_data: usize,
}

#[cfg(windows)]
fn apply_win32_blur(window: &tauri::WebviewWindow, blur_amount: u64) {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::core::PCSTR;

    if let Ok(hwnd) = window.hwnd() {
        unsafe {
            if let Ok(user32) = GetModuleHandleW(windows::core::w!("user32.dll")) {
                if let Some(proc) = GetProcAddress(user32, PCSTR(b"SetWindowCompositionAttribute\0".as_ptr())) {
                    type SetWcaFn = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;
                    let set_wca: SetWcaFn = std::mem::transmute(proc);

                    let accent_state = if blur_amount == 0 { 0 } else { 3 }; // 3 = ACCENT_ENABLE_BLURBEHIND
                    let mut policy = AccentPolicy {
                        accent_state,
                        accent_flags: 2,
                        gradient_color: 0,
                        animation_id: 0,
                    };
                    let mut data = WindowCompositionAttribData {
                        attrib: 19, // WCA_ACCENT_POLICY
                        pv_data: &mut policy as *mut _ as *mut std::ffi::c_void,
                        cb_data: std::mem::size_of::<AccentPolicy>(),
                    };
                    set_wca(HWND(hwnd.0), &mut data);
                }
            }
        }
    }
}

#[tauri::command]
fn save_window_position(app: AppHandle, state: State<'_, Arc<SharedState>>) {
    if let Some(window) = app.get_webview_window("main") {
        if let Ok(pos) = window.outer_position() {
            let mut s = state.settings.lock().unwrap();
            s.window_x = Some(pos.x);
            s.window_y = Some(pos.y);
            if let Ok(json) = serde_json::to_string_pretty(&*s) {
                let _ = fs::write(&state.config_path, json);
            }
        }
    }
}

#[tauri::command]
fn get_autostart() -> bool {
    #[cfg(windows)]
    {
        use std::process::Command;
        if let Ok(out) = Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "WinRadialGuide",
            ])
            .output()
        {
            return out.status.success();
        }
    }
    false
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::process::Command;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let exe_str = format!("\"{}\"", exe.display());
            let status = Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "WinRadialGuide",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &exe_str,
                    "/f",
                ])
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("Failed to add registry key".to_string());
            }
        } else {
            let _ = Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "WinRadialGuide",
                    "/f",
                ])
                .status();
        }
    }
    Ok(())
}

#[tauri::command]
fn open_github() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "https://github.com/kirwer-pixel/win-radial-guide"])
            .spawn();
    }
}

#[tauri::command]
fn is_windows_11() -> bool {
    #[cfg(windows)]
    {
        use std::process::Command;
        if let Ok(output) = Command::new("cmd")
            .args(["/C", "ver"])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            // Format: Microsoft Windows [Version 10.0.22631.4460]
            if let Some(start) = text.find("10.0.") {
                let rest = &text[start + 5..];
                let build_str: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(build) = build_str.parse::<u32>() {
                    return build >= 22000;
                }
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn apply_round_dwm_blur(_window: &tauri::WebviewWindow, _width: i32, _height: i32, _enable: bool) {
    // Pure transparent WebView2 window without DWM artifacts or top line
}

#[tauri::command]
fn set_window_blur(blur_px: u64, app: AppHandle) {
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        let scale = window
            .current_monitor()
            .ok()
            .flatten()
            .map(|m| m.scale_factor())
            .unwrap_or(1.0);
        let size = (630.0 * scale) as i32;
        apply_round_dwm_blur(&window, size, size, blur_px > 0);
    }
}

fn show_overlay(app: &AppHandle, open_settings: bool) {
    OVERLAY_OPEN_GLOBAL.store(true, Ordering::SeqCst);
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = app_clone.get_webview_window("main") {
            let (saved_x, saved_y) = if let Some(state) = app_clone.try_state::<Arc<SharedState>>() {
                let s = state.settings.lock().unwrap();
                (s.window_x, s.window_y)
            } else {
                (None, None)
            };

            if let (Some(x), Some(y)) = (saved_x, saved_y) {
                let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
            } else if let Ok(Some(monitor)) = window.current_monitor() {
                let size = monitor.size();
                let scale = monitor.scale_factor();
                let win_w = (630.0 * scale) as i32;
                let win_h = (630.0 * scale) as i32;
                let margin = (40.0 * scale) as i32;
                let x = (size.width as i32) - win_w - margin;
                let y = ((size.height as i32) - win_h) / 2;
                let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
            }

            let _ = window.show();
            let _ = window.set_focus();
        }
        let _ = app_clone.emit("overlay-show", open_settings);
    });
}

fn hide_overlay(app: &AppHandle) {
    OVERLAY_OPEN_GLOBAL.store(false, Ordering::SeqCst);
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        let _ = app_clone.emit("overlay-hide", ());
        if let Some(window) = app_clone.get_webview_window("main") {
            let _ = window.hide();
        }
    });
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<SharedState>>) -> AppSettings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(settings: AppSettings, state: State<'_, Arc<SharedState>>) -> Result<(), String> {
    let clamped_ms = settings.hold_duration_ms.clamp(150, 1500);
    let clamped_blur = settings.blur_px.clamp(0, 40);
    let updated = AppSettings {
        hold_duration_ms: clamped_ms,
        language: settings.language,
        blur_px: clamped_blur,
        theme: if settings.theme == "dark" {
            "dark".to_string()
        } else {
            "light".to_string()
        },
        position: if settings.position == "left" {
            "left".to_string()
        } else {
            "right".to_string()
        },
        palette: settings.palette,
        icon_style: if settings.icon_style == "mono" {
            "mono".to_string()
        } else {
            "color".to_string()
        },
        window_x: settings.window_x,
        window_y: settings.window_y,
    };

    HOLD_MS_GLOBAL.store(clamped_ms, Ordering::SeqCst);
    state.hold_duration_ms.store(clamped_ms, Ordering::SeqCst);
    *state.settings.lock().unwrap() = updated.clone();

    if let Some(parent) = state.config_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(&updated).map_err(|e| e.to_string())?;
    fs::write(&state.config_path, json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    hide_overlay(&app);
}

#[tauri::command]
fn trigger_win_shortcut(letter: String, app: AppHandle) {
    hide_overlay(&app);
    #[cfg(windows)]
    {
        let upper = letter.trim().to_uppercase();
        if let Some(ch) = upper.chars().next() {
            if ch.is_ascii_alphabetic() {
                let vk = ch as u16;
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(60));
                    unsafe {
                        let inputs = [
                            INPUT {
                                r#type: INPUT_KEYBOARD,
                                Anonymous: INPUT_0 {
                                    ki: KEYBDINPUT {
                                        wVk: VK_LWIN,
                                        wScan: 0,
                                        dwFlags: KEYBD_EVENT_FLAGS(0),
                                        time: 0,
                                        dwExtraInfo: 0,
                                    },
                                },
                            },
                            INPUT {
                                r#type: INPUT_KEYBOARD,
                                Anonymous: INPUT_0 {
                                    ki: KEYBDINPUT {
                                        wVk: VIRTUAL_KEY(vk),
                                        wScan: 0,
                                        dwFlags: KEYBD_EVENT_FLAGS(0),
                                        time: 0,
                                        dwExtraInfo: 0,
                                    },
                                },
                            },
                            INPUT {
                                r#type: INPUT_KEYBOARD,
                                Anonymous: INPUT_0 {
                                    ki: KEYBDINPUT {
                                        wVk: VIRTUAL_KEY(vk),
                                        wScan: 0,
                                        dwFlags: KEYEVENTF_KEYUP,
                                        time: 0,
                                        dwExtraInfo: 0,
                                    },
                                },
                            },
                            INPUT {
                                r#type: INPUT_KEYBOARD,
                                Anonymous: INPUT_0 {
                                    ki: KEYBDINPUT {
                                        wVk: VK_LWIN,
                                        wScan: 0,
                                        dwFlags: KEYEVENTF_KEYUP,
                                        time: 0,
                                        dwExtraInfo: 0,
                                    },
                                },
                            },
                        ];
                        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
                    }
                });
            }
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn keyboard_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
        let msg = wparam.0 as u32;
        let vk = VIRTUAL_KEY(kb.vkCode as u16);
        let is_win = vk == VK_LWIN || vk == VK_RWIN;

        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            if is_win {
                let is_repeat = WIN_PRESSED_GLOBAL.swap(true, Ordering::SeqCst);
                if !is_repeat && !OVERLAY_OPEN_GLOBAL.load(Ordering::SeqCst) {
                    OTHER_KEY_PRESSED_GLOBAL.store(false, Ordering::SeqCst);
                    let epoch = PRESS_EPOCH_GLOBAL.fetch_add(1, Ordering::SeqCst) + 1;
                    let hold_ms = HOLD_MS_GLOBAL.load(Ordering::SeqCst);

                    thread::spawn(move || {
                        let start = Instant::now();
                        while start.elapsed() < Duration::from_millis(hold_ms) {
                            if !WIN_PRESSED_GLOBAL.load(Ordering::SeqCst)
                                || OTHER_KEY_PRESSED_GLOBAL.load(Ordering::SeqCst)
                                || PRESS_EPOCH_GLOBAL.load(Ordering::SeqCst) != epoch
                            {
                                return;
                            }
                            thread::sleep(Duration::from_millis(10));
                        }
                        if WIN_PRESSED_GLOBAL.load(Ordering::SeqCst)
                            && !OTHER_KEY_PRESSED_GLOBAL.load(Ordering::SeqCst)
                            && PRESS_EPOCH_GLOBAL.load(Ordering::SeqCst) == epoch
                        {
                            if let Ok(guard) = APP_HANDLE_GLOBAL.lock() {
                                if let Some(app) = guard.as_ref() {
                                    show_overlay(app, false);
                                }
                            }
                        }
                    });
                }
            } else if WIN_PRESSED_GLOBAL.load(Ordering::SeqCst) {
                OTHER_KEY_PRESSED_GLOBAL.store(true, Ordering::SeqCst);
                if OVERLAY_OPEN_GLOBAL.load(Ordering::SeqCst) {
                    if let Ok(guard) = APP_HANDLE_GLOBAL.lock() {
                        if let Some(app) = guard.as_ref() {
                            hide_overlay(app);
                        }
                    }
                }
            } else if vk == VK_ESCAPE && OVERLAY_OPEN_GLOBAL.load(Ordering::SeqCst) {
                if let Ok(guard) = APP_HANDLE_GLOBAL.lock() {
                    if let Some(app) = guard.as_ref() {
                        hide_overlay(app);
                    }
                }
            }
        } else if msg == WM_KEYUP || msg == WM_SYSKEYUP {
            if is_win {
                WIN_PRESSED_GLOBAL.store(false, Ordering::SeqCst);
                PRESS_EPOCH_GLOBAL.fetch_add(1, Ordering::SeqCst);
                if OVERLAY_OPEN_GLOBAL.load(Ordering::SeqCst) {
                    if let Ok(guard) = APP_HANDLE_GLOBAL.lock() {
                        if let Some(app) = guard.as_ref() {
                            hide_overlay(app);
                        }
                    }
                }
            }
        }
    }

    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

#[cfg(windows)]
fn start_keyboard_hook() {
    thread::spawn(|| unsafe {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), None, 0);
        if hook.is_ok() {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let config_path = config_dir.join("settings.json");

            let loaded_settings = fs::read_to_string(&config_path)
                .ok()
                .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
                .unwrap_or_default();

            HOLD_MS_GLOBAL.store(loaded_settings.hold_duration_ms, Ordering::SeqCst);

            let shared = Arc::new(SharedState {
                settings: Mutex::new(loaded_settings.clone()),
                config_path,
                hold_duration_ms: AtomicU64::new(loaded_settings.hold_duration_ms),
                overlay_visible: AtomicBool::new(false),
            });
            app.manage(shared);

            *APP_HANDLE_GLOBAL.lock().unwrap() = Some(app.handle().clone());

            let show_item = MenuItem::with_id(app, "show", "Открыть меню", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "settings", "Настройки", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &settings_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Win Radial Guide");
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_overlay(app, false),
                    "settings" => show_overlay(app, true),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            #[cfg(windows)]
            start_keyboard_hook();

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            save_window_position,
            get_autostart,
            set_autostart,
            is_windows_11,
            open_github,
            set_window_blur,
            hide_window,
            trigger_win_shortcut
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
