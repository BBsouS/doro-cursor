use crate::behavior::{DoroController, ScenePose};
use crate::config::{
    effective_ui_lang, is_autostart_enabled, load_config, save_config, set_autostart_enabled,
    to_wide_null, AppConfig, BouncePreset, CharacterPreset, CursorMode, LanguagePref, OutlineStyle,
    PixelStyle, ScalePreset, SpeedPreset, UiLang,
};
use crate::cursor_hide::CursorHider;
use crate::doro_model::{canvas_size_for, Renderer};
use crate::math::Vec2;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, WAIT_FAILED};
use windows_sys::Win32::System::Threading::{
    CreateWaitableTimerExW, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS,
};
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
    MonitorFromWindow, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, RegisterHotKey, UnregisterHotKey, LASTINPUTINFO,
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_LBUTTON,
};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetClassNameW, GetCursorPos, GetDesktopWindow,
    GetForegroundWindow, GetShellWindow, GetWindowLongPtrW, GetWindowRect, IsIconic,
    IsWindowVisible, LoadImageW, MsgWaitForMultipleObjects, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, TrackPopupMenu, TranslateMessage, UpdateLayeredWindow,
    GWLP_USERDATA, HICON, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, MF_CHECKED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PM_REMOVE, QS_ALLINPUT,
    RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_RIGHT_BUTTON_DOWN,
    RI_MOUSE_WHEEL, SW_HIDE,
    SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, ULW_ALPHA, WM_APP,
    WM_COMMAND, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY, WM_INPUT, WM_NULL, WM_QUERYENDSESSION,
    WM_RBUTTONUP, WM_QUIT, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const MOUSE_MOVE_ABSOLUTE_FLAG: u32 = 0x0001;
const WM_TRAY_ICON: u32 = WM_APP + 1;
const HOTKEY_PAUSE_ID: i32 = 1;
const ACTIVE: Duration = Duration::from_nanos(16_666_667);
const IDLE: Duration = Duration::from_millis(48);
const PAUSED: Duration = Duration::from_millis(350);
const FULLSCREEN_POLL_SECS: f32 = 0.35;

const CMD_PAUSE: usize = 1001;

const CMD_SCALE_TINY: usize = 1099;
const CMD_SCALE_MINI: usize = 1100;
const CMD_SCALE_SMALL: usize = 1101;
const CMD_SCALE_NORMAL: usize = 1102;
const CMD_SCALE_REC: usize = 1103;
const CMD_SCALE_LARGE: usize = 1104;
const CMD_SCALE_KING: usize = 1105;
const CMD_SCALE_4K: usize = 1106;

const CMD_SPEED_CHILL: usize = 1201;
const CMD_SPEED_NORMAL: usize = 1202;
const CMD_SPEED_TURBO: usize = 1203;

const CMD_BOUNCE_OFF: usize = 1221;
const CMD_BOUNCE_SUBTLE: usize = 1222;
const CMD_BOUNCE_BOUNCY: usize = 1223;

const CMD_OUTLINE_WHITE: usize = 1251;
const CMD_OUTLINE_INK: usize = 1252;
const CMD_OUTLINE_PINK: usize = 1253;

const CMD_PIXEL_OFF: usize = 1261;
const CMD_PIXEL_SOFT: usize = 1262;
const CMD_PIXEL_RETRO: usize = 1263;

const CMD_TYPING_MOTION: usize = 1271;

const CMD_MOTION_PUNCH: usize = 1281;
const CMD_MOTION_CHEER: usize = 1285;
const CMD_MOTION_ROLL: usize = 1282;
const CMD_MOTION_DRAG: usize = 1286;
const CMD_MOTION_TYPING: usize = 1288;
const CMD_MOTION_DIZZY: usize = 1283;
const CMD_MOTION_SLEEP: usize = 1284;

const CMD_CURSOR_SHOW: usize = 1301;
const CMD_CURSOR_PTR_ONLY: usize = 1302;
const CMD_CURSOR_HIDE_ALL: usize = 1303;

const CMD_AUTO_FULLSCREEN: usize = 1351;
const CMD_AUTOSTART: usize = 1401;

const CMD_LANG_AUTO: usize = 1451;
const CMD_LANG_KO: usize = 1452;
const CMD_LANG_EN: usize = 1453;

const CMD_EXIT: usize = 1999;

struct TrayStrings {
    tooltip: &'static str,
    pause: &'static str,
    scale_menu: &'static str,
    scale_tiny: &'static str,
    scale_mini: &'static str,
    scale_small: &'static str,
    scale_normal: &'static str,
    scale_rec: &'static str,
    scale_large: &'static str,
    scale_king: &'static str,
    scale_4k: &'static str,
    speed_menu: &'static str,
    speed_chill: &'static str,
    speed_normal: &'static str,
    speed_turbo: &'static str,
    bounce_menu: &'static str,
    bounce_off: &'static str,
    bounce_subtle: &'static str,
    bounce_bouncy: &'static str,
    outline_menu: &'static str,
    outline_white: &'static str,
    outline_ink: &'static str,
    outline_pink: &'static str,
    pixel_menu: &'static str,
    pixel_off: &'static str,
    pixel_soft: &'static str,
    pixel_retro: &'static str,
    typing_motion: &'static str,
    motion_menu: &'static str,
    motion_punch: &'static str,
    motion_cheer: &'static str,
    motion_roll: &'static str,
    motion_drag: &'static str,
    motion_typing: &'static str,
    motion_dizzy: &'static str,
    motion_sleep: &'static str,
    cursor_menu: &'static str,
    cursor_show: &'static str,
    cursor_ptr_only: &'static str,
    cursor_hide_all: &'static str,
    auto_fullscreen: &'static str,
    autostart: &'static str,
    lang_menu: &'static str,
    lang_auto: &'static str,
    lang_ko: &'static str,
    lang_en: &'static str,
    exit: &'static str,
}

const TRAY_STRINGS_KO: TrayStrings = TrayStrings {
    tooltip: "DoroCursor v4.2 - 오리지널 도로롱 커서",
    pause: "일시정지 (Ctrl+Alt+Shift+D)",
    scale_menu: "크기",
    scale_tiny: "초소형 미니 (0.50x)",
    scale_mini: "아주 작게 (0.68x)",
    scale_small: "작게 (0.85x)",
    scale_normal: "보통 (1.00x)",
    scale_rec: "원본 추천 (1.16x)",
    scale_large: "크게 (1.40x)",
    scale_king: "왕도로 (1.75x)",
    scale_4k: "초대형 4K (2.20x)",
    speed_menu: "속도",
    speed_chill: "느긋하게",
    speed_normal: "보통",
    speed_turbo: "광속 도로롱",
    bounce_menu: "이동 탄성",
    bounce_off: "끄기 (다리만 종종걸음)",
    bounce_subtle: "담백하게 (기본)",
    bounce_bouncy: "뚱실하게 (찹쌀떡 탄성)",
    outline_menu: "외곽선 스타일",
    outline_white: "흰색 스티커 (기본)",
    outline_ink: "검은 펜선만 (원본 느낌)",
    outline_pink: "연분홍 스티커",
    pixel_menu: "도트 감성",
    pixel_off: "끄기 — 부드러운 피규어 (기본)",
    pixel_soft: "살짝 도트 감성 (고밀도 픽셀)",
    pixel_retro: "클래식 도트 (48px 레트로)",
    typing_motion: "타이핑 모션 (타자 반응)",
    motion_menu: "모션 테스트",
    motion_punch: "콕 찌르기 / 앞발 펀치 (좌클릭)",
    motion_cheer: "깡충 환호 인사 (우클릭)",
    motion_roll: "빙그르르 3D 점프 (휠)",
    motion_drag: "대롱대롱 들기 (드래그)",
    motion_typing: "타닥타닥 타이핑 (키보드)",
    motion_dizzy: "어질어질 쓰러지기",
    motion_sleep: "잠자기",
    cursor_menu: "Windows 커서",
    cursor_show: "기본 커서 함께 표시",
    cursor_ptr_only: "화살표·손가락만 숨김 (텍스트·크기조절 유지)",
    cursor_hide_all: "모든 Windows 커서 숨김",
    auto_fullscreen: "전체 화면 자동 일시정지",
    autostart: "윈도우 시작 시 자동 실행",
    lang_menu: "언어 (Language)",
    lang_auto: "자동 (시스템 언어)",
    lang_ko: "한국어",
    lang_en: "English",
    exit: "종료",
};

const TRAY_STRINGS_EN: TrayStrings = TrayStrings {
    tooltip: "DoroCursor v4.2 - Original Doro Cursor",
    pause: "Pause (Ctrl+Alt+Shift+D)",
    scale_menu: "Size",
    scale_tiny: "Tiny Mini (0.50x)",
    scale_mini: "Mini (0.68x)",
    scale_small: "Small (0.85x)",
    scale_normal: "Normal (1.00x)",
    scale_rec: "Recommended (1.16x)",
    scale_large: "Large (1.40x)",
    scale_king: "Big Doro (1.75x)",
    scale_4k: "Giant 4K (2.20x)",
    speed_menu: "Follow Speed",
    speed_chill: "Relaxed",
    speed_normal: "Normal",
    speed_turbo: "Hyper Doro",
    bounce_menu: "Walk Bounce",
    bounce_off: "Off (Steady Trot)",
    bounce_subtle: "Subtle (Default)",
    bounce_bouncy: "Bouncy (Mochi)",
    outline_menu: "Outline Style",
    outline_white: "White Sticker (Default)",
    outline_ink: "Ink Line Only",
    outline_pink: "Soft Pink Sticker",
    pixel_menu: "Pixel Style",
    pixel_off: "Off — Smooth Figure (Default)",
    pixel_soft: "Soft Pixel (High-Density)",
    pixel_retro: "Classic Pixel (48px Retro)",
    typing_motion: "Typing Motion (Bongo Doro)",
    motion_menu: "Motion Test",
    motion_punch: "Paw Boop (Left-Click)",
    motion_cheer: "Cheer Hop (Right-Click)",
    motion_roll: "360 Spin Jump (Scroll Wheel)",
    motion_drag: "Dangle Swing (Left-Drag)",
    motion_typing: "Bongo Typing (Keyboard)",
    motion_dizzy: "Dizzy Tumble (Shake)",
    motion_sleep: "Curl Up to Sleep",
    cursor_menu: "System Cursor",
    cursor_show: "Show System Cursor",
    cursor_ptr_only: "Hide Arrow/Hand Only (Keep Text/Resize)",
    cursor_hide_all: "Hide All System Cursors",
    auto_fullscreen: "Auto-Pause in Fullscreen",
    autostart: "Launch at Windows Startup",
    lang_menu: "Language (언어)",
    lang_auto: "Auto (System Default)",
    lang_ko: "한국어",
    lang_en: "English",
    exit: "Exit",
};

fn tray_strings(lang: UiLang) -> &'static TrayStrings {
    match lang {
        UiLang::Korean => &TRAY_STRINGS_KO,
        UiLang::English => &TRAY_STRINGS_EN,
    }
}

#[cfg(test)]
impl TrayStrings {
    fn all_menu_labels(&self) -> Vec<&'static str> {
        vec![
            self.pause,
            self.scale_menu,
            self.scale_tiny,
            self.scale_mini,
            self.scale_small,
            self.scale_normal,
            self.scale_rec,
            self.scale_large,
            self.scale_king,
            self.scale_4k,
            self.speed_menu,
            self.speed_chill,
            self.speed_normal,
            self.speed_turbo,
            self.bounce_menu,
            self.bounce_off,
            self.bounce_subtle,
            self.bounce_bouncy,
            self.outline_menu,
            self.outline_white,
            self.outline_ink,
            self.outline_pink,
            self.pixel_menu,
            self.pixel_off,
            self.pixel_soft,
            self.pixel_retro,
            self.typing_motion,
            self.motion_menu,
            self.motion_punch,
            self.motion_cheer,
            self.motion_roll,
            self.motion_drag,
            self.motion_typing,
            self.motion_dizzy,
            self.motion_sleep,
            self.cursor_menu,
            self.cursor_show,
            self.cursor_ptr_only,
            self.cursor_hide_all,
            self.auto_fullscreen,
            self.autostart,
            self.lang_menu,
            self.lang_auto,
            self.lang_ko,
            self.lang_en,
            self.exit,
        ]
    }
}

/// Pure fullscreen coverage classifier (separated for deterministic unit testing).
/// Excludes Windows desktop/shell windows (`Progman`, `WorkerW`, `Shell_TrayWnd`, etc.)
/// and checks whether the foreground window rectangle covers the full monitor bounds.
pub fn is_fullscreen_rect(
    win: (i32, i32, i32, i32),
    mon: (i32, i32, i32, i32),
    class_name: &str,
) -> bool {
    if matches!(
        class_name,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "DoroCursorOverlayClass"
    ) {
        return false;
    }
    let (wl, wt, wr, wb) = win;
    let (ml, mt, mr, mb) = mon;
    if mr <= ml || mb <= mt {
        return false;
    }
    wl <= ml + 1 && wt <= mt + 1 && wr >= mr - 1 && wb >= mb - 1
}

/// Checks whether a real fullscreen application (game / fullscreen video) is currently foreground.
fn detect_fullscreen_app(own_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg == own_hwnd || fg == GetDesktopWindow() || fg == GetShellWindow() {
            return false;
        }
        if IsWindowVisible(fg) == 0 || IsIconic(fg) != 0 {
            return false;
        }

        let mut class_buf = [0u16; 128];
        let clen = GetClassNameW(fg, class_buf.as_mut_ptr(), class_buf.len() as i32);
        // All excluded classes are ASCII. Unknown Unicode names cannot
        // match them. Keep even the periodic foreground check allocation-free.
        let mut name = [0u8; 128];
        for (byte,&ch) in name.iter_mut().zip(&class_buf) {
            *byte = u8::try_from(ch).unwrap_or(0);
        }
        let class_name = std::str::from_utf8(&name[..clen.max(0) as usize]).unwrap_or("");

        let mut win_rect: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut win_rect) == 0 {
            return false;
        }

        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if hmon.is_null() {
            return false;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi) == 0 {
            return false;
        }

        is_fullscreen_rect(
            (win_rect.left, win_rect.top, win_rect.right, win_rect.bottom),
            (
                mi.rcMonitor.left,
                mi.rcMonitor.top,
                mi.rcMonitor.right,
                mi.rcMonitor.bottom,
            ),
            class_name,
        )
    }
}

struct OverlaySurface {
    width: u32,
    height: u32,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    bits_ptr: *mut u8,
    pixmap: Pixmap,
    renderer: Renderer,
}

impl OverlaySurface {
    fn new(width: u32, height: u32) -> Option<Self> {
        let pixmap = Pixmap::new(width, height)?;
        unsafe {
            let mem_dc = CreateCompatibleDC(std::ptr::null_mut());
            if mem_dc.is_null() {
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32), // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: width * height * 4,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [std::mem::zeroed(); 1],
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(mem_dc);
                return None;
            }
            let old_bitmap = SelectObject(mem_dc, bitmap);
            Some(Self {
                width,
                height,
                mem_dc,
                bitmap,
                old_bitmap,
                bits_ptr: bits.cast::<u8>(),
                pixmap,
                renderer: Renderer::new(width),
            })
        }
    }

    /// Swizzles tiny-skia premultiplied RGBA into Win32 premultiplied BGRA in-place.
    fn upload_to_dib(&self) {
        let src = self.pixmap.data();
        let len = src.len();
        unsafe {
            let dst = std::slice::from_raw_parts_mut(self.bits_ptr, len);
            let mut i = 0;
            while i < len {
                dst[i] = src[i + 2];     // B
                dst[i + 1] = src[i + 1]; // G
                dst[i + 2] = src[i];     // R
                dst[i + 3] = src[i + 3]; // A (already premultiplied)
                i += 4;
            }
        }
    }
}

impl Drop for OverlaySurface {
    fn drop(&mut self) {
        unsafe {
            if !self.mem_dc.is_null() && !self.old_bitmap.is_null() {
                SelectObject(self.mem_dc, self.old_bitmap);
                self.old_bitmap = std::ptr::null_mut();
            }
            if !self.bitmap.is_null() {
                let deleted = DeleteObject(self.bitmap);
                debug_assert_ne!(deleted, 0, "GDI DeleteObject failed on DIBSection");
                self.bitmap = std::ptr::null_mut();
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
                self.mem_dc = std::ptr::null_mut();
            }
        }
    }
}

fn query_last_input_tick() -> Option<u32> {
    let mut lii = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if unsafe { GetLastInputInfo(&mut lii) } != 0 {
        Some(lii.dwTime)
    } else {
        None
    }
}

fn split_position(pos: Vec2, anchor: Vec2) -> (POINT, Vec2) {
    let corner = pos.sub(anchor);
    let window = POINT { x: corner.x.round() as i32, y: corner.y.round() as i32 };
    (window, pos.sub(Vec2::new(window.x as f32,window.y as f32)))
}

struct AppState {
    hwnd: HWND,
    config: AppConfig,
    paused: bool,
    fullscreen_paused: bool,
    in_menu: bool,
    autostart: bool,
    cursor_hider: CursorHider,
    controller: DoroController,
    surface: Option<OverlaySurface>,
    last_tick: Instant,
    last_fullscreen_check: Instant,
    last_mouse_activity: Instant,
    last_typing_pulse: Instant,
    last_input_tick: u32,
    last_cursor_pt: POINT,
    interval: Duration,
    rendered_pos: Vec2,
    rendered_scale: f32,
    tray_icon: HICON,
    fallback_icon: HICON,
    tray_added: bool,
    taskbar_created_msg: u32,
    quitting: bool,
    hotkey_registered: bool,
    last_idle_render_bucket: i32,
}

impl AppState {
    fn is_effectively_paused(&self) -> bool {
        self.paused || self.fullscreen_paused
    }

    fn effective_scale(&self) -> f32 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        let dpi_scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        self.config.scale.factor() * dpi_scale
    }

    fn ensure_surface(&mut self, scale: f32) -> bool {
        let target = canvas_size_for(self.config.character, scale);
        let need_new = match &self.surface {
            Some(s) => s.width != target || s.height != target,
            None => true,
        };
        if need_new {
            self.surface = OverlaySurface::new(target, target);
        }
        self.surface.is_some()
    }

    fn sync_visibility_and_cursor(&mut self) {
        let eff_paused = self.is_effectively_paused();
        unsafe {
            if eff_paused {
                self.controller.on_left_button_up();
                self.cursor_hider.suspend();
                ShowWindow(self.hwnd, SW_HIDE);
                self.interval = PAUSED;
            } else {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.cursor_hider.resume();
                self.last_tick = Instant::now();
                self.last_idle_render_bucket = -1;
                self.interval = ACTIVE;
            }
        }
    }

    fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        if self.paused {
            self.controller.on_left_button_up();
        }
        self.sync_visibility_and_cursor();
    }

    /// Anticheat-safe read-only Raw Input mouse event processor (`RIDEV_INPUTSINK`).
    fn on_raw_input(&mut self, lparam: LPARAM) {
        if self.is_effectively_paused() || self.in_menu {
            return;
        }
        unsafe {
            let mut size: u32 = 0;
            let header_sz = std::mem::size_of::<RAWINPUTHEADER>() as u32;
            if GetRawInputData(
                lparam as HRAWINPUT,
                RID_INPUT,
                std::ptr::null_mut(),
                &mut size,
                header_sz,
            ) != 0
                || size == 0
                || (size as usize) > std::mem::size_of::<RAWINPUT>()
            {
                return;
            }
            let mut raw: RAWINPUT = std::mem::zeroed();
            let copied = GetRawInputData(
                lparam as HRAWINPUT,
                RID_INPUT,
                (&mut raw as *mut RAWINPUT).cast(),
                &mut size,
                header_sz,
            );
            if copied == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE {
                return;
            }

            let mouse = raw.data.mouse;
            let btn_flags = mouse.Anonymous.Anonymous.usButtonFlags as u32;
            let btn_data = mouse.Anonymous.Anonymous.usButtonData;

            if mouse.lLastX != 0 || mouse.lLastY != 0 || btn_flags != 0 {
                self.last_mouse_activity = Instant::now();
            }

            let mut triggered = false;
            if (btn_flags & RI_MOUSE_LEFT_BUTTON_DOWN) != 0 {
                let mut pt = POINT { x: 0, y: 0 };
                if GetCursorPos(&mut pt) != 0 {
                    self.controller.on_left_button_down(Vec2::new(pt.x as f32, pt.y as f32));
                    triggered = true;
                }
            }
            if (btn_flags & RI_MOUSE_LEFT_BUTTON_UP) != 0 {
                self.controller.on_left_button_up();
                triggered = true;
            }
            if (btn_flags & RI_MOUSE_RIGHT_BUTTON_DOWN) != 0 {
                self.controller.trigger_right_click();
                triggered = true;
            }
            if (btn_flags & RI_MOUSE_WHEEL) != 0 {
                let delta = btn_data as i16;
                if delta != 0 {
                    self.controller.trigger_wheel(delta);
                    triggered = true;
                }
            }

            if (mouse.usFlags as u32 & MOUSE_MOVE_ABSOLUTE_FLAG) == 0
                && (mouse.lLastX != 0 || mouse.lLastY != 0)
            {
                self.controller.on_raw_mouse_move(mouse.lLastX, mouse.lLastY);
                if self.controller.has_active_reaction() {
                    triggered = true;
                }
            }

            if triggered {
                self.last_idle_render_bucket = -1;
            }
            if triggered || mouse.lLastX != 0 || mouse.lLastY != 0 {
                self.interval = ACTIVE;
            }
        }
    }

    fn on_tick(&mut self) {
        let now = Instant::now();

        // Periodically check for fullscreen games/videos when auto-pause is enabled
        if now.duration_since(self.last_fullscreen_check).as_secs_f32() >= FULLSCREEN_POLL_SECS {
            self.last_fullscreen_check = now;
            let next_fs = if self.config.auto_pause_fullscreen {
                detect_fullscreen_app(self.hwnd)
            } else {
                false
            };
            if next_fs != self.fullscreen_paused {
                self.fullscreen_paused = next_fs;
                self.sync_visibility_and_cursor();
            }
        }

        if self.is_effectively_paused() {
            self.last_tick = now;
            if let Some(tick) = query_last_input_tick() {
                self.last_input_tick = tick;
            }
            self.interval = PAUSED;
            return;
        }

        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;

        // Stuck-button immunity (R4): poll physical VK_LBUTTON ONLY while latched so
        // lost button-up over elevated/UAC windows releases drag cleanly!
        if self.controller.is_left_latched() {
            self.last_mouse_activity = now;
            let down = unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 };
            if !down {
                self.controller.on_left_button_up();
            }
        }

        let mut pt = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut pt) } == 0 {
            self.interval = IDLE;
            return;
        }
        if pt.x != self.last_cursor_pt.x || pt.y != self.last_cursor_pt.y {
            self.last_cursor_pt = pt;
            self.last_mouse_activity = now;
        }

        // Privacy-zero, anticheat-safe typing detection via GetLastInputInfo set-difference:
        // Zero keycode reads, zero keyboard hooks, zero keyboard Raw Input!
        if let Some(tick) = query_last_input_tick() {
            if tick != self.last_input_tick {
                let _tick_gap_ms = tick.wrapping_sub(self.last_input_tick);
                self.last_input_tick = tick;
                if self.config.typing_motion
                    && !self.in_menu
                    && now.duration_since(self.last_mouse_activity) >= Duration::from_millis(95)
                    && now.duration_since(self.last_typing_pulse) >= Duration::from_millis(92)
                {
                    self.last_typing_pulse = now;
                    self.controller.trigger_typing_pulse();
                    self.last_idle_render_bucket = -1;
                    self.interval = ACTIVE;
                }
            }
        }

        let cursor = Vec2::new(pt.x as f32, pt.y as f32);
        let scale = self.effective_scale();
        let hide_cursor = self.cursor_hider.is_actively_hiding();

        let (scene, settled_idle) = self.controller.update_scene(
            self.config.character,
            cursor,
            dt,
            self.config.speed,
            hide_cursor,
            scale,
        );

        let (blink_val, sleep_val, sleep_z_phase) = match scene {
            ScenePose::Single(p) => (p.blink, p.sleep, p.sleep_z_phase),
        };

        let mut pos = self.controller.pos;
        if settled_idle {
            self.interval = if blink_val > 0. { ACTIVE } else { IDLE };
            let bucket = if sleep_val > 0.2 {
                1000 + (sleep_z_phase*24.) as i32
            } else {
                (blink_val*255.).round() as i32
            };
            if self.rendered_scale == scale && pos.sub(self.rendered_pos).length() < 0.25 {
                pos = self.rendered_pos;
                if bucket == self.last_idle_render_bucket { return; }
            }
            self.last_idle_render_bucket = bucket;
        } else {
            self.interval = ACTIVE;
            self.last_idle_render_bucket = -1;
        }

        if !self.ensure_surface(scale) { return; }
        self.rendered_pos = pos;
        self.rendered_scale = scale;
        let surf = self.surface.as_mut().unwrap();
        let anchor = Vec2::new(surf.width as f32*0.5,surf.height as f32*0.74);
        let (dst_pt, subpixel) = split_position(pos,anchor);
        let bounce = self.config.bounce.factor();
        match scene {
            ScenePose::Single(mut pose) => {
                pose.walk_bounce = bounce;
                match self.config.character {
                    CharacterPreset::Doro => {
                        surf.renderer.render(
                            &mut surf.pixmap,
                            subpixel,
                            scale,
                            pose,
                            self.config.outline,
                            self.config.pixel_style,
                        );
                    }
                }
            }
        }
        surf.upload_to_dib();

        let src_pt = POINT { x: 0, y: 0 };
        let sz = SIZE {
            cx: surf.width as i32,
            cy: surf.height as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                std::ptr::null_mut(),
                &dst_pt,
                &sz,
                surf.mem_dc,
                &src_pt,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }

    fn show_tray_menu(&mut self) {
        self.in_menu = true;
        self.controller.on_left_button_up();
        let tr = tray_strings(effective_ui_lang(self.config.language));
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                self.in_menu = false;
                return;
            }

            let pause_flags = MF_STRING | check_flag(self.paused);
            append_item(menu, pause_flags, CMD_PAUSE, tr.pause);

            // Size submenu (8 presets)
            let scale_menu = CreatePopupMenu();
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::Tiny),
                CMD_SCALE_TINY,
                tr.scale_tiny,
            );
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::Mini),
                CMD_SCALE_MINI,
                tr.scale_mini,
            );
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::Small),
                CMD_SCALE_SMALL,
                tr.scale_small,
            );
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::Normal),
                CMD_SCALE_NORMAL,
                tr.scale_normal,
            );
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::Recommended),
                CMD_SCALE_REC,
                tr.scale_rec,
            );
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::Large),
                CMD_SCALE_LARGE,
                tr.scale_large,
            );
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::King),
                CMD_SCALE_KING,
                tr.scale_king,
            );
            append_item(
                scale_menu,
                MF_STRING | check_flag(self.config.scale == ScalePreset::Ultra4K),
                CMD_SCALE_4K,
                tr.scale_4k,
            );
            let w_scale = to_wide_null(tr.scale_menu);
            AppendMenuW(menu, MF_POPUP, scale_menu as usize, w_scale.as_ptr());

            // Follow Speed submenu
            let speed_menu = CreatePopupMenu();
            append_item(
                speed_menu,
                MF_STRING | check_flag(self.config.speed == SpeedPreset::Chill),
                CMD_SPEED_CHILL,
                tr.speed_chill,
            );
            append_item(
                speed_menu,
                MF_STRING | check_flag(self.config.speed == SpeedPreset::Normal),
                CMD_SPEED_NORMAL,
                tr.speed_normal,
            );
            append_item(
                speed_menu,
                MF_STRING | check_flag(self.config.speed == SpeedPreset::Turbo),
                CMD_SPEED_TURBO,
                tr.speed_turbo,
            );
            let w_speed = to_wide_null(tr.speed_menu);
            AppendMenuW(menu, MF_POPUP, speed_menu as usize, w_speed.as_ptr());

            // Walk Bounce submenu
            let bounce_menu = CreatePopupMenu();
            append_item(
                bounce_menu,
                MF_STRING | check_flag(self.config.bounce == BouncePreset::Off),
                CMD_BOUNCE_OFF,
                tr.bounce_off,
            );
            append_item(
                bounce_menu,
                MF_STRING | check_flag(self.config.bounce == BouncePreset::Subtle),
                CMD_BOUNCE_SUBTLE,
                tr.bounce_subtle,
            );
            append_item(
                bounce_menu,
                MF_STRING | check_flag(self.config.bounce == BouncePreset::Bouncy),
                CMD_BOUNCE_BOUNCY,
                tr.bounce_bouncy,
            );
            let w_bounce = to_wide_null(tr.bounce_menu);
            AppendMenuW(menu, MF_POPUP, bounce_menu as usize, w_bounce.as_ptr());

            // Outline Style submenu
            let outline_menu = CreatePopupMenu();
            append_item(
                outline_menu,
                MF_STRING | check_flag(self.config.outline == OutlineStyle::WhiteSticker),
                CMD_OUTLINE_WHITE,
                tr.outline_white,
            );
            append_item(
                outline_menu,
                MF_STRING | check_flag(self.config.outline == OutlineStyle::InkOnly),
                CMD_OUTLINE_INK,
                tr.outline_ink,
            );
            append_item(
                outline_menu,
                MF_STRING | check_flag(self.config.outline == OutlineStyle::PinkSticker),
                CMD_OUTLINE_PINK,
                tr.outline_pink,
            );
            let w_outline = to_wide_null(tr.outline_menu);
            AppendMenuW(menu, MF_POPUP, outline_menu as usize, w_outline.as_ptr());

            // Pixel Style submenu (3 tiers)
            let pixel_menu = CreatePopupMenu();
            append_item(
                pixel_menu,
                MF_STRING | check_flag(self.config.pixel_style == PixelStyle::Off),
                CMD_PIXEL_OFF,
                tr.pixel_off,
            );
            append_item(
                pixel_menu,
                MF_STRING | check_flag(self.config.pixel_style == PixelStyle::Soft),
                CMD_PIXEL_SOFT,
                tr.pixel_soft,
            );
            append_item(
                pixel_menu,
                MF_STRING | check_flag(self.config.pixel_style == PixelStyle::Retro),
                CMD_PIXEL_RETRO,
                tr.pixel_retro,
            );
            let w_pixel = to_wide_null(tr.pixel_menu);
            AppendMenuW(menu, MF_POPUP, pixel_menu as usize, w_pixel.as_ptr());

            append_item(
                menu,
                MF_STRING | check_flag(self.config.typing_motion),
                CMD_TYPING_MOTION,
                tr.typing_motion,
            );

            // Motion Test submenu
            let motion_menu = CreatePopupMenu();
            append_item(motion_menu, MF_STRING, CMD_MOTION_PUNCH, tr.motion_punch);
            append_item(motion_menu, MF_STRING, CMD_MOTION_CHEER, tr.motion_cheer);
            append_item(motion_menu, MF_STRING, CMD_MOTION_ROLL, tr.motion_roll);
            append_item(motion_menu, MF_STRING, CMD_MOTION_DRAG, tr.motion_drag);
            append_item(motion_menu, MF_STRING, CMD_MOTION_TYPING, tr.motion_typing);
            append_item(motion_menu, MF_STRING, CMD_MOTION_DIZZY, tr.motion_dizzy);
            append_item(motion_menu, MF_STRING, CMD_MOTION_SLEEP, tr.motion_sleep);
            let w_motion = to_wide_null(tr.motion_menu);
            AppendMenuW(menu, MF_POPUP, motion_menu as usize, w_motion.as_ptr());

            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

            // System Cursor submenu (3 tiers)
            let cur_mode = self.cursor_hider.desired_mode();
            let cursor_menu = CreatePopupMenu();
            append_item(
                cursor_menu,
                MF_STRING | check_flag(cur_mode == CursorMode::ShowDefault),
                CMD_CURSOR_SHOW,
                tr.cursor_show,
            );
            append_item(
                cursor_menu,
                MF_STRING | check_flag(cur_mode == CursorMode::HidePointerOnly),
                CMD_CURSOR_PTR_ONLY,
                tr.cursor_ptr_only,
            );
            append_item(
                cursor_menu,
                MF_STRING | check_flag(cur_mode == CursorMode::HideAll),
                CMD_CURSOR_HIDE_ALL,
                tr.cursor_hide_all,
            );
            let w_cursor = to_wide_null(tr.cursor_menu);
            AppendMenuW(menu, MF_POPUP, cursor_menu as usize, w_cursor.as_ptr());

            append_item(
                menu,
                MF_STRING | check_flag(self.config.auto_pause_fullscreen),
                CMD_AUTO_FULLSCREEN,
                tr.auto_fullscreen,
            );
            append_item(
                menu,
                MF_STRING | check_flag(self.autostart),
                CMD_AUTOSTART,
                tr.autostart,
            );

            // Language submenu
            let lang_menu = CreatePopupMenu();
            append_item(
                lang_menu,
                MF_STRING | check_flag(self.config.language == LanguagePref::Auto),
                CMD_LANG_AUTO,
                tr.lang_auto,
            );
            append_item(
                lang_menu,
                MF_STRING | check_flag(self.config.language == LanguagePref::Korean),
                CMD_LANG_KO,
                tr.lang_ko,
            );
            append_item(
                lang_menu,
                MF_STRING | check_flag(self.config.language == LanguagePref::English),
                CMD_LANG_EN,
                tr.lang_en,
            );
            let w_lang = to_wide_null(tr.lang_menu);
            AppendMenuW(menu, MF_POPUP, lang_menu as usize, w_lang.as_ptr());

            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            append_item(menu, MF_STRING, CMD_EXIT, tr.exit);

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                std::ptr::null(),
            );
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
        }
        self.in_menu = false;
        self.last_mouse_activity = Instant::now();
        if let Some(tick) = query_last_input_tick() {
            self.last_input_tick = tick;
        }
    }

    fn handle_command(&mut self, cmd: usize) {
        match cmd {
            CMD_PAUSE => self.toggle_pause(),

            CMD_SCALE_TINY => self.set_scale(ScalePreset::Tiny),
            CMD_SCALE_MINI => self.set_scale(ScalePreset::Mini),
            CMD_SCALE_SMALL => self.set_scale(ScalePreset::Small),
            CMD_SCALE_NORMAL => self.set_scale(ScalePreset::Normal),
            CMD_SCALE_REC => self.set_scale(ScalePreset::Recommended),
            CMD_SCALE_LARGE => self.set_scale(ScalePreset::Large),
            CMD_SCALE_KING => self.set_scale(ScalePreset::King),
            CMD_SCALE_4K => self.set_scale(ScalePreset::Ultra4K),

            CMD_SPEED_CHILL => self.set_speed(SpeedPreset::Chill),
            CMD_SPEED_NORMAL => self.set_speed(SpeedPreset::Normal),
            CMD_SPEED_TURBO => self.set_speed(SpeedPreset::Turbo),

            CMD_BOUNCE_OFF => self.set_bounce(BouncePreset::Off),
            CMD_BOUNCE_SUBTLE => self.set_bounce(BouncePreset::Subtle),
            CMD_BOUNCE_BOUNCY => self.set_bounce(BouncePreset::Bouncy),

            CMD_OUTLINE_WHITE => self.set_outline(OutlineStyle::WhiteSticker),
            CMD_OUTLINE_INK => self.set_outline(OutlineStyle::InkOnly),
            CMD_OUTLINE_PINK => self.set_outline(OutlineStyle::PinkSticker),

            CMD_PIXEL_OFF => self.set_pixel_style(PixelStyle::Off),
            CMD_PIXEL_SOFT => self.set_pixel_style(PixelStyle::Soft),
            CMD_PIXEL_RETRO => self.set_pixel_style(PixelStyle::Retro),

            CMD_TYPING_MOTION => {
                self.config.typing_motion = !self.config.typing_motion;
                if !self.config.typing_motion {
                    self.controller.cancel_typing();
                }
                save_config(self.config);
                self.last_idle_render_bucket = -1;
                self.interval = ACTIVE;
            }

            CMD_MOTION_PUNCH => {
                self.ensure_unpaused_for_demo();
                self.controller.trigger_left_click();
            }
            CMD_MOTION_CHEER => {
                self.ensure_unpaused_for_demo();
                self.controller.trigger_right_click();
            }
            CMD_MOTION_ROLL => {
                self.ensure_unpaused_for_demo();
                self.controller.trigger_wheel(120);
            }
            CMD_MOTION_DRAG => {
                self.ensure_unpaused_for_demo();
                self.controller.trigger_drag_demo();
            }
            CMD_MOTION_TYPING => {
                self.ensure_unpaused_for_demo();
                self.controller.trigger_typing_demo();
            }
            CMD_MOTION_DIZZY => {
                self.ensure_unpaused_for_demo();
                self.controller.trigger_dizzy();
            }
            CMD_MOTION_SLEEP => {
                self.ensure_unpaused_for_demo();
                self.controller.trigger_sleep_demo();
            }

            CMD_CURSOR_SHOW => self.set_cursor_mode(CursorMode::ShowDefault),
            CMD_CURSOR_PTR_ONLY => self.set_cursor_mode(CursorMode::HidePointerOnly),
            CMD_CURSOR_HIDE_ALL => self.set_cursor_mode(CursorMode::HideAll),

            CMD_AUTO_FULLSCREEN => {
                self.config.auto_pause_fullscreen = !self.config.auto_pause_fullscreen;
                save_config(self.config);
                if !self.config.auto_pause_fullscreen && self.fullscreen_paused {
                    self.fullscreen_paused = false;
                    self.sync_visibility_and_cursor();
                }
            }
            CMD_AUTOSTART => {
                let next = !self.autostart;
                if set_autostart_enabled(next) {
                    self.autostart = next;
                }
            }
            CMD_LANG_AUTO => self.set_language(LanguagePref::Auto),
            CMD_LANG_KO => self.set_language(LanguagePref::Korean),
            CMD_LANG_EN => self.set_language(LanguagePref::English),
            CMD_EXIT => {
                self.quitting = true;
                self.cleanup();
                unsafe {
                    DestroyWindow(self.hwnd);
                }
            }
            _ => {}
        }
    }

    fn ensure_unpaused_for_demo(&mut self) {
        if self.paused {
            self.paused = false;
            self.sync_visibility_and_cursor();
        }
        self.last_idle_render_bucket = -1;
        self.interval = ACTIVE;
    }

    fn set_pixel_style(&mut self, style: PixelStyle) {
        self.config.pixel_style = style;
        save_config(self.config);
        self.last_idle_render_bucket = -1;
        self.interval = ACTIVE;
    }

    fn set_scale(&mut self, preset: ScalePreset) {
        self.config.scale = preset;
        save_config(self.config);
        self.last_idle_render_bucket = -1;
        self.interval = ACTIVE;
    }

    fn set_speed(&mut self, preset: SpeedPreset) {
        self.config.speed = preset;
        save_config(self.config);
    }

    fn set_bounce(&mut self, preset: BouncePreset) {
        self.config.bounce = preset;
        save_config(self.config);
        self.last_idle_render_bucket = -1;
        self.interval = ACTIVE;
    }

    fn set_outline(&mut self, style: OutlineStyle) {
        self.config.outline = style;
        save_config(self.config);
        self.last_idle_render_bucket = -1;
        self.interval = ACTIVE;
    }

    fn set_cursor_mode(&mut self, mode: CursorMode) {
        if mode.hides_pointer() && self.paused {
            self.paused = false;
            self.sync_visibility_and_cursor();
        }
        if self.cursor_hider.set_mode(mode) {
            self.config.cursor_mode = mode;
            save_config(self.config);
        }
        self.last_idle_render_bucket = -1;
        self.interval = ACTIVE;
    }

    fn set_language(&mut self, pref: LanguagePref) {
        self.config.language = pref;
        save_config(self.config);
        self.update_tray_tooltip();
    }

    fn update_tray_tooltip(&self) {
        if !self.tray_added {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_TIP;
            let tip = tray_strings(effective_ui_lang(self.config.language)).tooltip;
            for (dst, src) in nid.szTip[..127].iter_mut().zip(tip.encode_utf16()) {
                *dst = src;
            }
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn register_tray_icon(&mut self) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY_ICON;
            nid.hIcon = if !self.tray_icon.is_null() {
                self.tray_icon
            } else {
                self.fallback_icon
            };
            let tip = tray_strings(effective_ui_lang(self.config.language)).tooltip;
            for (dst, src) in nid.szTip[..127].iter_mut().zip(tip.encode_utf16()) {
                *dst = src;
            }
            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                self.tray_added = true;
            }
        }
    }

    fn cleanup(&mut self) {
        self.cursor_hider.disable_hide();
        if self.hotkey_registered {
            unsafe {
                UnregisterHotKey(self.hwnd, HOTKEY_PAUSE_ID);
            }
            self.hotkey_registered = false;
        }
        if self.tray_added {
            unsafe {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.tray_added = false;
        }
        unsafe {
            if !self.tray_icon.is_null() {
                DestroyIcon(self.tray_icon);
                self.tray_icon = std::ptr::null_mut();
            }
        }
    }
}

fn check_flag(checked: bool) -> u32 {
    if checked {
        MF_CHECKED
    } else {
        MF_UNCHECKED
    }
}

unsafe fn append_item(
    menu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU,
    flags: u32,
    id: usize,
    text: &str,
) {
    let w = to_wide_null(text);
    AppendMenuW(menu, flags, id, w.as_ptr());
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if !ptr.is_null() {
        let state = &mut *ptr;
        match msg {
            WM_INPUT => {
                state.on_raw_input(lparam);
                return 0;
            }
            WM_HOTKEY if wparam as i32 == HOTKEY_PAUSE_ID => {
                state.toggle_pause();
                return 0;
            }
            WM_TRAY_ICON => {
                let ev = (lparam as u32) & 0xFFFF;
                if ev == WM_RBUTTONUP {
                    state.show_tray_menu();
                    return 0;
                }
            }
            WM_COMMAND => {
                let cmd = wparam & 0xFFFF;
                state.handle_command(cmd);
                return 0;
            }
            WM_QUERYENDSESSION => {
                return 1;
            }
            WM_ENDSESSION => {
                if wparam != 0 {
                    state.quitting = true;
                    state.cleanup();
                }
                return 0;
            }
            WM_DESTROY => {
                state.quitting = true;
                state.cleanup();
                PostQuitMessage(0);
                return 0;
            }
            _ if msg != 0 && msg == state.taskbar_created_msg => {
                state.tray_added = false;
                state.register_tray_icon();
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

// Keep a deadline across input messages. Bounded batches prevent high-rate
// raw input from starving rendering, and a one-shot timer avoids 16 ms drift.
unsafe fn frame_loop(state: *mut AppState) {
    let timer = CreateWaitableTimerExW(std::ptr::null(),std::ptr::null(),
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,TIMER_ALL_ACCESS);
    let mut deadline = Instant::now();
    let mut armed = None;
    let mut msg: MSG = std::mem::zeroed();
    'pump: loop {
        let mut batch = 0;
        while batch < 64 && PeekMessageW(&mut msg,std::ptr::null_mut(),0,0,PM_REMOVE) != 0 {
            if msg.message == WM_QUIT { break 'pump; }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if (*state).quitting { break 'pump; }
            batch += 1;
        }
        if (*state).quitting { break 'pump; }
        let now = Instant::now();
        deadline = deadline.min((*state).last_tick + (*state).interval);
        if now >= deadline {
            (*state).on_tick();
            let period = (*state).interval;
            deadline += period;
            if deadline <= now { deadline = now + period; }
            armed = None;
            continue;
        }
        if batch == 64 { continue; }
        let remaining = deadline-now;
        if !timer.is_null() && armed != Some(deadline) {
            let due = -((remaining.as_nanos()/100).max(1) as i64);
            if SetWaitableTimer(timer,&due,0,None,std::ptr::null(),0) != 0 {
                armed = Some(deadline);
            } else {
                armed = None;
            }
        }
        // A finite wait also handles hosts that reject high-resolution timers.
        let count = u32::from(armed.is_some());
        let ms = remaining.as_millis() as u32 + 1;
        let result = MsgWaitForMultipleObjects(count,&timer,0,ms,QS_ALLINPUT);
        if result == WAIT_FAILED { break; }
        if result == 0 { armed = None; }
    }
    if !timer.is_null() { CloseHandle(timer); }
}

pub fn run_overlay_app() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hinst: HINSTANCE = GetModuleHandleW(std::ptr::null());
        let class_name = to_wide_null("DoroCursorOverlayClass");
        let title = to_wide_null("DoroCursor");

        let icon: HICON = LoadImageW(
            hinst,
            1usize as *const u16,
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        ) as HICON;

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon,
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon,
        };
        RegisterClassExW(&wc);

        let ex_style = WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;

        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            144,
            144,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        // Register read-only Raw Input mouse listener (anticheat-safe, NO SetWindowsHookEx!)
        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01, // HID_USAGE_PAGE_GENERIC
            usUsage: 0x02,     // HID_USAGE_GENERIC_MOUSE
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        let _ = RegisterRawInputDevices(
            &rid,
            1,
            std::mem::size_of::<RAWINPUTDEVICE>() as u32,
        );

        // Register global pause hotkey: Ctrl+Alt+Shift+D
        let hotkey_ok = RegisterHotKey(
            hwnd,
            HOTKEY_PAUSE_ID,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            b'D' as u32,
        ) != 0;

        let mut pt = POINT { x: 300, y: 300 };
        GetCursorPos(&mut pt);
        let config = load_config();
        let mut cursor_hider = CursorHider::new();
        if config.cursor_mode.hides_pointer() {
            let _ = cursor_hider.set_mode(config.cursor_mode);
        }

        let mut controller = DoroController::new();
        controller.snap_to_cursor(
            Vec2::new(pt.x as f32, pt.y as f32),
            cursor_hider.is_actively_hiding(),
            config.scale.factor(),
        );

        let tray_icon: HICON =
            LoadImageW(hinst, 1usize as *const u16, IMAGE_ICON, 32, 32, 0) as HICON;
        let tb_msg_name = to_wide_null("TaskbarCreated");
        let taskbar_created_msg = RegisterWindowMessageW(tb_msg_name.as_ptr());

        let now = Instant::now();
        let initial_input_tick = query_last_input_tick().unwrap_or(0);
        let mut state = Box::new(AppState {
            hwnd,
            config,
            paused: false,
            fullscreen_paused: false,
            in_menu: false,
            autostart: is_autostart_enabled(),
            cursor_hider,
            controller,
            surface: None,
            last_tick: now,
            last_fullscreen_check: now,
            last_mouse_activity: now,
            last_typing_pulse: now - Duration::from_secs(1),
            last_input_tick: initial_input_tick,
            last_cursor_pt: pt,
            interval: ACTIVE,
            rendered_pos: Vec2::default(),
            rendered_scale: 0.,
            tray_icon,
            fallback_icon: icon,
            tray_added: false,
            taskbar_created_msg,
            quitting: false,
            hotkey_registered: hotkey_ok,
            last_idle_render_bucket: -1,
        });

        state.register_tray_icon();

        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        frame_loop(state_ptr);

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let mut boxed = Box::from_raw(state_ptr);
        boxed.cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fullscreen_detection_boundaries() {
        let mon_primary = (0, 0, 2560, 1440);
        let mon_left = (-1920, 0, 0, 1080);

        // Exact borderless fullscreen game on primary & secondary monitor
        assert!(is_fullscreen_rect((0, 0, 2560, 1440), mon_primary, "UnityWndClass"));
        assert!(is_fullscreen_rect((-1920, 0, 0, 1080), mon_left, "UnrealWindow"));

        // Maximized normal app window (stops above taskbar at y=1400) -> NOT fullscreen
        assert!(!is_fullscreen_rect((0, 0, 2560, 1400), mon_primary, "Chrome_WidgetWin_1"));
        // Floating normal window -> NOT fullscreen
        assert!(!is_fullscreen_rect((100, 100, 1280, 720), mon_primary, "Notepad"));

        // Windows desktop / wallpaper / taskbar classes must ALWAYS be excluded
        assert!(!is_fullscreen_rect((0, 0, 2560, 1440), mon_primary, "Progman"));
        assert!(!is_fullscreen_rect((0, 0, 2560, 1440), mon_primary, "WorkerW"));
        assert!(!is_fullscreen_rect((0, 0, 2560, 1440), mon_primary, "Shell_TrayWnd"));
        assert!(!is_fullscreen_rect((0, 0, 2560, 1440), mon_primary, "DoroCursorOverlayClass"));
    }

    #[test]
    fn r4_window_and_render_anchor_reconstruct_subpixels() {
        let anchor = Vec2::new(80.,118.4);
        for i in -20..20 {
            let pos = Vec2::new(-1910.25 + i as f32*0.125,100.+i as f32*0.0625);
            let (win,local) = split_position(pos,anchor);
            let back = local.add(Vec2::new(win.x as f32,win.y as f32));
            assert!((local.x-anchor.x).abs() <= 0.5 && (local.y-anchor.y).abs() <= 0.5);
            assert!(pos.sub(back).length() < 1e-4);
        }
    }

    #[test]
    fn gdi_overlay_surface_recreation_releases_dib_cleanly() {
        for &dim in &[68u32, 93, 136, 158, 300] {
            for _ in 0..8 {
                let surf = OverlaySurface::new(dim, dim).expect("create DIB surface");
                surf.upload_to_dib();
                drop(surf); // debug_assert_ne!(DeleteObject, 0) verifies deselection before delete
            }
        }
    }

    fn has_unescaped_ampersand(s: &str) -> bool {
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'&' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'&' {
                    i += 2;
                    continue;
                }
                return true;
            }
            i += 1;
        }
        false
    }

    #[test]
    fn tray_menu_strings_have_no_unescaped_ampersands_and_valid_tooltips() {
        assert!(has_unescaped_ampersand("Foo & Bar"));
        assert!(!has_unescaped_ampersand("Foo && Bar"));
        assert!(!has_unescaped_ampersand("Plain Text"));

        for lang in [UiLang::Korean, UiLang::English] {
            let tr = tray_strings(lang);
            assert!(tr.tooltip.contains("v4.2"), "tooltip missing v4.2: {}", tr.tooltip);
            assert!(tr.tooltip.encode_utf16().count() < 128);
            for label in tr.all_menu_labels() {
                assert!(!label.is_empty());
                assert!(
                    !has_unescaped_ampersand(label),
                    "unescaped '&' in Win32 menu label: {label}"
                );
            }
        }
        assert_eq!(tray_strings(UiLang::Korean).lang_ko, "한국어");
        assert_eq!(tray_strings(UiLang::English).lang_ko, "한국어");
        assert_eq!(tray_strings(UiLang::Korean).lang_en, "English");
        assert_eq!(tray_strings(UiLang::English).lang_en, "English");
    }
}
