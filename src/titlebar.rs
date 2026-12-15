use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT, SIZE},
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Copy)]
pub struct Seat {
    window: HWND,
    fraction: f32,
}

// The seated belly rests at row 276. The tips of both feet hang over the edge.
fn seat_height(size: SIZE) -> i32 {
    (size.cy * 276 + 144) / 288
}

// Horizontal limits are for the pet's center, clear of the icon and caption buttons.
fn available_bar(window: HWND, work: RECT, size: SIZE) -> Option<RECT> {
    let mut bounds = RECT::default();
    let mut info = TITLEBARINFO {
        cbSize: size_of::<TITLEBARINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        if IsWindowVisible(window) == 0
            || IsIconic(window) != 0
            || IsZoomed(window) != 0
            || GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION
            || GetWindowLongW(window, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)
                != 0
            || GetWindowRect(window, &mut bounds) == 0
            || bounds.top < work.top + seat_height(size)
            || bounds.top + size.cy - seat_height(size) > work.bottom
            || GetTitleBarInfo(window, &mut info) == 0
        {
            return None;
        }
    }
    let bar = info.rcTitleBar;
    let height = bar.bottom - bar.top;
    let left = bar.left.max(work.left) + size.cx / 2;
    let right = (bar.right - 6 * height).min(work.right) - (size.cx + 1) / 2;
    (height > 0 && left <= right).then_some(RECT {
        left,
        right,
        top: bounds.top,
        bottom: bar.bottom,
    })
}

impl Seat {
    fn point(self, pet: HWND, bar: RECT, size: SIZE) -> Option<POINT> {
        let center = bar.left + ((bar.right - bar.left) as f32 * self.fraction).round() as i32;
        // A visible window may still be behind another application. Probe the
        // actual caption under the seat, allowing Doro herself during a drag.
        for x in [center, center - size.cx / 3, center + size.cx / 3] {
            let y = bar.top + (bar.bottom - bar.top) * 2 / 3;
            let owner = unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) };
            if owner != self.window && owner != pet {
                return None;
            }
        }
        Some(POINT {
            x: center - size.cx / 2,
            y: bar.top - seat_height(size),
        })
    }

    pub fn position(self, pet: HWND, work: RECT, size: SIZE) -> Option<POINT> {
        self.point(pet, available_bar(self.window, work, size)?, size)
    }

    pub fn find(pet: HWND, work: RECT, size: SIZE, drop: Option<POINT>) -> Option<(Self, POINT)> {
        struct Search {
            pet: HWND,
            work: RECT,
            size: SIZE,
            drop: Option<POINT>,
            found: Option<(Seat, POINT)>,
        }
        unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> i32 {
            // EnumWindows calls this synchronously and stops at the first match.
            let search = unsafe { &mut *(data as *mut Search) };
            let Some(bar) = available_bar(window, search.work, search.size) else {
                return 1;
            };
            let mut positions = [0.5, 0.2, 0.8];
            let candidates = if let Some(p) = search.drop {
                let half = search.size.cx / 2;
                let on_bar = (bar.top - 6..=bar.bottom + 6).contains(&p.y);
                let feet = p.y + search.size.cy * 4 / 5;
                if !(bar.left - half..=bar.right + half).contains(&p.x)
                    || (!on_bar && feet.abs_diff(bar.top) > (search.size.cy / 7) as u32)
                {
                    return 1;
                }
                positions[0] = (p.x.clamp(bar.left, bar.right) - bar.left) as f32
                    / (bar.right - bar.left).max(1) as f32;
                &positions[..1]
            } else {
                &positions[..]
            };
            for &fraction in candidates {
                let seat = Seat { window, fraction };
                if let Some(at) = seat.point(search.pet, bar, search.size) {
                    search.found = Some((seat, at));
                    return 0;
                }
            }
            1
        }
        let mut search = Search {
            pet,
            work,
            size,
            drop,
            found: None,
        };
        unsafe { EnumWindows(Some(visit), (&mut search as *mut Search) as LPARAM) };
        search.found
    }
}
