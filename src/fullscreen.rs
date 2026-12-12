#[derive(Default)]
pub struct Fullscreen {
    saved: Option<SavedWindow>,
}

#[derive(Clone, Copy)]
struct SavedWindow {
    style: i32,
    placement: Placement,
}

type Handle = *mut std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Placement {
    length: u32,
    flags: u32,
    show: u32,
    min: Point,
    max: Point,
    normal: Rect,
}

#[repr(C)]
#[derive(Default)]
struct MonitorInfo {
    length: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongW(window: Handle, index: i32) -> i32;
    fn SetWindowLongW(window: Handle, index: i32, value: i32) -> i32;
    fn GetWindowPlacement(window: Handle, placement: *mut Placement) -> i32;
    fn SetWindowPlacement(window: Handle, placement: *const Placement) -> i32;
    fn MonitorFromWindow(window: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn ShowWindow(window: Handle, command: i32) -> i32;
    fn SetWindowPos(
        window: Handle,
        after: Handle,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
}

const STYLE: i32 = -16;
const OVERLAPPED: i32 = 0x00cf_0000;
const FRAME_CHANGED: u32 = 0x0020;
const NO_OWNER_ORDER: u32 = 0x0200;
const NO_MOVE_SIZE_ORDER: u32 = 0x0007;

impl Fullscreen {
    pub fn active(&self) -> bool {
        self.saved.is_some()
    }

    pub fn toggle(&mut self, window: &minifb::Window) -> bool {
        let handle = window.get_window_handle();
        if handle.is_null() {
            return false;
        }
        // minifb owns the HWND and calls this on its UI thread. Win32 structs are repr(C).
        unsafe {
            if let Some(saved) = self.saved {
                if restore(handle, saved) {
                    self.saved = None;
                    return true;
                }
                return false;
            }
            let mut placement = Placement {
                length: std::mem::size_of::<Placement>() as u32,
                ..Placement::default()
            };
            let monitor = MonitorFromWindow(handle, 2);
            let mut info = MonitorInfo {
                length: std::mem::size_of::<MonitorInfo>() as u32,
                ..MonitorInfo::default()
            };
            if monitor.is_null()
                || GetMonitorInfoW(monitor, &mut info) == 0
                || GetWindowPlacement(handle, &mut placement) == 0
            {
                return false;
            }
            let style = GetWindowLongW(handle, STYLE);
            if style == 0 {
                return false;
            }
            let saved = SavedWindow { style, placement };
            if placement.show == 3 {
                ShowWindow(handle, 9); // Restore a maximized window before changing its frame.
            }
            SetWindowLongW(handle, STYLE, style & !OVERLAPPED);
            let r = info.monitor;
            if SetWindowPos(
                handle,
                std::ptr::null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                FRAME_CHANGED | NO_OWNER_ORDER,
            ) == 0
            {
                let _ = restore(handle, saved);
                return false;
            }
            self.saved = Some(saved);
            true
        }
    }
}

unsafe fn restore(window: Handle, saved: SavedWindow) -> bool {
    unsafe {
        SetWindowLongW(window, STYLE, saved.style);
        let placement = SetWindowPlacement(window, &saved.placement) != 0;
        let frame = SetWindowPos(
            window,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            FRAME_CHANGED | NO_OWNER_ORDER | NO_MOVE_SIZE_ORDER,
        ) != 0;
        placement && frame
    }
}
