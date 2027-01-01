use std::sync::{Arc, Mutex};

// MARK: - Windows System Dark Mode Detection

pub fn is_system_dark_mode() -> bool {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize") {
            if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
                return val == 0;
            }
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    false
}

pub fn system_dpi_scale() -> f32 {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
        let dpi = GetDpiForSystem();
        if dpi > 0 {
            return (dpi as f32 / 96.0).clamp(1.0, 2.5);
        }
        1.0
    }
    #[cfg(not(target_os = "windows"))]
    1.0
}

// MARK: - Launch at Login (HKCU\Software\Microsoft\Windows\CurrentVersion\Run)

const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_VALUE_NAME: &str = "PomoTimerClone";

pub fn is_launch_at_login_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(RUN_KEY_PATH) {
            return key.get_value::<String, _>(APP_VALUE_NAME).is_ok();
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    false
}

pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(RUN_KEY_PATH)
            .map_err(|e| format!("无法打开注册表启动项: {}", e))?;
        if enabled {
            let exe = std::env::current_exe().map_err(|e| format!("无法获取程序路径: {}", e))?;
            let val = format!("\"{}\"", exe.to_string_lossy());
            key.set_value(APP_VALUE_NAME, &val)
                .map_err(|e| format!("写入启动项失败: {}", e))?;
        } else {
            let _ = key.delete_value(APP_VALUE_NAME);
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Ok(())
    }
}

// MARK: - Screen Work Area & Main Window Control Helpers

/// Returns `(left, top, right, bottom)` of the primary monitor work area (excluding taskbar).
pub fn primary_work_area() -> (i32, i32, i32, i32) {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
        };
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect as *mut _ as *mut _, 0) != 0 {
            return (rect.left, rect.top, rect.right, rect.bottom);
        }
        (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN) - 48)
    }
    #[cfg(not(target_os = "windows"))]
    (0, 0, 1920, 1040)
}

/// Finds the Win32 HWND of our own main window by matching current process ID and exact window title.
pub fn find_own_main_hwnd(title: &str) -> isize {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
        };

        struct Search {
            pid: u32,
            target: Vec<u16>,
            found: isize,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let search = &mut *(lparam as *mut Search);
            let mut wpid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut wpid);
            if wpid == search.pid {
                let mut buf = [0u16; 128];
                let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                if len > 0 && buf[..len as usize] == search.target[..] {
                    search.found = hwnd as isize;
                    return 0; // stop enumerating
                }
            }
            1
        }

        let mut search = Search {
            pid: GetCurrentProcessId(),
            target: title.encode_utf16().collect(),
            found: 0,
        };
        EnumWindows(Some(enum_cb), &mut search as *mut _ as LPARAM);
        search.found
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = title;
        0
    }
}

pub fn is_window_actually_visible(hwnd: isize) -> bool {
    #[cfg(target_os = "windows")]
    unsafe {
        if hwnd == 0 {
            return false;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
        IsWindowVisible(hwnd as _) != 0 && IsIconic(hwnd as _) == 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hwnd;
        true
    }
}

pub fn show_and_focus_window(hwnd: isize) {
    #[cfg(target_os = "windows")]
    unsafe {
        if hwnd == 0 {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        };
        ShowWindow(hwnd as _, SW_RESTORE);
        ShowWindow(hwnd as _, SW_SHOW);
        BringWindowToTop(hwnd as _);
        SetForegroundWindow(hwnd as _);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = hwnd;
}

pub fn hide_window(hwnd: isize) {
    #[cfg(target_os = "windows")]
    unsafe {
        if hwnd == 0 {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
        ShowWindow(hwnd as _, SW_HIDE);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = hwnd;
}

pub fn post_close_window(hwnd: isize) {
    #[cfg(target_os = "windows")]
    unsafe {
        if hwnd == 0 {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
        PostMessageW(hwnd as _, WM_CLOSE, 0, 0);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = hwnd;
}

pub fn set_window_topmost(hwnd: isize, topmost: bool) {
    #[cfg(target_os = "windows")]
    unsafe {
        if hwnd == 0 {
            return;
        }
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        };
        SetWindowPos(
            hwnd as _,
            if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (hwnd, topmost);
    }
}

/// Applies genuine Windows 11 rounded corners, native drop shadow, and subtle DWM border matching theme.
pub fn apply_win11_window_style(hwnd: isize, is_dark: bool) {
    #[cfg(target_os = "windows")]
    unsafe {
        if hwnd == 0 {
            return;
        }
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmSetWindowAttribute(
                hwnd: windows_sys::Win32::Foundation::HWND,
                dw_attribute: u32,
                pv_attribute: *const core::ffi::c_void,
                cb_attribute: u32,
            ) -> i32;
        }

        // DWMWA_USE_IMMERSIVE_DARK_MODE = 20
        let dark_val: i32 = if is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd as _,
            20,
            &dark_val as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2
        let corner_pref: u32 = 2;
        let _ = DwmSetWindowAttribute(
            hwnd as _,
            33,
            &corner_pref as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        // DWMWA_BORDER_COLOR = 34 (COLORREF 0x00BBGGRR)
        let border_color: u32 = if is_dark { 0x003D_3936 } else { 0x00E0_DAD6 };
        let _ = DwmSetWindowAttribute(
            hwnd as _,
            34,
            &border_color as *const _ as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (hwnd, is_dark);
}

// MARK: - Shared App Command & Context Menu Descriptor

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum AppCommand {
    TogglePanel,
    OpenPanel,
    HidePanel,
    ToggleStartPause,
    AddFiveMinutes,
    SkipPhase,
    ResetPhase,
    ResetCycle,
    ApplyPreset(String),
    ToggleFloatingPill,
    Quit,
}

#[derive(Debug, Clone)]
pub struct MenuSnapshot {
    pub header_text: String,
    pub toggle_title: String,
    pub skip_title: String,
    pub cycle_reset_title: String,
    pub floating_visible: bool,
    pub active_preset_id: Option<String>,
    pub presets: Vec<(String, String)>, // (preset_id, label)
}

impl Default for MenuSnapshot {
    fn default() -> Self {
        Self {
            header_text: "专注 · 25:00".to_string(),
            toggle_title: "开始专注".to_string(),
            skip_title: "跳过当前番茄".to_string(),
            cycle_reset_title: "重置长休息周期 (0/4)".to_string(),
            floating_visible: true,
            active_preset_id: Some("25-5".to_string()),
            presets: vec![
                ("15-5".into(), "15 / 5  (长休 15m)".into()),
                ("25-5".into(), "25 / 5  (长休 15m)".into()),
                ("50-10".into(), "50 / 10  (长休 20m)".into()),
            ],
        }
    }
}

#[cfg(target_os = "windows")]
pub const CMD_TOGGLE_START_PAUSE: usize = 1001;
#[cfg(target_os = "windows")]
pub const CMD_ADD_FIVE: usize = 1002;
#[cfg(target_os = "windows")]
pub const CMD_SKIP_PHASE: usize = 1003;
#[cfg(target_os = "windows")]
pub const CMD_RESET_PHASE: usize = 1004;
#[cfg(target_os = "windows")]
pub const CMD_RESET_CYCLE: usize = 1005;
#[cfg(target_os = "windows")]
pub const CMD_TOGGLE_PILL: usize = 1006;
#[cfg(target_os = "windows")]
pub const CMD_OPEN_PANEL: usize = 1007;
#[cfg(target_os = "windows")]
pub const CMD_QUIT: usize = 1008;
#[cfg(target_os = "windows")]
pub const CMD_PRESET_BASE: usize = 2000;

/// Shows a fresh native Win32 popup context menu at cursor position and immediately invokes `on_cmd`.
#[cfg(target_os = "windows")]
pub unsafe fn show_native_context_menu(
    hwnd: windows_sys::Win32::Foundation::HWND,
    snapshot: &MenuSnapshot,
    on_cmd: &dyn Fn(AppCommand),
) {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow,
        TrackPopupMenu, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
        TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL,
    };

    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };

    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }

    let h_txt = to_wide(&snapshot.header_text);
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, h_txt.as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

    let t_txt = to_wide(&snapshot.toggle_title);
    AppendMenuW(menu, MF_STRING, CMD_TOGGLE_START_PAUSE, t_txt.as_ptr());

    let p5_txt = to_wide("+5 分钟");
    AppendMenuW(menu, MF_STRING, CMD_ADD_FIVE, p5_txt.as_ptr());

    let sk_txt = to_wide(&snapshot.skip_title);
    AppendMenuW(menu, MF_STRING, CMD_SKIP_PHASE, sk_txt.as_ptr());

    let rs_txt = to_wide("重置当前阶段");
    AppendMenuW(menu, MF_STRING, CMD_RESET_PHASE, rs_txt.as_ptr());

    let cr_txt = to_wide(&snapshot.cycle_reset_title);
    AppendMenuW(menu, MF_STRING, CMD_RESET_CYCLE, cr_txt.as_ptr());

    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

    let sub = CreatePopupMenu();
    if !sub.is_null() {
        for (idx, (pid, label)) in snapshot.presets.iter().enumerate() {
            let flags = MF_STRING
                | if snapshot.active_preset_id.as_deref() == Some(pid.as_str()) {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
            let lbl = to_wide(label);
            AppendMenuW(sub, flags, CMD_PRESET_BASE + idx, lbl.as_ptr());
        }
        let sub_title = to_wide("切换时长预设");
        AppendMenuW(menu, MF_POPUP, sub as usize, sub_title.as_ptr());
    }

    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

    let pill_txt = to_wide(if snapshot.floating_visible {
        "隐藏桌面液态水晶悬浮条"
    } else {
        "显示桌面液态水晶悬浮条"
    });
    AppendMenuW(menu, MF_STRING, CMD_TOGGLE_PILL, pill_txt.as_ptr());

    let open_txt = to_wide("打开主面板");
    AppendMenuW(menu, MF_STRING, CMD_OPEN_PANEL, open_txt.as_ptr());

    let quit_txt = to_wide("退出 Pomo Timer");
    AppendMenuW(menu, MF_STRING, CMD_QUIT, quit_txt.as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);

    // Microsoft-documented Win32 sequence for tray/notification popup menus
    SetForegroundWindow(hwnd);
    let selected = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    ) as usize;
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);

    match selected {
        0 => {}
        CMD_TOGGLE_START_PAUSE => on_cmd(AppCommand::ToggleStartPause),
        CMD_ADD_FIVE => on_cmd(AppCommand::AddFiveMinutes),
        CMD_SKIP_PHASE => on_cmd(AppCommand::SkipPhase),
        CMD_RESET_PHASE => on_cmd(AppCommand::ResetPhase),
        CMD_RESET_CYCLE => on_cmd(AppCommand::ResetCycle),
        CMD_TOGGLE_PILL => on_cmd(AppCommand::ToggleFloatingPill),
        CMD_OPEN_PANEL => on_cmd(AppCommand::OpenPanel),
        CMD_QUIT => on_cmd(AppCommand::Quit),
        x if x >= CMD_PRESET_BASE => {
            let idx = x - CMD_PRESET_BASE;
            if let Some((pid, _)) = snapshot.presets.get(idx) {
                on_cmd(AppCommand::ApplyPreset(pid.clone()));
            }
        }
        _ => {}
    }
}

// MARK: - Per-Pixel-Alpha Win32 Floating Dual-Capsule Pill Bar

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum PillEvent {
    Command(AppCommand),
    Moved(i32, i32),
}

struct PillSharedState {
    hwnd: isize,
    visible: bool,
    width: i32,
    height: i32,
    bgra: Vec<u8>,
    pos: Option<(i32, i32)>,
    menu_snapshot: MenuSnapshot,
    events: Vec<PillEvent>,
    on_immediate_cmd: Option<Arc<dyn Fn(AppCommand) + Send + Sync>>,
    dragging: bool,
    drag_moved: bool,
    drag_start_cursor: (i32, i32),
    drag_start_win: (i32, i32),
}

pub struct FloatingPillHandle {
    shared: Arc<Mutex<PillSharedState>>,
}

#[cfg(target_os = "windows")]
const WM_APP_UPDATE_PILL: u32 = 0x8000 + 42;
#[cfg(target_os = "windows")]
const WM_APP_SET_VISIBLE: u32 = 0x8000 + 43;
#[cfg(target_os = "windows")]
const WM_APP_CLOSE_PILL: u32 = 0x8000 + 44;

#[cfg(target_os = "windows")]
static GLOBAL_PILL_STATE: std::sync::OnceLock<Arc<Mutex<PillSharedState>>> = std::sync::OnceLock::new();

impl FloatingPillHandle {
    pub fn spawn(
        initial_visible: bool,
        initial_pos: Option<(i32, i32)>,
        on_immediate_cmd: Arc<dyn Fn(AppCommand) + Send + Sync>,
    ) -> Self {
        let shared = Arc::new(Mutex::new(PillSharedState {
            hwnd: 0,
            visible: initial_visible,
            width: 0,
            height: 0,
            bgra: Vec::new(),
            pos: initial_pos,
            menu_snapshot: MenuSnapshot::default(),
            events: Vec::new(),
            on_immediate_cmd: Some(on_immediate_cmd),
            dragging: false,
            drag_moved: false,
            drag_start_cursor: (0, 0),
            drag_start_win: (0, 0),
        }));

        #[cfg(target_os = "windows")]
        {
            let _ = GLOBAL_PILL_STATE.set(shared.clone());
            let thread_shared = shared.clone();
            std::thread::Builder::new()
                .name("floating-pill".into())
                .spawn(move || {
                    run_pill_window_loop(thread_shared, initial_visible);
                })
                .ok();
        }

        Self { shared }
    }

    pub fn update_menu_snapshot(&self, snap: MenuSnapshot) {
        self.shared.lock().unwrap().menu_snapshot = snap;
    }

    pub fn set_position(&self, pos: Option<(i32, i32)>) {
        let hwnd = {
            let mut st = self.shared.lock().unwrap();
            st.pos = pos;
            st.hwnd
        };
        #[cfg(target_os = "windows")]
        if hwnd != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    hwnd as _,
                    WM_APP_UPDATE_PILL,
                    0,
                    0,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = hwnd;
    }

    pub fn update_image(&self, width: u32, height: u32, premul_bgra: Vec<u8>) {
        let hwnd = {
            let mut st = self.shared.lock().unwrap();
            st.width = width as i32;
            st.height = height as i32;
            st.bgra = premul_bgra;
            st.hwnd
        };
        #[cfg(target_os = "windows")]
        if hwnd != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    hwnd as _,
                    WM_APP_UPDATE_PILL,
                    0,
                    0,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = hwnd;
    }

    pub fn set_visible(&self, visible: bool) {
        let hwnd = {
            let mut st = self.shared.lock().unwrap();
            st.visible = visible;
            st.hwnd
        };
        #[cfg(target_os = "windows")]
        if hwnd != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    hwnd as _,
                    WM_APP_SET_VISIBLE,
                    if visible { 1 } else { 0 },
                    0,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = hwnd;
    }

    pub fn drain_events(&self) -> Vec<PillEvent> {
        let mut st = self.shared.lock().unwrap();
        std::mem::take(&mut st.events)
    }

    pub fn shutdown(&self) {
        let hwnd = self.shared.lock().unwrap().hwnd;
        #[cfg(target_os = "windows")]
        if hwnd != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    hwnd as _,
                    WM_APP_CLOSE_PILL,
                    0,
                    0,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = hwnd;
    }
}

#[cfg(target_os = "windows")]
fn run_pill_window_loop(shared: Arc<Mutex<PillSharedState>>, initial_visible: bool) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetMessageW, LoadCursorW, RegisterClassExW,
        ShowWindow, TranslateMessage, IDC_HAND, MSG, SW_HIDE, SW_SHOWNOACTIVATE, WNDCLASSEXW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name: Vec<u16> = "PomoTimerFloatingPillClass\0".encode_utf16().collect();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(pill_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_HAND),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let (_wl, _wt, wr, wb) = primary_work_area();
        let (init_x, init_y) = shared
            .lock()
            .unwrap()
            .pos
            .unwrap_or((wr - 300, wb - 54));

        let title: Vec<u16> = "PomoTimerHUD\0".encode_utf16().collect();
        let hwnd: HWND = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            init_x,
            init_y,
            260,
            40,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );

        if hwnd.is_null() {
            return;
        }

        shared.lock().unwrap().hwnd = hwnd as isize;
        apply_layered_bitmap(hwnd, &shared);
        ShowWindow(hwnd, if initial_visible { SW_SHOWNOACTIVATE } else { SW_HIDE });

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(target_os = "windows")]
unsafe fn apply_layered_bitmap(
    hwnd: windows_sys::Win32::Foundation::HWND,
    shared: &Arc<Mutex<PillSharedState>>,
) {
    use windows_sys::Win32::Foundation::{POINT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        BLENDFUNCTION, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

    let (w, h, bgra, saved_pos) = {
        let st = shared.lock().unwrap();
        if st.width <= 0 || st.height <= 0 || st.bgra.len() < (st.width * st.height * 4) as usize {
            return;
        }
        (st.width, st.height, st.bgra.clone(), st.pos)
    };

    let (work_l, work_t, work_r, work_b) = primary_work_area();
    let dst_x = if let Some((px, _)) = saved_pos {
        px.clamp(work_l, (work_r - w - 4).max(work_l))
    } else {
        (work_r - w - 16).max(work_l)
    };
    let dst_y = if let Some((_, py)) = saved_pos {
        py.clamp(work_t, (work_b - h - 4).max(work_t))
    } else {
        (work_b - h - 10).max(work_t)
    };

    let screen_dc = GetDC(std::ptr::null_mut());
    let mem_dc = CreateCompatibleDC(screen_dc);

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed(); 1],
    };

    let mut bits_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
    if !dib.is_null() && !bits_ptr.is_null() {
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits_ptr as *mut u8, (w * h * 4) as usize);
        let old_obj = SelectObject(mem_dc, dib);

        let pt_dst = POINT { x: dst_x, y: dst_y };
        let sz = SIZE { cx: w, cy: h };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        UpdateLayeredWindow(
            hwnd,
            screen_dc,
            &pt_dst,
            &sz,
            mem_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );

        SelectObject(mem_dc, old_obj);
        DeleteObject(dib);
    }

    DeleteDC(mem_dc);
    ReleaseDC(std::ptr::null_mut(), screen_dc);
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn pill_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowRect, PostQuitMessage, SetWindowPos,
        ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
        WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
    };

    let Some(shared) = GLOBAL_PILL_STATE.get() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_APP_UPDATE_PILL => {
            apply_layered_bitmap(hwnd, shared);
            0
        }
        WM_APP_SET_VISIBLE => {
            ShowWindow(hwnd, if wparam != 0 { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if wparam != 0 {
                apply_layered_bitmap(hwnd, shared);
            }
            0
        }
        WM_APP_CLOSE_PILL => {
            DestroyWindow(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            let mut cur = POINT { x: 0, y: 0 };
            GetCursorPos(&mut cur);
            let mut wr = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(hwnd, &mut wr);
            let mut st = shared.lock().unwrap();
            st.dragging = true;
            st.drag_moved = false;
            st.drag_start_cursor = (cur.x, cur.y);
            st.drag_start_win = (wr.left, wr.top);
            SetCapture(hwnd);
            0
        }
        WM_MOUSEMOVE => {
            let (should_move, nx, ny) = {
                let mut st = shared.lock().unwrap();
                if !st.dragging {
                    (false, 0, 0)
                } else {
                    let mut cur = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut cur);
                    let dx = cur.x - st.drag_start_cursor.0;
                    let dy = cur.y - st.drag_start_cursor.1;
                    if dx.abs() > 3 || dy.abs() > 3 {
                        st.drag_moved = true;
                    }
                    if st.drag_moved {
                        let nx = st.drag_start_win.0 + dx;
                        let ny = st.drag_start_win.1 + dy;
                        st.pos = Some((nx, ny));
                        (true, nx, ny)
                    } else {
                        (false, 0, 0)
                    }
                }
            };
            if should_move {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    nx,
                    ny,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            0
        }
        WM_LBUTTONUP => {
            let (cb, fire_toggle) = {
                let mut st = shared.lock().unwrap();
                let mut toggle = false;
                if st.dragging {
                    st.dragging = false;
                    ReleaseCapture();
                    if st.drag_moved {
                        if let Some((px, py)) = st.pos {
                            st.events.push(PillEvent::Moved(px, py));
                        }
                    } else {
                        toggle = true;
                    }
                }
                (st.on_immediate_cmd.clone(), toggle)
            };
            if fire_toggle {
                if let Some(f) = cb {
                    f(AppCommand::TogglePanel);
                }
            }
            0
        }
        WM_RBUTTONUP => {
            let (snap, cb) = {
                let st = shared.lock().unwrap();
                (st.menu_snapshot.clone(), st.on_immediate_cmd.clone())
            };
            show_native_context_menu(hwnd, &snap, &|cmd| {
                if let Some(ref f) = cb {
                    f(cmd);
                }
            });
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
