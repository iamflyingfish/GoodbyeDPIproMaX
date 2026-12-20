#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

pub type HWND = *mut core::ffi::c_void;
pub type HINSTANCE = *mut core::ffi::c_void;
pub type HDC = *mut core::ffi::c_void;
pub type HFONT = *mut core::ffi::c_void;
pub type HGDIOBJ = *mut core::ffi::c_void;
pub type HCURSOR = *mut core::ffi::c_void;
pub type HICON = *mut core::ffi::c_void;
pub type HBRUSH = *mut core::ffi::c_void;
pub type HKEY = *mut core::ffi::c_void;
pub type LRESULT = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type HRESULT = i32;
pub type BOOL = i32;

pub const WS_POPUP: u32 = 0x80000000;
pub const WS_VISIBLE: u32 = 0x10000000;
pub const WS_EX_APPWINDOW: u32 = 0x00040000;
pub const WS_EX_LAYERED: u32 = 0x00080000;
pub const GWL_EXSTYLE: i32 = -20;
pub const LWA_ALPHA: u32 = 0x02;
pub const CS_DROPSHADOW: u32 = 0x00020000;
pub const CS_HREDRAW: u32 = 0x0002;
pub const CS_VREDRAW: u32 = 0x0001;

pub const WM_DESTROY: u32 = 0x0002;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_MOUSELEAVE: u32 = 0x02A3;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_DPICHANGED: u32 = 0x02E0;
pub const WM_APP: u32 = 0x8000;

pub const VK_TAB: usize = 0x09;
pub const VK_RETURN: usize = 0x0D;
pub const VK_ESCAPE: usize = 0x1B;
pub const VK_SPACE: usize = 0x20;
pub const VK_SHIFT: i32 = 0x10;

pub const SW_SHOW: i32 = 5;
pub const SM_CXSCREEN: i32 = 0;
pub const SM_CYSCREEN: i32 = 1;
pub const IDC_ARROW: usize = 32512;
pub const IDC_HAND: usize = 32649;
pub const IMAGE_ICON: u32 = 1;
pub const DI_NORMAL: u32 = 0x0003;
pub const LOGPIXELSX: i32 = 88;

pub const DT_LEFT: u32 = 0x00000000;
pub const DT_CENTER: u32 = 0x00000001;
pub const DT_RIGHT: u32 = 0x00000002;
pub const DT_VCENTER: u32 = 0x00000004;
pub const DT_WORDBREAK: u32 = 0x00000010;
pub const DT_SINGLELINE: u32 = 0x00000020;
pub const DT_PATH_ELLIPSIS: u32 = 0x00004000;
pub const DT_END_ELLIPSIS: u32 = 0x00008000;
pub const TRANSPARENT: i32 = 1;

pub const HKEY_CURRENT_USER: HKEY = 0x80000001usize as HKEY;
pub const HKEY_LOCAL_MACHINE: HKEY = 0x80000002usize as HKEY;
pub const KEY_READ: u32 = 0x20019;
pub const KEY_WRITE: u32 = 0x20006;
pub const REG_SZ: u32 = 1;
pub const REG_DWORD: u32 = 4;

pub const MOVEFILE_DELAY_UNTIL_REBOOT: u32 = 4;
pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const MB_OK: u32 = 0x00000000;
pub const MB_ICONWARNING: u32 = 0x00000030;
pub const MB_ICONERROR: u32 = 0x00000010;

pub const TBPF_NOPROGRESS: u32 = 0x00;
pub const TBPF_NORMAL: u32 = 0x02;
pub const TBPF_ERROR: u32 = 0x04;

pub const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWA_BORDER_COLOR: u32 = 34;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RECT {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { left: x, top: y, right: x + w, bottom: y + h }
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
    pub fn width(&self) -> i32 { self.right - self.left }
    pub fn height(&self) -> i32 { self.bottom - self.top }
    pub fn scaled(&self, dpi: u32) -> Self {
        let sx = |v: i32| ((v * dpi as i32) + 48) / 96;
        RECT::new(sx(self.left), sx(self.top), sx(self.width()), sx(self.height()))
    }
}

pub fn scale_px(v: i32, dpi: u32) -> i32 {
    ((v * dpi as i32) + 48) / 96
}

pub fn lerp_argb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let aa = ((a >> 24) & 0xFF) as f32;
    let ar = ((a >> 16) & 0xFF) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = (a & 0xFF) as f32;
    let ba = ((b >> 24) & 0xFF) as f32;
    let br = ((b >> 16) & 0xFF) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = (b & 0xFF) as f32;
    let oa = (aa + (ba - aa) * t).round().clamp(0.0, 255.0) as u32;
    let or = (ar + (br - ar) * t).round().clamp(0.0, 255.0) as u32;
    let og = (ag + (bg - ag) * t).round().clamp(0.0, 255.0) as u32;
    let ob = (ab + (bb - ab) * t).round().clamp(0.0, 255.0) as u32;
    (oa << 24) | (or << 16) | (og << 8) | ob
}

pub fn lerp_colorref(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ar = (a & 0xFF) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = ((a >> 16) & 0xFF) as f32;
    let br = (b & 0xFF) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = ((b >> 16) & 0xFF) as f32;
    let or = (ar + (br - ar) * t).round().clamp(0.0, 255.0) as u32;
    let og = (ag + (bg - ag) * t).round().clamp(0.0, 255.0) as u32;
    let ob = (ab + (bb - ab) * t).round().clamp(0.0, 255.0) as u32;
    (ob << 16) | (og << 8) | or
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

#[repr(C)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: u32,
    pub style: u32,
    pub lpfnWndProc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HICON,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: u32,
    pub pt: [i32; 2],
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: u32,
    pub dwFlags: u32,
    pub hwndTrack: HWND,
    pub dwHoverTime: u32,
}

#[repr(C)]
pub struct GdiplusStartupInput {
    pub GdiplusVersion: u32,
    pub DebugEventCallback: *const core::ffi::c_void,
    pub SuppressBackgroundThread: BOOL,
    pub SuppressExternalCodecs: BOOL,
}

#[repr(C)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
pub struct BROWSEINFOW {
    pub hwndOwner: HWND,
    pub pidlRoot: *mut core::ffi::c_void,
    pub pszDisplayName: *mut u16,
    pub lpszTitle: *const u16,
    pub ulFlags: u32,
    pub lpfn: *const core::ffi::c_void,
    pub lParam: LPARAM,
    pub iImage: i32,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    pub fn LoadLibraryW(lpLibFileName: *const u16) -> HINSTANCE;
    pub fn GetProcAddress(hModule: HINSTANCE, lpProcName: *const u8) -> *const core::ffi::c_void;
    pub fn MoveFileExW(lpExistingFileName: *const u16, lpNewFileName: *const u16, dwFlags: u32) -> BOOL;
    pub fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> BOOL;
    pub fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    pub fn CreateMutexW(lpMutexAttributes: *const core::ffi::c_void, bInitialOwner: BOOL, lpName: *const u16) -> *mut core::ffi::c_void;
    pub fn CloseHandle(hObject: *mut core::ffi::c_void) -> BOOL;
    pub fn GetLastError() -> u32;
    pub fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> *mut core::ffi::c_void;
    pub fn GlobalLock(hMem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    pub fn GlobalUnlock(hMem: *mut core::ffi::c_void) -> BOOL;
    pub fn GlobalFree(hMem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        dwExStyle: u32, lpClassName: *const u16, lpWindowName: *const u16, dwStyle: u32,
        X: i32, Y: i32, nWidth: i32, nHeight: i32, hWndParent: HWND, hMenu: *mut core::ffi::c_void,
        hInstance: HINSTANCE, lpParam: *mut core::ffi::c_void,
    ) -> HWND;
    pub fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    pub fn UpdateWindow(hWnd: HWND) -> BOOL;
    pub fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: u32, wMsgFilterMax: u32) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(nExitCode: i32);
    pub fn DefWindowProcW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn PostMessageW(hWnd: HWND, Msg: u32, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn GetSystemMetrics(nIndex: i32) -> i32;
    pub fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    pub fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    pub fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const u16) -> HICON;
    pub fn LoadImageW(hInst: HINSTANCE, name: *const u16, kind: u32, cx: i32, cy: i32, fuLoad: u32) -> HICON;
    pub fn DrawIconEx(
        hdc: HDC, xLeft: i32, yTop: i32, hIcon: HICON, cxWidth: i32, cyWidth: i32,
        istepIfAniCur: u32, hbrFlickerFreeDraw: HBRUSH, diFlags: u32,
    ) -> BOOL;
    pub fn DestroyIcon(hIcon: HICON) -> BOOL;
    pub fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn SetWindowPos(hWnd: HWND, hWndInsertAfter: HWND, X: i32, Y: i32, cx: i32, cy: i32, uFlags: u32) -> BOOL;
    pub fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn SetCapture(hWnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn DestroyWindow(hWnd: HWND) -> BOOL;
    pub fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: u32, lpTimerFunc: *const core::ffi::c_void) -> usize;
    pub fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    pub fn DrawTextW(hdc: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: u32) -> i32;
    pub fn GetDC(hWnd: HWND) -> HDC;
    pub fn ReleaseDC(hWnd: HWND, hdc: HDC) -> i32;
    pub fn GetKeyState(nVirtKey: i32) -> i16;
    pub fn RegisterWindowMessageW(lpString: *const u16) -> u32;
    pub fn SetLayeredWindowAttributes(hwnd: HWND, crKey: u32, bAlpha: u8, dwFlags: u32) -> BOOL;
    pub fn GetWindowLongW(hwnd: HWND, nIndex: i32) -> i32;
    pub fn SetWindowLongW(hwnd: HWND, nIndex: i32, dwNewLong: i32) -> i32;
    pub fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    pub fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    pub fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
    pub fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(uFormat: u32, hMem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    pub fn CloseClipboard() -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HGDIOBJ;
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn BitBlt(hdc: HDC, x: i32, y: i32, cx: i32, cy: i32, hdcSrc: HDC, x1: i32, y1: i32, rop: u32) -> BOOL;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetTextColor(hdc: HDC, color: u32) -> u32;
    pub fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
    pub fn CreateFontW(
        cHeight: i32, cWidth: i32, cEscapement: i32, cOrientation: i32, cWeight: i32,
        bItalic: u32, bUnderline: u32, bStrikeOut: u32, iCharSet: u32, iOutPrecision: u32,
        iClipPrecision: u32, iQuality: u32, iPitchAndFamily: u32, pszFaceName: *const u16,
    ) -> HFONT;
}

pub struct GdipApi {
    pub startup: unsafe extern "system" fn(*mut usize, *const GdiplusStartupInput, *mut core::ffi::c_void) -> i32,
    pub shutdown: unsafe extern "system" fn(usize),
    pub create_from_hdc: unsafe extern "system" fn(HDC, *mut *mut core::ffi::c_void) -> i32,
    pub delete_graphics: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32,
    pub set_smoothing: unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> i32,
    pub create_solid_fill: unsafe extern "system" fn(u32, *mut *mut core::ffi::c_void) -> i32,
    pub delete_brush: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32,
    pub create_pen1: unsafe extern "system" fn(u32, f32, i32, *mut *mut core::ffi::c_void) -> i32,
    pub delete_pen: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32,
    pub set_pen_start_cap: unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> i32,
    pub set_pen_end_cap: unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> i32,
    pub set_pen_dash_style: unsafe extern "system" fn(*mut core::ffi::c_void, i32) -> i32,
    pub fill_rect_i: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, i32, i32, i32, i32) -> i32,
    pub draw_rect_i: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, i32, i32, i32, i32) -> i32,
    pub draw_line_i: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, i32, i32, i32, i32) -> i32,
    pub create_path: unsafe extern "system" fn(i32, *mut *mut core::ffi::c_void) -> i32,
    pub delete_path: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32,
    pub add_path_arc_i: unsafe extern "system" fn(*mut core::ffi::c_void, i32, i32, i32, i32, f32, f32) -> i32,
    pub close_path_figure: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32,
    pub fill_path: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, *mut core::ffi::c_void) -> i32,
    pub draw_path: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, *mut core::ffi::c_void) -> i32,
}

static GDIP_API: std::sync::OnceLock<GdipApi> = std::sync::OnceLock::new();
unsafe impl Sync for GdipApi {}
unsafe impl Send for GdipApi {}

pub unsafe fn gdip() -> &'static GdipApi {
    GDIP_API.get_or_init(|| {
        let w_dll = to_wide("gdiplus.dll");
        let h = LoadLibraryW(w_dll.as_ptr());
        macro_rules! load_fn {
            ($name:literal) => {
                core::mem::transmute(GetProcAddress(h, concat!($name, "\0").as_ptr()))
            };
        }
        GdipApi {
            startup: load_fn!("GdiplusStartup"),
            shutdown: load_fn!("GdiplusShutdown"),
            create_from_hdc: load_fn!("GdipCreateFromHDC"),
            delete_graphics: load_fn!("GdipDeleteGraphics"),
            set_smoothing: load_fn!("GdipSetSmoothingMode"),
            create_solid_fill: load_fn!("GdipCreateSolidFill"),
            delete_brush: load_fn!("GdipDeleteBrush"),
            create_pen1: load_fn!("GdipCreatePen1"),
            delete_pen: load_fn!("GdipDeletePen"),
            set_pen_start_cap: load_fn!("GdipSetPenStartCap"),
            set_pen_end_cap: load_fn!("GdipSetPenEndCap"),
            set_pen_dash_style: load_fn!("GdipSetPenDashStyle"),
            fill_rect_i: load_fn!("GdipFillRectangleI"),
            draw_rect_i: load_fn!("GdipDrawRectangleI"),
            draw_line_i: load_fn!("GdipDrawLineI"),
            create_path: load_fn!("GdipCreatePath"),
            delete_path: load_fn!("GdipDeletePath"),
            add_path_arc_i: load_fn!("GdipAddPathArcI"),
            close_path_figure: load_fn!("GdipClosePathFigure"),
            fill_path: load_fn!("GdipFillPath"),
            draw_path: load_fn!("GdipDrawPath"),
        }
    })
}

pub unsafe fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut core::ffi::c_void) -> i32 { (gdip().startup)(token, input, output) }
pub unsafe fn GdiplusShutdown(token: usize) { (gdip().shutdown)(token) }
pub unsafe fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut core::ffi::c_void) -> i32 { (gdip().create_from_hdc)(hdc, graphics) }
pub unsafe fn GdipDeleteGraphics(graphics: *mut core::ffi::c_void) -> i32 { (gdip().delete_graphics)(graphics) }
pub unsafe fn GdipSetSmoothingMode(graphics: *mut core::ffi::c_void, smoothingMode: i32) -> i32 { (gdip().set_smoothing)(graphics, smoothingMode) }
pub unsafe fn GdipCreateSolidFill(color: u32, brush: *mut *mut core::ffi::c_void) -> i32 { (gdip().create_solid_fill)(color, brush) }
pub unsafe fn GdipDeleteBrush(brush: *mut core::ffi::c_void) -> i32 { (gdip().delete_brush)(brush) }
pub unsafe fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut core::ffi::c_void) -> i32 { (gdip().create_pen1)(color, width, unit, pen) }
pub unsafe fn GdipDeletePen(pen: *mut core::ffi::c_void) -> i32 { (gdip().delete_pen)(pen) }
pub unsafe fn GdipSetPenStartCap(pen: *mut core::ffi::c_void, startCap: i32) -> i32 { (gdip().set_pen_start_cap)(pen, startCap) }
pub unsafe fn GdipSetPenEndCap(pen: *mut core::ffi::c_void, endCap: i32) -> i32 { (gdip().set_pen_end_cap)(pen, endCap) }
pub unsafe fn GdipSetPenDashStyle(pen: *mut core::ffi::c_void, style: i32) -> i32 { (gdip().set_pen_dash_style)(pen, style) }
pub unsafe fn GdipFillRectangleI(graphics: *mut core::ffi::c_void, brush: *mut core::ffi::c_void, x: i32, y: i32, width: i32, height: i32) -> i32 { (gdip().fill_rect_i)(graphics, brush, x, y, width, height) }
pub unsafe fn GdipDrawRectangleI(graphics: *mut core::ffi::c_void, pen: *mut core::ffi::c_void, x: i32, y: i32, width: i32, height: i32) -> i32 { (gdip().draw_rect_i)(graphics, pen, x, y, width, height) }
pub unsafe fn GdipDrawLineI(graphics: *mut core::ffi::c_void, pen: *mut core::ffi::c_void, x1: i32, y1: i32, x2: i32, y2: i32) -> i32 { (gdip().draw_line_i)(graphics, pen, x1, y1, x2, y2) }
pub unsafe fn GdipCreatePath(brushMode: i32, path: *mut *mut core::ffi::c_void) -> i32 { (gdip().create_path)(brushMode, path) }
pub unsafe fn GdipDeletePath(path: *mut core::ffi::c_void) -> i32 { (gdip().delete_path)(path) }
pub unsafe fn GdipAddPathArcI(path: *mut core::ffi::c_void, x: i32, y: i32, width: i32, height: i32, startAngle: f32, sweepAngle: f32) -> i32 { (gdip().add_path_arc_i)(path, x, y, width, height, startAngle, sweepAngle) }
pub unsafe fn GdipClosePathFigure(path: *mut core::ffi::c_void) -> i32 { (gdip().close_path_figure)(path) }
pub unsafe fn GdipFillPath(graphics: *mut core::ffi::c_void, brush: *mut core::ffi::c_void, path: *mut core::ffi::c_void) -> i32 { (gdip().fill_path)(graphics, brush, path) }
pub unsafe fn GdipDrawPath(graphics: *mut core::ffi::c_void, pen: *mut core::ffi::c_void, path: *mut core::ffi::c_void) -> i32 { (gdip().draw_path)(graphics, pen, path) }

pub unsafe fn DwmSetWindowAttribute(hwnd: HWND, dwAttribute: u32, pvAttribute: *const core::ffi::c_void, cbAttribute: u32) -> HRESULT {
    let w_dll = to_wide("dwmapi.dll");
    let h = LoadLibraryW(w_dll.as_ptr());
    if h.is_null() { return -1; }
    let p = GetProcAddress(h, b"DwmSetWindowAttribute\0".as_ptr());
    if p.is_null() { return -1; }
    let func: unsafe extern "system" fn(HWND, u32, *const core::ffi::c_void, u32) -> HRESULT = core::mem::transmute(p);
    func(hwnd, dwAttribute, pvAttribute, cbAttribute)
}

pub unsafe fn apply_dwm_frame_style(hwnd: HWND, is_dark: bool, border_colorref: u32) {
    let dark: i32 = if is_dark { 1 } else { 0 };
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as *const _, 4);
    let round: i32 = 2; // DWMWCP_ROUND
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as *const _, 4);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border_colorref as *const u32 as *const _, 4);
}

pub unsafe fn get_system_dpi() -> u32 {
    let w_dll = to_wide("user32.dll");
    let h = LoadLibraryW(w_dll.as_ptr());
    if !h.is_null() {
        let p = GetProcAddress(h, b"GetDpiForSystem\0".as_ptr());
        if !p.is_null() {
            let f: unsafe extern "system" fn() -> u32 = core::mem::transmute(p);
            let d = f();
            if d >= 96 { return d; }
        }
    }
    let hdc = GetDC(null_mut());
    if !hdc.is_null() {
        let d = GetDeviceCaps(hdc, LOGPIXELSX);
        ReleaseDC(null_mut(), hdc);
        if d >= 96 { return d as u32; }
    }
    96
}

pub unsafe fn get_window_dpi(hwnd: HWND) -> u32 {
    if !hwnd.is_null() {
        let w_dll = to_wide("user32.dll");
        let h = LoadLibraryW(w_dll.as_ptr());
        if !h.is_null() {
            let p = GetProcAddress(h, b"GetDpiForWindow\0".as_ptr());
            if !p.is_null() {
                let f: unsafe extern "system" fn(HWND) -> u32 = core::mem::transmute(p);
                let d = f(hwnd);
                if d >= 96 { return d; }
            }
        }
    }
    get_system_dpi()
}

pub fn get_local_date_yyyymmdd() -> String {
    unsafe {
        let mut st: SYSTEMTIME = core::mem::zeroed();
        GetLocalTime(&mut st);
        format!("{:04}{:02}{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

pub fn get_local_timestamp() -> String {
    unsafe {
        let mut st: SYSTEMTIME = core::mem::zeroed();
        GetLocalTime(&mut st);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    }
}

pub fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    let wide = to_wide(text);
    let byte_len = wide.len() * 2;
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            return false;
        }
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            GlobalFree(hmem);
            CloseClipboard();
            return false;
        }
        core::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(hmem);
        let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
        if !ok {
            GlobalFree(hmem);
        }
        CloseClipboard();
        ok
    }
}

pub fn get_free_disk_bytes(target_path: &str) -> Option<u64> {
    let mut cur = std::path::PathBuf::from(target_path);
    while !cur.exists() {
        if let Some(p) = cur.parent() {
            cur = p.to_path_buf();
        } else {
            break;
        }
    }
    let w_dir = to_wide(&cur.to_string_lossy());
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    unsafe {
        if GetDiskFreeSpaceExW(w_dir.as_ptr(), &mut free_avail, &mut total, &mut total_free) != 0 {
            return Some(free_avail);
        }
    }
    None
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegCreateKeyExW(
        hKey: HKEY, lpSubKey: *const u16, Reserved: u32, lpClass: *const u16,
        dwOptions: u32, samDesired: u32, lpSecurityAttributes: *const core::ffi::c_void,
        phkResult: *mut HKEY, lpdwDisposition: *mut u32,
    ) -> i32;
    pub fn RegOpenKeyExW(hKey: HKEY, lpSubKey: *const u16, ulOptions: u32, samDesired: u32, phkResult: *mut HKEY) -> i32;
    pub fn RegQueryValueExW(
        hKey: HKEY, lpValueName: *const u16, lpReserved: *mut u32,
        lpType: *mut u32, lpData: *mut u8, lpcbData: *mut u32,
    ) -> i32;
    pub fn RegSetValueExW(hKey: HKEY, lpValueName: *const u16, Reserved: u32, dwType: u32, lpData: *const u8, cbData: u32) -> i32;
    pub fn RegDeleteValueW(hKey: HKEY, lpValueName: *const u16) -> i32;
    pub fn RegDeleteTreeW(hKey: HKEY, lpSubKey: *const u16) -> i32;
    pub fn RegCloseKey(hKey: HKEY) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    pub fn SHBrowseForFolderW(lpbi: *mut BROWSEINFOW) -> *mut core::ffi::c_void;
    pub fn SHGetPathFromIDListW(pidl: *const core::ffi::c_void, pszPath: *mut u16) -> BOOL;
    pub fn ShellExecuteW(
        hwnd: HWND, lpOperation: *const u16, lpFile: *const u16, lpParameters: *const u16,
        lpDirectory: *const u16, nShowCmd: i32,
    ) -> HINSTANCE;
    pub fn IsUserAnAdmin() -> BOOL;
    pub fn SHCreateItemFromParsingName(
        pszPath: *const u16,
        pbc: *mut core::ffi::c_void,
        riid: *const GUID,
        ppv: *mut *mut core::ffi::c_void,
    ) -> HRESULT;
}

#[link(name = "ole32")]
extern "system" {
    pub fn CoInitializeEx(pvReserved: *mut core::ffi::c_void, dwCoInit: u32) -> HRESULT;
    pub fn CoUninitialize();
    pub fn CoCreateInstance(
        rclsid: *const GUID, pUnkOuter: *mut core::ffi::c_void, dwClsContext: u32,
        riid: *const GUID, ppv: *mut *mut core::ffi::c_void,
    ) -> HRESULT;
    pub fn CoTaskMemFree(pv: *mut core::ffi::c_void);
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn reg_get_sz(root: HKEY, subkey: &str, name: &str) -> Option<String> {
    unsafe {
        let w_sub = to_wide(subkey);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(root, w_sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let w_name = to_wide(name);
        let mut val_type: u32 = 0;
        let mut cb: u32 = 0;
        let q1 = RegQueryValueExW(hkey, w_name.as_ptr(), null_mut(), &mut val_type, null_mut(), &mut cb);
        if q1 != 0 || cb < 2 || (val_type != REG_SZ && val_type != 2) {
            RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u16; (cb as usize + 1) / 2];
        let q2 = RegQueryValueExW(hkey, w_name.as_ptr(), null_mut(), &mut val_type, buf.as_mut_ptr() as *mut u8, &mut cb);
        RegCloseKey(hkey);
        if q2 != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

pub fn reg_get_dword(root: HKEY, subkey: &str, name: &str) -> Option<u32> {
    unsafe {
        let w_sub = to_wide(subkey);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(root, w_sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let w_name = to_wide(name);
        let mut val_type: u32 = 0;
        let mut val: u32 = 0;
        let mut cb: u32 = 4;
        let q = RegQueryValueExW(hkey, w_name.as_ptr(), null_mut(), &mut val_type, &mut val as *mut u32 as *mut u8, &mut cb);
        RegCloseKey(hkey);
        if q == 0 && val_type == REG_DWORD { Some(val) } else { None }
    }
}

pub fn is_system_dark_theme() -> bool {
    match reg_get_dword(
        HKEY_CURRENT_USER,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    ) {
        Some(0) => true,
        Some(_) => false,
        None => true,
    }
}

pub unsafe fn create_rounded_path(r: RECT, radius: i32) -> *mut core::ffi::c_void {
    let mut path: *mut core::ffi::c_void = null_mut();
    GdipCreatePath(0, &mut path);
    let d = (radius * 2).min(r.width()).min(r.height()).max(2);
    GdipAddPathArcI(path, r.left, r.top, d, d, 180.0, 90.0);
    GdipAddPathArcI(path, r.right - d, r.top, d, d, 270.0, 90.0);
    GdipAddPathArcI(path, r.right - d, r.bottom - d, d, d, 0.0, 90.0);
    GdipAddPathArcI(path, r.left, r.bottom - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    path
}

pub unsafe fn fill_round_rect(g: *mut core::ffi::c_void, r: RECT, radius: i32, argb: u32) {
    let path = create_rounded_path(r, radius);
    let mut brush: *mut core::ffi::c_void = null_mut();
    GdipCreateSolidFill(argb, &mut brush);
    GdipFillPath(g, brush, path);
    GdipDeleteBrush(brush);
    GdipDeletePath(path);
}

pub unsafe fn draw_round_rect(g: *mut core::ffi::c_void, r: RECT, radius: i32, argb: u32, width: f32) {
    let path = create_rounded_path(r, radius);
    let mut pen: *mut core::ffi::c_void = null_mut();
    GdipCreatePen1(argb, width, 2, &mut pen);
    GdipDrawPath(g, pen, path);
    GdipDeletePen(pen);
    GdipDeletePath(path);
}

#[repr(C)]
struct IUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut core::ffi::c_void, *const GUID, *mut *mut core::ffi::c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32,
    release: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32,
}

pub unsafe fn create_shortcut(lnk_path: &str, target: &str, work_dir: &str, desc: &str, icon: &str) -> bool {
    create_shortcut_with_args(lnk_path, target, "", work_dir, desc, icon)
}

pub unsafe fn create_shortcut_with_args(lnk_path: &str, target: &str, args: &str, work_dir: &str, desc: &str, icon: &str) -> bool {
    const CLSID_SHELL_LINK: GUID = GUID { data1: 0x00021401, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    const IID_ISHELLLINKW: GUID = GUID { data1: 0x000214F9, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    const IID_IPERSISTFILE: GUID = GUID { data1: 0x0000010B, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };

    #[repr(C)]
    struct IShellLinkWVtbl {
        base: IUnknownVtbl,
        get_path: *const core::ffi::c_void,
        get_id_list: *const core::ffi::c_void,
        set_id_list: *const core::ffi::c_void,
        get_description: *const core::ffi::c_void,
        set_description: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16) -> HRESULT,
        get_working_directory: *const core::ffi::c_void,
        set_working_directory: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16) -> HRESULT,
        get_arguments: *const core::ffi::c_void,
        set_arguments: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16) -> HRESULT,
        get_hotkey: *const core::ffi::c_void,
        set_hotkey: *const core::ffi::c_void,
        get_show_cmd: *const core::ffi::c_void,
        set_show_cmd: *const core::ffi::c_void,
        get_icon_location: *const core::ffi::c_void,
        set_icon_location: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16, i32) -> HRESULT,
        set_relative_path: *const core::ffi::c_void,
        resolve: *const core::ffi::c_void,
        set_path: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16) -> HRESULT,
    }

    #[repr(C)]
    struct IPersistFileVtbl {
        base: IUnknownVtbl,
        get_class_id: *const core::ffi::c_void,
        is_dirty: *const core::ffi::c_void,
        load: *const core::ffi::c_void,
        save: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16, BOOL) -> HRESULT,
    }

    let hr_init = CoInitializeEx(null_mut(), 2);
    let mut sl_ptr: *mut core::ffi::c_void = null_mut();
    let hr = CoCreateInstance(&CLSID_SHELL_LINK, null_mut(), 1, &IID_ISHELLLINKW, &mut sl_ptr);
    if hr < 0 || sl_ptr.is_null() {
        if hr_init >= 0 { CoUninitialize(); }
        return false;
    }

    let vtbl = &*(*(sl_ptr as *mut *mut IShellLinkWVtbl));
    let w_target = to_wide(target);
    let w_dir = to_wide(work_dir);
    let w_desc = to_wide(desc);
    let w_icon = to_wide(icon);
    let w_lnk = to_wide(lnk_path);

    (vtbl.set_path)(sl_ptr, w_target.as_ptr());
    if !args.is_empty() {
        let w_args = to_wide(args);
        (vtbl.set_arguments)(sl_ptr, w_args.as_ptr());
    }
    (vtbl.set_working_directory)(sl_ptr, w_dir.as_ptr());
    (vtbl.set_description)(sl_ptr, w_desc.as_ptr());
    (vtbl.set_icon_location)(sl_ptr, w_icon.as_ptr(), 0);

    let mut pf_ptr: *mut core::ffi::c_void = null_mut();
    let hr_qi = (vtbl.base.query_interface)(sl_ptr, &IID_IPERSISTFILE, &mut pf_ptr);
    let mut ok = false;
    if hr_qi >= 0 && !pf_ptr.is_null() {
        let pf_vtbl = &*(*(pf_ptr as *mut *mut IPersistFileVtbl));
        ok = (pf_vtbl.save)(pf_ptr, w_lnk.as_ptr(), 1) >= 0;
        (pf_vtbl.base.release)(pf_ptr);
    }
    (vtbl.base.release)(sl_ptr);
    if hr_init >= 0 { CoUninitialize(); }
    ok
}

pub struct TaskbarProgress {
    ptr: *mut core::ffi::c_void,
}

impl TaskbarProgress {
    pub unsafe fn new() -> Self {
        const CLSID_TASKBAR_LIST: GUID = GUID {
            data1: 0x56FDF344,
            data2: 0xFD6D,
            data3: 0x11d0,
            data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
        };
        const IID_ITASKBAR_LIST3: GUID = GUID {
            data1: 0xEA1AFB91,
            data2: 0x9E28,
            data3: 0x4B86,
            data4: [0x90, 0xE9, 0x9E, 0x9F, 0x8A, 0x5E, 0xEF, 0xAF],
        };
        #[repr(C)]
        struct ITaskbarList3Vtbl {
            base: IUnknownVtbl,
            hr_init: unsafe extern "system" fn(*mut core::ffi::c_void) -> HRESULT,
            add_tab: *const core::ffi::c_void,
            delete_tab: *const core::ffi::c_void,
            activate_tab: *const core::ffi::c_void,
            set_active_alt: *const core::ffi::c_void,
            mark_fullscreen: *const core::ffi::c_void,
            set_progress_value: unsafe extern "system" fn(*mut core::ffi::c_void, HWND, u64, u64) -> HRESULT,
            set_progress_state: unsafe extern "system" fn(*mut core::ffi::c_void, HWND, u32) -> HRESULT,
        }

        let _ = CoInitializeEx(null_mut(), 2);
        let mut ptr: *mut core::ffi::c_void = null_mut();
        if CoCreateInstance(&CLSID_TASKBAR_LIST, null_mut(), 1, &IID_ITASKBAR_LIST3, &mut ptr) >= 0 && !ptr.is_null() {
            let vtbl = &*(*(ptr as *mut *mut ITaskbarList3Vtbl));
            if (vtbl.hr_init)(ptr) >= 0 {
                return Self { ptr };
            }
            (vtbl.base.release)(ptr);
        }
        Self { ptr: null_mut() }
    }

    pub unsafe fn set_state(&self, hwnd: HWND, state: u32) {
        if self.ptr.is_null() || hwnd.is_null() { return; }
        #[repr(C)]
        struct Vtbl {
            base: IUnknownVtbl,
            hr_init: *const core::ffi::c_void,
            a: *const core::ffi::c_void,
            b: *const core::ffi::c_void,
            c: *const core::ffi::c_void,
            d: *const core::ffi::c_void,
            e: *const core::ffi::c_void,
            set_val: *const core::ffi::c_void,
            set_state: unsafe extern "system" fn(*mut core::ffi::c_void, HWND, u32) -> HRESULT,
        }
        let vtbl = &*(*(self.ptr as *mut *mut Vtbl));
        let _ = (vtbl.set_state)(self.ptr, hwnd, state);
    }

    pub unsafe fn set_value(&self, hwnd: HWND, completed: u64, total: u64) {
        if self.ptr.is_null() || hwnd.is_null() { return; }
        #[repr(C)]
        struct Vtbl {
            base: IUnknownVtbl,
            hr_init: *const core::ffi::c_void,
            a: *const core::ffi::c_void,
            b: *const core::ffi::c_void,
            c: *const core::ffi::c_void,
            d: *const core::ffi::c_void,
            e: *const core::ffi::c_void,
            set_val: unsafe extern "system" fn(*mut core::ffi::c_void, HWND, u64, u64) -> HRESULT,
            set_state: *const core::ffi::c_void,
        }
        let vtbl = &*(*(self.ptr as *mut *mut Vtbl));
        let _ = (vtbl.set_val)(self.ptr, hwnd, completed, total);
    }
}

impl Drop for TaskbarProgress {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                let vtbl = &*(*(self.ptr as *mut *mut IUnknownVtbl));
                (vtbl.release)(self.ptr);
            }
            self.ptr = null_mut();
        }
    }
}

pub unsafe fn reg_set_sz(key: HKEY, name: &str, val: &str) {
    let w_name = to_wide(name);
    let w_val = to_wide(val);
    RegSetValueExW(key, w_name.as_ptr(), 0, REG_SZ, w_val.as_ptr() as *const u8, (w_val.len() * 2) as u32);
}

pub unsafe fn reg_set_dword(key: HKEY, name: &str, val: u32) {
    let w_name = to_wide(name);
    RegSetValueExW(key, w_name.as_ptr(), 0, REG_DWORD, &val as *const u32 as *const u8, 4);
}

unsafe fn browse_folder_modern(owner: HWND, initial_dir: Option<&str>) -> Option<Option<String>> {
    const CLSID_FILE_OPEN_DIALOG: GUID = GUID {
        data1: 0xDC1C5A9C,
        data2: 0xE88A,
        data3: 0x4DDE,
        data4: [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
    };
    const IID_IFILE_OPEN_DIALOG: GUID = GUID {
        data1: 0xD57C7288,
        data2: 0xD4AD,
        data3: 0x4768,
        data4: [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
    };
    const IID_ISHELL_ITEM: GUID = GUID {
        data1: 0x43826D1E,
        data2: 0xE718,
        data3: 0x42EE,
        data4: [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE],
    };
    const FOS_PICKFOLDERS: u32 = 0x20;
    const FOS_FORCEFILESYSTEM: u32 = 0x40;
    const SIGDN_FILESYSPATH: u32 = 0x80058000;

    #[repr(C)]
    struct IFileOpenDialogVtbl {
        base: IUnknownVtbl,
        show: unsafe extern "system" fn(*mut core::ffi::c_void, HWND) -> HRESULT,
        set_file_types: *const core::ffi::c_void,
        set_file_type_index: *const core::ffi::c_void,
        get_file_type_index: *const core::ffi::c_void,
        advise: *const core::ffi::c_void,
        unadvise: *const core::ffi::c_void,
        set_options: unsafe extern "system" fn(*mut core::ffi::c_void, u32) -> HRESULT,
        get_options: unsafe extern "system" fn(*mut core::ffi::c_void, *mut u32) -> HRESULT,
        set_default_folder: *const core::ffi::c_void,
        set_folder: unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void) -> HRESULT,
        get_folder: *const core::ffi::c_void,
        get_current_selection: *const core::ffi::c_void,
        set_file_name: *const core::ffi::c_void,
        get_file_name: *const core::ffi::c_void,
        set_title: unsafe extern "system" fn(*mut core::ffi::c_void, *const u16) -> HRESULT,
        set_ok_button_label: *const core::ffi::c_void,
        set_file_name_label: *const core::ffi::c_void,
        get_result: unsafe extern "system" fn(*mut core::ffi::c_void, *mut *mut core::ffi::c_void) -> HRESULT,
    }

    #[repr(C)]
    struct IShellItemVtbl {
        base: IUnknownVtbl,
        bind_to_handler: *const core::ffi::c_void,
        get_parent: *const core::ffi::c_void,
        get_display_name: unsafe extern "system" fn(*mut core::ffi::c_void, u32, *mut *mut u16) -> HRESULT,
    }

    let hr_init = CoInitializeEx(null_mut(), 2);
    let mut dlg: *mut core::ffi::c_void = null_mut();
    if CoCreateInstance(&CLSID_FILE_OPEN_DIALOG, null_mut(), 1, &IID_IFILE_OPEN_DIALOG, &mut dlg) < 0 || dlg.is_null() {
        if hr_init >= 0 { CoUninitialize(); }
        return None;
    }

    let vtbl = &*(*(dlg as *mut *mut IFileOpenDialogVtbl));
    let mut opts: u32 = 0;
    if (vtbl.get_options)(dlg, &mut opts) >= 0 {
        let _ = (vtbl.set_options)(dlg, opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
    }
    let w_title = to_wide("Kurulum klasörünü seçin");
    let _ = (vtbl.set_title)(dlg, w_title.as_ptr());

    if let Some(dir) = initial_dir {
        let mut cur = std::path::PathBuf::from(dir);
        while !cur.exists() {
            if let Some(p) = cur.parent() {
                cur = p.to_path_buf();
            } else {
                break;
            }
        }
        if cur.exists() {
            let w_init = to_wide(&cur.to_string_lossy());
            let mut folder_item: *mut core::ffi::c_void = null_mut();
            if SHCreateItemFromParsingName(w_init.as_ptr(), null_mut(), &IID_ISHELL_ITEM, &mut folder_item) >= 0 && !folder_item.is_null() {
                let _ = (vtbl.set_folder)(dlg, folder_item);
                let fi_vtbl = &*(*(folder_item as *mut *mut IShellItemVtbl));
                (fi_vtbl.base.release)(folder_item);
            }
        }
    }

    let mut result: Option<String> = None;
    if (vtbl.show)(dlg, owner) >= 0 {
        let mut item: *mut core::ffi::c_void = null_mut();
        if (vtbl.get_result)(dlg, &mut item) >= 0 && !item.is_null() {
            let item_vtbl = &*(*(item as *mut *mut IShellItemVtbl));
            let mut psz: *mut u16 = null_mut();
            if (item_vtbl.get_display_name)(item, SIGDN_FILESYSPATH, &mut psz) >= 0 && !psz.is_null() {
                let mut len = 0usize;
                while *psz.add(len) != 0 {
                    len += 1;
                }
                let slice = core::slice::from_raw_parts(psz, len);
                result = Some(String::from_utf16_lossy(slice));
                CoTaskMemFree(psz as *mut core::ffi::c_void);
            }
            (item_vtbl.base.release)(item);
        }
    }

    (vtbl.base.release)(dlg);
    if hr_init >= 0 { CoUninitialize(); }
    Some(result)
}

pub unsafe fn browse_folder(owner: HWND, initial_dir: Option<&str>) -> Option<String> {
    if let Some(res) = browse_folder_modern(owner, initial_dir) {
        return res;
    }
    let mut buf = vec![0u16; 260];
    let title = to_wide("Kurulum klasörünü seçin:");
    let mut bi = BROWSEINFOW {
        hwndOwner: owner,
        pidlRoot: null_mut(),
        pszDisplayName: buf.as_mut_ptr(),
        lpszTitle: title.as_ptr(),
        ulFlags: 0x0041,
        lpfn: null(),
        lParam: 0,
        iImage: 0,
    };
    let pidl = SHBrowseForFolderW(&mut bi);
    if pidl.is_null() {
        return None;
    }
    let mut path_buf = vec![0u16; 32768];
    let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
    CoTaskMemFree(pidl);
    if ok == 0 {
        return None;
    }
    let len = path_buf.iter().position(|&c| c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&path_buf[..len]))
}
