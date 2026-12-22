use super::*;
use windows_sys::Win32::UI::Shell::*;
pub const CALLBACK: u32 = WM_APP + 2;
pub const RESTORE: u32 = WM_APP + 3;
pub const HIDE: u32 = WM_APP + 4;
thread_local! {
    pub static READY:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    pub static RESTART:std::cell::Cell<u32>=const{std::cell::Cell::new(u32::MAX)};
}
fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}
pub fn install(hwnd: HWND) {
    // SAFETY: resource and shell callback are owned by the UI thread.
    unsafe {
        let mut info = data(hwnd);
        info.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        info.uCallbackMessage = CALLBACK;
        info.hIcon = SendMessageW(hwnd, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
        for (dst, c) in info.szTip.iter_mut().zip("Orbit".encode_utf16()) {
            *dst = c;
        }
        READY.set(Shell_NotifyIconW(NIM_ADD, &info) != 0);
        let restart = RegisterWindowMessageW(w!("TaskbarCreated"));
        if restart != 0 {
            RESTART.set(restart)
        }
    }
}
pub fn remove(hwnd: HWND) {
    if READY.replace(false) {
        // SAFETY: the window is still valid during WM_DESTROY.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
        }
    }
}
pub fn click(hwnd: HWND, event: u32) {
    // SAFETY: all menu resources are local and released after tracking.
    unsafe {
        match event {
            WM_LBUTTONUP => {
                PostMessageW(hwnd, RESTORE, 0, 0);
            }
            WM_RBUTTONUP => {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return;
                }
                AppendMenuW(
                    menu,
                    MF_STRING,
                    1,
                    if ui::locale::id() {
                        w!("Buka Orbit")
                    } else {
                        w!("Open Orbit")
                    },
                );
                AppendMenuW(
                    menu,
                    MF_STRING,
                    2,
                    if ui::locale::id() {
                        w!("Tampilkan widget")
                    } else {
                        w!("Show widget")
                    },
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(
                    menu,
                    MF_STRING,
                    3,
                    if ui::locale::id() {
                        w!("Keluar dari Orbit")
                    } else {
                        w!("Quit Orbit")
                    },
                );
                let mut point = POINT::default();
                GetCursorPos(&mut point);
                SetForegroundWindow(hwnd);
                let choice = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    point.x,
                    point.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
                match choice {
                    1 | 2 => {
                        PostMessageW(hwnd, RESTORE, choice as usize, 0);
                    }
                    3 => PostQuitMessage(0),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

pub fn notify(hwnd: HWND, message: &str) {
    let mut info = data(hwnd);
    info.uFlags = NIF_INFO;
    info.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
    for (dst, c) in info.szInfoTitle.iter_mut().zip("Orbit".encode_utf16()) {
        *dst = c;
    }
    for (dst, c) in info.szInfo.iter_mut().zip(message.encode_utf16().take(255)) {
        *dst = c;
    }
    // SAFETY: same live icon ID and HWND as install. Both strings are terminated.
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &info);
    }
}
