use super::*;
use std::{cell::RefCell, collections::HashMap};
use windows_sys::Win32::UI::Shell::*;
pub const CALLBACK: u32 = WM_APP + 2;
pub const RESTORE: u32 = WM_APP + 3;
pub const HIDE: u32 = WM_APP + 4;
thread_local! {
    pub static SHOWN:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    pub static READY:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    pub static RESTART:std::cell::Cell<u32>=const{std::cell::Cell::new(u32::MAX)};
    static ICONS:RefCell<HashMap<&'static str, HICON>>=RefCell::new(HashMap::new());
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
    ICONS.with(|icons| {
        for (_, icon) in icons.borrow_mut().drain() {
            if !icon.is_null() {
                // SAFETY: each cached icon was created by CreateIconIndirect on this thread.
                unsafe {
                    DestroyIcon(icon);
                }
            }
        }
    });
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
            NIN_BALLOONSHOW => SHOWN.set(true),
            WM_LBUTTONUP | NIN_BALLOONUSERCLICK => {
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

fn provider_icon(provider: &str) -> HICON {
    let Some((key, bytes)) = ui::marks::bytes(provider) else {
        return null_mut();
    };
    ICONS.with(|cache| {
        if let Some(&icon) = cache.borrow().get(key) {
            return icon;
        }
        let Ok(decoded) = image::load_from_memory(bytes) else {
            return null_mut();
        };
        // SAFETY: Win32 GDI bitmaps are created and destroyed synchronously on the UI thread.
        let icon = unsafe {
            let side = GetSystemMetrics(SM_CXICON).clamp(32, 128) as u32;
            let mut rgba = decoded
                .resize_exact(side, side, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            if key == "Augment Code" {
                for p in rgba.pixels_mut() {
                    p[0] = 255;
                    p[1] = 255;
                    p[2] = 255;
                }
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: side as i32,
                    biHeight: -(side as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = null_mut();
            let color =
                CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if color.is_null() || bits.is_null() {
                return null_mut();
            }
            let dst =
                std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), (side * side) as usize);
            for (out, px) in dst.iter_mut().zip(rgba.pixels()) {
                *out = [px[2], px[1], px[0], px[3]];
            }
            let mask = CreateBitmap(side as i32, side as i32, 1, 1, null());
            let icon = if mask.is_null() {
                null_mut()
            } else {
                let ii = ICONINFO {
                    fIcon: 1,
                    xHotspot: 0,
                    yHotspot: 0,
                    hbmMask: mask,
                    hbmColor: color,
                };
                let handle = CreateIconIndirect(&ii);
                DeleteObject(mask);
                handle
            };
            DeleteObject(color);
            icon
        };
        if !icon.is_null() {
            cache.borrow_mut().insert(key, icon);
        }
        icon
    })
}

pub fn notify(hwnd: HWND, message: &ui::alerts::Notification, silent: bool) -> bool {
    let mut info = data(hwnd);
    info.uFlags = NIF_INFO;
    let custom = message
        .provider
        .as_deref()
        .map(provider_icon)
        .unwrap_or(null_mut());
    // Use the subscription's provider logo when available, falling back to Orbit's icon.
    info.hBalloonIcon = if !custom.is_null() {
        custom
    } else {
        unsafe { SendMessageW(hwnd, WM_GETICON, ICON_BIG as usize, 0) as HICON }
    };
    let icon = if info.hBalloonIcon.is_null() {
        NIIF_INFO
    } else {
        NIIF_USER | NIIF_LARGE_ICON
    };
    info.dwInfoFlags = icon | NIIF_RESPECT_QUIET_TIME | if silent { NIIF_NOSOUND } else { 0 };
    let title = format!("Orbit  ·  {}", ui::locale::tr(message.title));
    for (dst, c) in info
        .szInfoTitle
        .iter_mut()
        .zip(title.encode_utf16().take(63))
    {
        *dst = c;
    }
    for (dst, c) in info
        .szInfo
        .iter_mut()
        .zip(ui::locale::tr(&message.body).encode_utf16().take(255))
    {
        *dst = c;
    }
    // SAFETY: same live icon ID and HWND as install. Both strings are terminated.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &info) != 0 }
}
