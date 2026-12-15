#![windows_subsystem = "windows"]

mod pet;
mod sprites;
mod titlebar;

use pet::Pet;
use sprites::Sprites;
use std::{io, ptr, time::Instant};
use titlebar::Seat;
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const CLASS: *const u16 = w!("DorowareDesktopPet");
const TRAY: u32 = WM_APP + 1;
const MENU: u32 = WM_APP + 2;
const REFIT: u32 = WM_APP + 3;
const LOST_CAPTURE: u32 = WM_APP + 4;
const WIDTHS: [i32; 3] = [112, 160, 224];

// Forward synchronous notifications to the main loop, which owns all pet state.
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => PostQuitMessage(0),
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
                PostMessageW(hwnd, REFIT, 0, 0);
            }
            WM_CAPTURECHANGED => {
                PostMessageW(hwnd, LOST_CAPTURE, 0, 0);
            }
            TRAY if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP) => {
                PostMessageW(hwnd, MENU, 0, 0);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    0
}

fn work_area(hwnd: HWND) -> io::Result<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(info.rcWork)
}

fn menu(hwnd: HWND, paused: bool, size: usize, title_bars: bool) -> i32 {
    unsafe {
        let popup = CreatePopupMenu();
        if popup.is_null() {
            return 0;
        }
        let label = if paused { w!("&Resume") } else { w!("&Pause") };
        AppendMenuW(popup, MF_STRING, 1, label);
        AppendMenuW(popup, MF_STRING, 6, w!("Play &next animation"));
        AppendMenuW(popup, MF_STRING, 8, w!("Sit &here"));
        let checked = if title_bars { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(popup, MF_STRING | checked, 9, w!("Sit on &title bars"));
        AppendMenuW(popup, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(popup, MF_STRING, 2, w!("&Small"));
        AppendMenuW(popup, MF_STRING, 3, w!("&Medium"));
        AppendMenuW(popup, MF_STRING, 4, w!("&Large"));
        AppendMenuW(popup, MF_STRING, 5, w!("&Original size (320 × 288)"));
        CheckMenuRadioItem(popup, 2, 5, 2 + size as u32, MF_BYCOMMAND);
        AppendMenuW(popup, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(popup, MF_STRING, 7, w!("&Quit Doroware"));
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            hwnd,
            ptr::null(),
        );
        DestroyMenu(popup);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        choice
    }
}

fn play(hwnd: HWND) -> io::Result<()> {
    let width = |size: usize| {
        if size == 3 {
            sprites::NATIVE_WIDTH
        } else {
            WIDTHS[size] * unsafe { GetDpiForWindow(hwnd) } as i32 / 96
        }
    };
    let mut size = 1;
    let mut sprites = Sprites::new(width(size))?;
    let mut pet = Pet::new(work_area(hwnd)?, sprites.size);
    let mut title_bars = true;
    let mut seat: Option<Seat> = None;
    let mut last_frame = None;
    let mut interval = 0;
    let mut last_tick = Instant::now();
    let mut dt = 0.0;
    let mut msg = MSG::default();
    loop {
        if let Some(target) = seat {
            let at = target.position(hwnd, work_area(hwnd)?, sprites.size);
            if !pet.follow_seat(at) {
                seat = None;
            }
        } else if title_bars
            && pet.ready_for_seat(dt)
            && let Some((target, at)) = Seat::find(hwnd, work_area(hwnd)?, sprites.size, None)
        {
            seat = Some(target);
            pet.run_to(at, true);
        }
        let (pos, frame, mut delay) = pet.tick(dt);
        // A paused pose is still attached to its window.
        if delay == 0 && seat.is_some() {
            delay = 80;
        }
        let key = (pos.x, pos.y, frame, pet.right, sprites.size.cx);
        if last_frame != Some(key) {
            sprites.draw(hwnd, pos, frame, pet.right)?;
            if last_frame.is_none() {
                unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            }
            last_frame = Some(key);
        }
        unsafe {
            if interval != delay {
                if delay == 0 {
                    KillTimer(hwnd, 1);
                } else if SetTimer(hwnd, 1, delay, None) == 0 {
                    return Err(io::Error::last_os_error());
                }
                interval = delay;
                last_tick = Instant::now();
            }
            match GetMessageW(&mut msg, ptr::null_mut(), 0, 0) {
                -1 => return Err(io::Error::last_os_error()),
                0 => return Ok(()),
                _ => {}
            }
            dt = 0.0;
            match msg.message {
                WM_TIMER if msg.wParam == 1 => {
                    let now = Instant::now();
                    dt = now.duration_since(last_tick).as_secs_f32().min(0.12);
                    last_tick = now;
                }
                WM_LBUTTONDOWN => {
                    SetCapture(hwnd);
                    pet.hold(msg.pt);
                }
                WM_MOUSEMOVE if pet.held() => pet.drag(msg.pt),
                WM_LBUTTONUP | LOST_CAPTURE if pet.held() => {
                    let dropped = pet.release(msg.message == WM_LBUTTONUP);
                    ReleaseCapture();
                    if dropped
                        && title_bars
                        && let Some((target, at)) =
                            Seat::find(hwnd, work_area(hwnd)?, sprites.size, Some(msg.pt))
                    {
                        seat = Some(target);
                        pet.sit(Some(at));
                    }
                    PostMessageW(hwnd, REFIT, 0, 0);
                }
                WM_RBUTTONDOWN | MENU if !pet.held() => {
                    match menu(hwnd, pet.paused, size, title_bars) {
                        1 => pet.toggle_pause(),
                        choice @ 2..=5 => {
                            size = (choice - 2) as usize;
                            PostMessageW(hwnd, REFIT, 0, 0);
                        }
                        6 => pet.play_next(),
                        7 => return Ok(()),
                        8 => {
                            seat = None;
                            pet.sit(None);
                        }
                        9 => {
                            title_bars = !title_bars;
                            if !title_bars && seat.take().is_some() {
                                pet.follow_seat(None);
                            }
                        }
                        _ => {}
                    }
                    last_tick = Instant::now();
                }
                REFIT if !pet.held() => {
                    let width = width(size);
                    if width != sprites.size.cx {
                        sprites = Sprites::new(width)?;
                    }
                    pet.fit(work_area(hwnd)?, sprites.size);
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

fn run() -> io::Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let existing = FindWindowW(CLASS, ptr::null());
        if !existing.is_null() {
            PostMessageW(existing, MENU, 0, 0);
            return Ok(());
        }
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(ptr::null()),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_HAND),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(io::Error::last_os_error());
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!("Doroware"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            ptr::null_mut(),
            ptr::null_mut(),
            class.hInstance,
            ptr::null(),
        );
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut tray = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(class.hInstance, ptr::without_provenance(1)),
            ..Default::default()
        };
        for (slot, ch) in tray
            .szTip
            .iter_mut()
            .zip("Doroware · Click for controls".encode_utf16())
        {
            *slot = ch;
        }
        Shell_NotifyIconW(NIM_ADD, &tray);
        let result = play(hwnd);
        Shell_NotifyIconW(NIM_DELETE, &tray);
        DestroyWindow(hwnd);
        result
    }
}

fn main() {
    if let Err(error) = run() {
        let text: Vec<_> = format!("Doroware couldn't start: {error}\0")
            .encode_utf16()
            .collect();
        unsafe { MessageBoxW(ptr::null_mut(), text.as_ptr(), w!("Doroware"), MB_ICONERROR) };
    }
}
