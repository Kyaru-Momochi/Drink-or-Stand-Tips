#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::Instant;

use drink_tips::assets::{app_icon_ico, select_icon_image};
use drink_tips::config::{load_or_create_config, save_config, AppConfig};
use drink_tips::popup_model::{popup_layout, PopupMotion, RectI, FLOAT_TIMER_MS};
use drink_tips::scheduler::{ReminderKind, ReminderTimers};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetClientRect, GetCursorPos,
    GetDlgItem, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, LoadCursorW, LoadIconW, MessageBoxW, MoveWindow, PostMessageW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage, BM_GETCHECK, BM_SETCHECK,
    CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA, HMENU, HWND_TOPMOST, IDC_ARROW, IDI_APPLICATION,
    LR_DEFAULTCOLOR, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MF_STRING, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SPI_GETWORKAREA, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNORMAL, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_NCCREATE, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_OVERLAPPED, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const MAIN_CLASS: &str = "DrinkTipsHiddenMain";
const CONFIG_CLASS: &str = "DrinkTipsConfig";
const POPUP_CLASS: &str = "DrinkTipsPopup";
const MUTEX_NAME: &str = "Local\\DrinkTipsSingleInstance";

const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_CONFIG: u32 = WM_APP + 2;
const TIMER_CHECK: usize = 1;
const TIMER_FLOAT: usize = 2;
const TRAY_UID: u32 = 1;

const IDM_OPEN_CONFIG: u16 = 1001;
const IDM_PAUSE: u16 = 1002;
const IDM_TEST_WATER: u16 = 1003;
const IDM_TEST_STAND: u16 = 1004;
const IDM_EXIT: u16 = 1005;

const IDC_WATER_ENABLED: i32 = 2001;
const IDC_WATER_INTERVAL: i32 = 2002;
const IDC_WATER_MESSAGE: i32 = 2003;
const IDC_STAND_ENABLED: i32 = 2004;
const IDC_STAND_INTERVAL: i32 = 2005;
const IDC_STAND_MESSAGE: i32 = 2006;
const IDC_POPUP_WIDTH: i32 = 2007;
const IDC_POPUP_HEIGHT: i32 = 2008;
const IDC_FLOAT_SPEED: i32 = 2009;
const IDC_START_LOGIN: i32 = 2010;
const IDC_SAVE: i32 = 2011;
const IDC_CLOSE_POPUP: i32 = 3001;

static mut APP: *mut AppState = null_mut();

struct AppState {
    hinstance: HINSTANCE,
    config_hwnd: HWND,
    config_path: PathBuf,
    config: AppConfig,
    timers: ReminderTimers,
    paused: bool,
    water_popup: HWND,
    stand_popup: HWND,
}

struct PopupData {
    kind: ReminderKind,
    message: String,
    motion: PopupMotion,
    width: i32,
    height: i32,
    reset_timer_on_close: bool,
}

fn main() {
    unsafe {
        let mutex_name = wide(MUTEX_NAME);
        let _mutex = CreateMutexW(null(), 1, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let class_name = wide(MAIN_CLASS);
            let hwnd = FindWindowW(class_name.as_ptr(), null());
            if !hwnd.is_null() {
                PostMessageW(hwnd, WM_SHOW_CONFIG, 0, 0);
            }
            return;
        }

        if let Err(message) = run_app() {
            message_box(null_mut(), "Drink Tips", &message, MB_ICONERROR);
        }
    }
}

unsafe fn run_app() -> Result<(), String> {
    let hinstance = GetModuleHandleW(null());
    register_classes(hinstance)?;

    let config_path = config_path();
    let config = load_or_create_config(&config_path).map_err(|err| err.to_string())?;
    apply_startup(config.start_on_login).map_err(|err| err.to_string())?;

    let main_class = wide(MAIN_CLASS);
    let title = wide("Drink Tips");
    let hwnd = CreateWindowExW(
        0,
        main_class.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPED,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        hinstance,
        null_mut(),
    );
    if hwnd.is_null() {
        return Err("无法创建主窗口".to_string());
    }

    let state = Box::new(AppState {
        hinstance,
        config_hwnd: null_mut(),
        config_path,
        timers: ReminderTimers::new(&config, Instant::now()),
        config,
        paused: false,
        water_popup: null_mut(),
        stand_popup: null_mut(),
    });
    APP = Box::into_raw(state);
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, APP as isize);

    add_tray_icon(hwnd)?;
    SetTimer(hwnd, TIMER_CHECK, 1000, None);

    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    Shell_NotifyIconW(NIM_DELETE, &mut tray_data(hwnd));
    drop(Box::from_raw(APP));
    APP = null_mut();
    Ok(())
}

unsafe fn register_classes(hinstance: HINSTANCE) -> Result<(), String> {
    register_class(hinstance, MAIN_CLASS, Some(main_wnd_proc))?;
    register_class(hinstance, CONFIG_CLASS, Some(config_wnd_proc))?;
    register_class(hinstance, POPUP_CLASS, Some(popup_wnd_proc))?;
    Ok(())
}

unsafe fn register_class(
    hinstance: HINSTANCE,
    name: &str,
    wnd_proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
) -> Result<(), String> {
    let class_name = wide(name);
    let cursor = LoadCursorW(null_mut(), IDC_ARROW);
    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: wnd_proc,
        hInstance: hinstance,
        lpszClassName: class_name.as_ptr(),
        hIcon: app_icon_handle(32),
        hCursor: cursor,
        ..zeroed()
    };
    if RegisterClassW(&wc) == 0 {
        return Err(format!("无法注册窗口类 {name}"));
    }
    Ok(())
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            if lparam as u32 == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_SHOW_CONFIG => {
            show_config_window(hwnd);
            0
        }
        WM_COMMAND => {
            let id = loword(wparam as usize);
            handle_main_command(hwnd, id);
            0
        }
        WM_TIMER => {
            if wparam == TIMER_CHECK {
                check_reminders(hwnd);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn handle_main_command(hwnd: HWND, id: u16) {
    let app = app();
    match id {
        IDM_OPEN_CONFIG => show_config_window(hwnd),
        IDM_PAUSE => {
            app.paused = !app.paused;
        }
        IDM_TEST_WATER => show_popup(ReminderKind::Water, true),
        IDM_TEST_STAND => show_popup(ReminderKind::Stand, true),
        IDM_EXIT => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let app = app();
    let menu = CreatePopupMenu();
    append_menu(menu, IDM_OPEN_CONFIG, "打开配置");
    append_menu(
        menu,
        IDM_PAUSE,
        if app.paused {
            "恢复提醒"
        } else {
            "暂停提醒"
        },
    );
    append_menu(menu, IDM_TEST_WATER, "立即喝水提醒");
    append_menu(menu, IDM_TEST_STAND, "立即站立提醒");
    append_menu(menu, IDM_EXIT, "退出");

    let mut point = POINT { x: 0, y: 0 };
    windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        point.x,
        point.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
}

unsafe fn check_reminders(_hwnd: HWND) {
    let app = app();
    if app.paused {
        return;
    }

    for kind in app.timers.due(Instant::now()) {
        show_popup(kind, false);
    }
}

unsafe fn show_popup(kind: ReminderKind, manual: bool) {
    let app = app();
    let target = match kind {
        ReminderKind::Water => &mut app.water_popup,
        ReminderKind::Stand => &mut app.stand_popup,
    };
    if !(*target).is_null() {
        SetForegroundWindow(*target);
        return;
    }

    let message = match kind {
        ReminderKind::Water => app.config.water_message.clone(),
        ReminderKind::Stand => app.config.stand_message.clone(),
    };
    let width = app.config.popup_width.clamp(220, 800) as i32;
    let height = app.config.popup_height.clamp(120, 500) as i32;
    let speed = app.config.float_speed.clamp(1, 20) as i32;
    let work = work_area();
    let x = work.left + (work.right - work.left - width).max(0) / 2;
    let y = work.top + (work.bottom - work.top - height).max(0) / 2;
    let data = Box::new(PopupData {
        kind,
        message,
        motion: PopupMotion::new(x, y, width, height, speed),
        width,
        height,
        reset_timer_on_close: !manual,
    });

    let class_name = wide(POPUP_CLASS);
    let title = wide(match kind {
        ReminderKind::Water => "喝水提醒",
        ReminderKind::Stand => "站立提醒",
    });
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        x,
        y,
        width,
        height,
        null_mut(),
        null_mut(),
        app.hinstance,
        Box::into_raw(data) as *mut c_void,
    );
    if hwnd.is_null() {
        return;
    }

    *target = hwnd;
    ShowWindow(hwnd, SW_SHOWNORMAL);
    SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    if manual {
        SetForegroundWindow(hwnd);
    }
}

unsafe extern "system" fn popup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let createstruct = lparam as *const CREATESTRUCTW;
            let data = (*createstruct).lpCreateParams as *mut PopupData;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);
            1
        }
        WM_CREATE => {
            let data = popup_data(hwnd);
            let mut client: RECT = zeroed();
            GetClientRect(hwnd, &mut client);
            let layout = popup_layout(client.right - client.left, client.bottom - client.top);
            create_label(
                hwnd,
                layout.message.left,
                layout.message.top,
                layout.message.width(),
                layout.message.height(),
                &data.message,
            );
            create_button(
                hwnd,
                IDC_CLOSE_POPUP,
                layout.button.left,
                layout.button.top,
                layout.button.width(),
                layout.button.height(),
                "我知道了",
            );
            SetTimer(hwnd, TIMER_FLOAT, FLOAT_TIMER_MS, None);
            0
        }
        WM_COMMAND => {
            if loword(wparam as usize) == IDC_CLOSE_POPUP as u16 {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_FLOAT {
                float_popup(hwnd);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let data_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupData;
            if !data_ptr.is_null() {
                let data = Box::from_raw(data_ptr);
                let app = app();
                match data.kind {
                    ReminderKind::Water => app.water_popup = null_mut(),
                    ReminderKind::Stand => app.stand_popup = null_mut(),
                }
                if data.reset_timer_on_close {
                    app.timers.close(data.kind, &app.config, Instant::now());
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn float_popup(hwnd: HWND) {
    let data = popup_data(hwnd);
    let work = work_area();
    let mut point = POINT { x: 0, y: 0 };
    let pointer = if GetCursorPos(&mut point) != 0 {
        Some((point.x, point.y))
    } else {
        None
    };
    let (x, y) = data.motion.advance(
        RectI::new(work.left, work.top, work.right, work.bottom),
        FLOAT_TIMER_MS,
        pointer,
    );

    MoveWindow(hwnd, x, y, data.width, data.height, 1);
}

unsafe extern "system" fn config_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            create_config_controls(hwnd);
            fill_config_controls(hwnd, &app().config);
            0
        }
        WM_COMMAND => {
            if loword(wparam as usize) == IDC_SAVE as u16 {
                save_from_config_window(hwnd);
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_DESTROY => {
            if !APP.is_null() {
                app().config_hwnd = null_mut();
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_config_window(parent: HWND) {
    let app = app();
    if !app.config_hwnd.is_null() {
        fill_config_controls(app.config_hwnd, &app.config);
        ShowWindow(app.config_hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(app.config_hwnd);
        return;
    }

    let class_name = wide(CONFIG_CLASS);
    let title = wide("Drink Tips 配置");
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPEDWINDOW,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        470,
        430,
        parent,
        null_mut(),
        app.hinstance,
        null_mut(),
    );
    if !hwnd.is_null() {
        app.config_hwnd = hwnd;
        ShowWindow(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
    }
}

unsafe fn create_config_controls(hwnd: HWND) {
    create_checkbox(hwnd, IDC_WATER_ENABLED, 20, 18, 120, 24, "启用喝水");
    create_label(hwnd, 155, 22, 70, 20, "间隔(分钟)");
    create_edit(hwnd, IDC_WATER_INTERVAL, 230, 18, 60, 24);
    create_label(hwnd, 20, 52, 80, 20, "喝水文案");
    create_edit(hwnd, IDC_WATER_MESSAGE, 100, 48, 330, 24);

    create_checkbox(hwnd, IDC_STAND_ENABLED, 20, 88, 120, 24, "启用站立");
    create_label(hwnd, 155, 92, 70, 20, "间隔(分钟)");
    create_edit(hwnd, IDC_STAND_INTERVAL, 230, 88, 60, 24);
    create_label(hwnd, 20, 122, 80, 20, "站立文案");
    create_edit(hwnd, IDC_STAND_MESSAGE, 100, 118, 330, 24);

    create_label(hwnd, 20, 170, 70, 20, "窗口宽度");
    create_edit(hwnd, IDC_POPUP_WIDTH, 100, 166, 70, 24);
    create_label(hwnd, 190, 170, 70, 20, "窗口高度");
    create_edit(hwnd, IDC_POPUP_HEIGHT, 270, 166, 70, 24);

    create_label(hwnd, 20, 208, 70, 20, "游走速度");
    create_edit(hwnd, IDC_FLOAT_SPEED, 100, 204, 70, 24);
    create_label(hwnd, 180, 208, 210, 20, "1 到 20，数字越大移动越快");

    create_checkbox(hwnd, IDC_START_LOGIN, 20, 252, 220, 24, "开机启动");
    create_button(hwnd, IDC_SAVE, 160, 320, 130, 34, "保存配置");
}

unsafe fn fill_config_controls(hwnd: HWND, cfg: &AppConfig) {
    set_checked(hwnd, IDC_WATER_ENABLED, cfg.water_enabled);
    set_checked(hwnd, IDC_STAND_ENABLED, cfg.stand_enabled);
    set_text(
        hwnd,
        IDC_WATER_INTERVAL,
        &cfg.water_interval_minutes.to_string(),
    );
    set_text(
        hwnd,
        IDC_STAND_INTERVAL,
        &cfg.stand_interval_minutes.to_string(),
    );
    set_text(hwnd, IDC_WATER_MESSAGE, &cfg.water_message);
    set_text(hwnd, IDC_STAND_MESSAGE, &cfg.stand_message);
    set_text(hwnd, IDC_POPUP_WIDTH, &cfg.popup_width.to_string());
    set_text(hwnd, IDC_POPUP_HEIGHT, &cfg.popup_height.to_string());
    set_text(hwnd, IDC_FLOAT_SPEED, &cfg.float_speed.to_string());
    set_checked(hwnd, IDC_START_LOGIN, cfg.start_on_login);
}

unsafe fn save_from_config_window(hwnd: HWND) {
    let app = app();
    let cfg = AppConfig {
        water_enabled: is_checked(hwnd, IDC_WATER_ENABLED),
        stand_enabled: is_checked(hwnd, IDC_STAND_ENABLED),
        water_interval_minutes: read_u32(hwnd, IDC_WATER_INTERVAL, 30, 1, 1440),
        stand_interval_minutes: read_u32(hwnd, IDC_STAND_INTERVAL, 60, 1, 1440),
        water_message: read_non_empty(hwnd, IDC_WATER_MESSAGE, "该喝水了"),
        stand_message: read_non_empty(hwnd, IDC_STAND_MESSAGE, "该站起来活动一下了"),
        popup_width: read_u32(hwnd, IDC_POPUP_WIDTH, 320, 220, 800),
        popup_height: read_u32(hwnd, IDC_POPUP_HEIGHT, 160, 120, 500),
        float_speed: read_u32(hwnd, IDC_FLOAT_SPEED, 4, 1, 20),
        start_on_login: is_checked(hwnd, IDC_START_LOGIN),
    };

    if let Err(err) =
        save_config(&app.config_path, &cfg).and_then(|_| apply_startup(cfg.start_on_login))
    {
        message_box(
            hwnd,
            "Drink Tips",
            &format!("保存失败：{err}"),
            MB_ICONERROR,
        );
        return;
    }

    app.config = cfg;
    app.timers.reconfigure(&app.config, Instant::now());
    fill_config_controls(hwnd, &app.config);
    message_box(hwnd, "Drink Tips", "配置已保存", MB_ICONINFORMATION);
}

unsafe fn add_tray_icon(hwnd: HWND) -> Result<(), String> {
    let mut data = tray_data(hwnd);
    data.hIcon = app_icon_handle(32);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    copy_wide_fixed(&mut data.szTip, "Drink Tips");
    if Shell_NotifyIconW(NIM_ADD, &mut data) == 0 {
        return Err("无法添加托盘图标".to_string());
    }
    Ok(())
}

unsafe fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = zeroed();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = TRAY_UID;
    data.uCallbackMessage = WM_TRAY;
    data
}

unsafe fn app_icon_handle(size: i32) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    if let Some(image) = select_icon_image(app_icon_ico(), size as u8) {
        let icon = CreateIconFromResourceEx(
            image.as_ptr(),
            image.len() as u32,
            1,
            0x0003_0000,
            size,
            size,
            LR_DEFAULTCOLOR,
        );
        if !icon.is_null() {
            return icon;
        }
    }

    LoadIconW(null_mut(), IDI_APPLICATION)
}

fn config_path() -> PathBuf {
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("DrinkTips").join("config.json")
}

fn apply_startup(enabled: bool) -> std::io::Result<()> {
    unsafe {
        let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let name = wide("DrinkTips");
        let mut key: HKEY = null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            null_mut(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        );
        if status != 0 {
            return Err(std::io::Error::from_raw_os_error(status as i32));
        }

        let result = if enabled {
            let exe = env::current_exe()?;
            let value = wide(&format!("\"{}\"", exe.to_string_lossy()));
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr() as *const u8,
                (value.len() * 2) as u32,
            )
        } else {
            let status = RegDeleteValueW(key, name.as_ptr());
            if status == 2 {
                0
            } else {
                status
            }
        };
        RegCloseKey(key);

        if result != 0 {
            return Err(std::io::Error::from_raw_os_error(result as i32));
        }
        Ok(())
    }
}

unsafe fn create_label(parent: HWND, x: i32, y: i32, w: i32, h: i32, text: &str) -> HWND {
    create_child(parent, "STATIC", 0, x, y, w, h, text, 0)
}

unsafe fn create_edit(parent: HWND, id: i32, x: i32, y: i32, w: i32, h: i32) -> HWND {
    create_child(parent, "EDIT", id, x, y, w, h, "", WS_BORDER | WS_TABSTOP)
}

unsafe fn create_checkbox(
    parent: HWND,
    id: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    text: &str,
) -> HWND {
    create_child(
        parent,
        "BUTTON",
        id,
        x,
        y,
        w,
        h,
        text,
        0x00000003 | WS_TABSTOP,
    )
}

unsafe fn create_button(parent: HWND, id: i32, x: i32, y: i32, w: i32, h: i32, text: &str) -> HWND {
    create_child(parent, "BUTTON", id, x, y, w, h, text, WS_TABSTOP)
}

unsafe fn create_child(
    parent: HWND,
    class_name: &str,
    id: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    text: &str,
    extra_style: u32,
) -> HWND {
    let class = wide(class_name);
    let label = wide(text);
    CreateWindowExW(
        0,
        class.as_ptr(),
        label.as_ptr(),
        WS_CHILD | WS_VISIBLE | extra_style,
        x,
        y,
        w,
        h,
        parent,
        id as HMENU,
        app().hinstance,
        null_mut(),
    )
}

unsafe fn append_menu(menu: HMENU, id: u16, text: &str) {
    let wide_text = wide(text);
    AppendMenuW(menu, MF_STRING, id as usize, wide_text.as_ptr());
}

unsafe fn set_checked(parent: HWND, id: i32, checked: bool) {
    SendMessageW(
        GetDlgItem(parent, id),
        BM_SETCHECK,
        if checked { BST_CHECKED } else { BST_UNCHECKED } as usize,
        0,
    );
}

unsafe fn is_checked(parent: HWND, id: i32) -> bool {
    SendMessageW(GetDlgItem(parent, id), BM_GETCHECK, 0, 0) == BST_CHECKED as isize
}

unsafe fn set_text(parent: HWND, id: i32, text: &str) {
    let text = wide(text);
    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowTextW(
        GetDlgItem(parent, id),
        text.as_ptr(),
    );
}

unsafe fn read_text(parent: HWND, id: i32) -> String {
    let hwnd = GetDlgItem(parent, id);
    let len = GetWindowTextLengthW(hwnd);
    let mut buf = vec![0u16; len as usize + 1];
    GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..len as usize])
        .trim()
        .to_string()
}

unsafe fn read_non_empty(parent: HWND, id: i32, fallback: &str) -> String {
    let text = read_text(parent, id);
    if text.is_empty() {
        fallback.to_string()
    } else {
        text
    }
}

unsafe fn read_u32(parent: HWND, id: i32, fallback: u32, min: u32, max: u32) -> u32 {
    read_text(parent, id)
        .parse::<u32>()
        .unwrap_or(fallback)
        .clamp(min, max)
}

unsafe fn work_area() -> RECT {
    let mut rect: RECT = zeroed();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect as *mut RECT as *mut c_void, 0) == 0 {
        rect.left = 0;
        rect.top = 0;
        rect.right = GetSystemMetrics(SM_CXSCREEN);
        rect.bottom = GetSystemMetrics(SM_CYSCREEN);
    }
    rect
}

unsafe fn message_box(parent: HWND, title: &str, text: &str, icon: u32) {
    let title = wide(title);
    let text = wide(text);
    MessageBoxW(parent, text.as_ptr(), title.as_ptr(), MB_OK | icon);
}

unsafe fn app<'a>() -> &'a mut AppState {
    &mut *APP
}

unsafe fn popup_data<'a>(hwnd: HWND) -> &'a mut PopupData {
    &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupData)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide_fixed(target: &mut [u16], text: &str) {
    let src = wide(text);
    let len = src.len().min(target.len());
    target[..len].copy_from_slice(&src[..len]);
    if len == target.len() {
        if let Some(last) = target.last_mut() {
            *last = 0;
        }
    }
}

fn loword(value: usize) -> u16 {
    (value & 0xffff) as u16
}
