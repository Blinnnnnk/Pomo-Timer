use std::sync::{Arc, Mutex};

use crate::platform::{show_native_context_menu, AppCommand, MenuSnapshot};

#[derive(Default)]
struct TraySharedState {
    hwnd: isize,
    icon_rgba: Vec<u8>,
    icon_size: u32,
    icon_dirty: bool,
    tooltip: String,
    tooltip_dirty: bool,
    menu_snapshot: MenuSnapshot,
    on_command: Option<Arc<dyn Fn(AppCommand) + Send + Sync>>,
}

/// Pure Win32 system tray icon running on its own dedicated message thread.
/// Works 100% independently of eframe/winit visibility, survives TaskbarCreated,
/// never drops clicks when Shell_NotifyIconGetRect fails, and builds fresh menus on right-click.
pub struct TrayController {
    shared: Arc<Mutex<TraySharedState>>,
    last_icon_rgba: Vec<u8>,
    last_tooltip: String,
}

#[cfg(target_os = "windows")]
const WM_TRAY_CALLBACK: u32 = 0x8000 + 101;
#[cfg(target_os = "windows")]
const WM_TRAY_UPDATE: u32 = 0x8000 + 102;
#[cfg(target_os = "windows")]
const WM_TRAY_CLOSE: u32 = 0x8000 + 103;
#[cfg(target_os = "windows")]
const TRAY_ICON_ID: u32 = 1;

#[cfg(target_os = "windows")]
static GLOBAL_TRAY_STATE: std::sync::OnceLock<Arc<Mutex<TraySharedState>>> = std::sync::OnceLock::new();
#[cfg(target_os = "windows")]
static TASKBAR_CREATED_MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

impl TrayController {
    pub fn spawn(
        initial_rgba: Vec<u8>,
        icon_size: u32,
        initial_tooltip: String,
        initial_menu: MenuSnapshot,
        on_command: Arc<dyn Fn(AppCommand) + Send + Sync>,
    ) -> Self {
        let shared = Arc::new(Mutex::new(TraySharedState {
            hwnd: 0,
            icon_rgba: initial_rgba.clone(),
            icon_size,
            icon_dirty: true,
            tooltip: initial_tooltip.clone(),
            tooltip_dirty: true,
            menu_snapshot: initial_menu,
            on_command: Some(on_command),
        }));

        #[cfg(target_os = "windows")]
        {
            let _ = GLOBAL_TRAY_STATE.set(shared.clone());
            let thread_shared = shared.clone();
            std::thread::Builder::new()
                .name("tray-icon".into())
                .spawn(move || {
                    run_tray_loop(thread_shared);
                })
                .ok();
        }

        Self {
            shared,
            last_icon_rgba: initial_rgba,
            last_tooltip: initial_tooltip,
        }
    }

    pub fn update(
        &mut self,
        rgba: Vec<u8>,
        size: u32,
        tooltip: &str,
        menu_snapshot: MenuSnapshot,
    ) {
        let icon_changed = rgba != self.last_icon_rgba;
        let tip_changed = tooltip != self.last_tooltip;

        let hwnd = {
            let mut st = self.shared.lock().unwrap();
            st.menu_snapshot = menu_snapshot;
            if icon_changed {
                st.icon_rgba = rgba.clone();
                st.icon_size = size;
                st.icon_dirty = true;
            }
            if tip_changed {
                st.tooltip = tooltip.to_string();
                st.tooltip_dirty = true;
            }
            st.hwnd
        };

        if icon_changed {
            self.last_icon_rgba = rgba;
        }
        if tip_changed {
            self.last_tooltip = tooltip.to_string();
        }

        #[cfg(target_os = "windows")]
        if (icon_changed || tip_changed) && hwnd != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    hwnd as _,
                    WM_TRAY_UPDATE,
                    0,
                    0,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = hwnd;
    }

    pub fn shutdown(&self) {
        let hwnd = self.shared.lock().unwrap().hwnd;
        #[cfg(target_os = "windows")]
        if hwnd != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    hwnd as _,
                    WM_TRAY_CLOSE,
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
fn run_tray_loop(shared: Arc<Mutex<TraySharedState>>) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetMessageW, RegisterClassW, RegisterWindowMessageW,
        TranslateMessage, MSG, WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
    };

    unsafe {
        let tb_msg_name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
        let _ = TASKBAR_CREATED_MSG.set(RegisterWindowMessageW(tb_msg_name.as_ptr()));

        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name: Vec<u16> = "PomoTimerNativeTrayClass\0".encode_utf16().collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let title: Vec<u16> = "PomoTimerTray\0".encode_utf16().collect();
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        shared.lock().unwrap().hwnd = hwnd as isize;
        add_or_modify_tray_icon(hwnd, &shared, true);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        remove_tray_icon(hwnd);
    }
}

#[cfg(target_os = "windows")]
thread_local! {
    static CURRENT_HICON: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

#[cfg(target_os = "windows")]
unsafe fn create_hicon_from_rgba(rgba: &[u8], size: u32) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    use windows_sys::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, ICONINFO};

    let w = size as i32;
    let h = size as i32;
    if w <= 0 || h <= 0 || rgba.len() < (w * h * 4) as usize {
        return std::ptr::null_mut();
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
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
    let color_bmp = CreateDIBSection(
        std::ptr::null_mut(),
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        std::ptr::null_mut(),
        0,
    );
    if color_bmp.is_null() || bits_ptr.is_null() {
        return std::ptr::null_mut();
    }

    // Copy unpremultiplied RGBA -> BGRA
    let dst = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (w * h * 4) as usize);
    for (d, s) in dst.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = s[3];
    }

    // 1-bit monochrome mask (all zeros = use alpha channel from 32-bit DIB)
    let mask_bytes = vec![0u8; (((w + 15) / 16) * 2 * h) as usize];
    let mask_bmp = CreateBitmap(w, h, 1, 1, mask_bytes.as_ptr() as *const _);

    let info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let hicon = CreateIconIndirect(&info);

    if !mask_bmp.is_null() {
        DeleteObject(mask_bmp);
    }
    DeleteObject(color_bmp);
    hicon
}

#[cfg(target_os = "windows")]
unsafe fn add_or_modify_tray_icon(
    hwnd: windows_sys::Win32::Foundation::HWND,
    shared: &Arc<Mutex<TraySharedState>>,
    is_add: bool,
) {
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;

    let (rgba, size, icon_dirty, tip, tip_dirty) = {
        let mut st = shared.lock().unwrap();
        let id = st.icon_dirty;
        let td = st.tooltip_dirty;
        st.icon_dirty = false;
        st.tooltip_dirty = false;
        (st.icon_rgba.clone(), st.icon_size, id, st.tooltip.clone(), td)
    };

    let mut flags = 0u32;
    let mut new_hicon = std::ptr::null_mut();

    if is_add {
        flags |= NIF_MESSAGE;
    }
    if is_add || icon_dirty {
        new_hicon = create_hicon_from_rgba(&rgba, size);
        if !new_hicon.is_null() {
            flags |= NIF_ICON;
        }
    }

    let mut sz_tip = [0u16; 128];
    if is_add || tip_dirty {
        let wide: Vec<u16> = tip.encode_utf16().collect();
        let copy_len = wide.len().min(127);
        sz_tip[..copy_len].copy_from_slice(&wide[..copy_len]);
        flags |= NIF_TIP;
    }

    if flags == 0 {
        return;
    }

    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: flags,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: if !new_hicon.is_null() {
            new_hicon
        } else {
            CURRENT_HICON.with(|c| c.get() as _)
        },
        szTip: sz_tip,
        ..std::mem::zeroed()
    };

    let cmd = if is_add { NIM_ADD } else { NIM_MODIFY };
    Shell_NotifyIconW(cmd, &nid);

    if !new_hicon.is_null() {
        let old = CURRENT_HICON.with(|c| c.replace(new_hicon as isize));
        if old != 0 {
            DestroyIcon(old as _);
        }
    }
}

#[cfg(target_os = "windows")]
unsafe fn remove_tray_icon(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIM_DELETE, NOTIFYICONDATAW};
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;

    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..std::mem::zeroed()
    };
    Shell_NotifyIconW(NIM_DELETE, &nid);

    let old = CURRENT_HICON.with(|c| c.replace(0));
    if old != 0 {
        DestroyIcon(old as _);
    }
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn tray_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, DestroyWindow, PostQuitMessage, WM_CONTEXTMENU, WM_DESTROY,
        WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP,
    };

    let Some(shared) = GLOBAL_TRAY_STATE.get() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    let tb_created = TASKBAR_CREATED_MSG.get().copied().unwrap_or(0);
    if tb_created != 0 && msg == tb_created {
        add_or_modify_tray_icon(hwnd, shared, true);
        return 0;
    }

    match msg {
        WM_TRAY_UPDATE => {
            add_or_modify_tray_icon(hwnd, shared, false);
            0
        }
        WM_TRAY_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_TRAY_CALLBACK => {
            let ev = (lparam & 0xFFFF) as u32;
            match ev {
                WM_LBUTTONUP => {
                    let cb = shared.lock().unwrap().on_command.clone();
                    if let Some(f) = cb {
                        f(AppCommand::TogglePanel);
                    }
                }
                WM_LBUTTONDBLCLK => {
                    let cb = shared.lock().unwrap().on_command.clone();
                    if let Some(f) = cb {
                        f(AppCommand::OpenPanel);
                    }
                }
                WM_RBUTTONUP | WM_CONTEXTMENU => {
                    let (snap, cb) = {
                        let st = shared.lock().unwrap();
                        (st.menu_snapshot.clone(), st.on_command.clone())
                    };
                    show_native_context_menu(hwnd, &snap, &|cmd| {
                        if let Some(ref f) = cb {
                            f(cmd);
                        }
                    });
                }
                _ => {}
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
