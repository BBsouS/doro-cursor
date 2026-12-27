use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SZ,
};

const APP_REG_PATH: &str = "Software\\DoroCursor";
const RUN_REG_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "DoroCursor";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterPreset {
    Doro = 0, // 오리지널 도로롱 (기본)
}

impl CharacterPreset {
    #[allow(dead_code)]
    pub fn from_u32(_v: u32) -> Self {
        Self::Doro
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelStyle {
    Off = 0,   // 부드러운 피규어 (기본)
    Retro = 1, // 클래식 도트 (48px 레트로, v3.2 PixelMode=1 호환)
    Soft = 2,  // 살짝 도트 감성 (고밀도 픽셀)
}

impl PixelStyle {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Retro,
            2 => Self::Soft,
            _ => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalePreset {
    Small = 0,       // 0.85x
    Normal = 1,      // 1.00x
    Recommended = 2, // 1.16x (default)
    Large = 3,       // 1.40x
    King = 4,        // 1.75x
    Ultra4K = 5,     // 2.20x
    Tiny = 6,        // 0.50x (초소형 미니 — preserves 0..=5 registry compatibility)
    Mini = 7,        // 0.68x (아주 작게)
}

impl ScalePreset {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Small,
            1 => Self::Normal,
            2 => Self::Recommended,
            3 => Self::Large,
            4 => Self::King,
            5 => Self::Ultra4K,
            6 => Self::Tiny,
            7 => Self::Mini,
            _ => Self::Recommended,
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::Tiny => 0.50,
            Self::Mini => 0.68,
            Self::Small => 0.85,
            Self::Normal => 1.00,
            Self::Recommended => 1.16,
            Self::Large => 1.40,
            Self::King => 1.75,
            Self::Ultra4K => 2.20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedPreset {
    Chill = 0,  // 느긋하게
    Normal = 1, // 보통
    Turbo = 2,  // 광속 도로롱
}

impl SpeedPreset {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Chill,
            2 => Self::Turbo,
            _ => Self::Normal,
        }
    }

    pub fn multiplier(self) -> f32 {
        match self {
            Self::Chill => 0.65,
            Self::Normal => 1.00,
            Self::Turbo => 1.60,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BouncePreset {
    Off = 0,    // 끄기 (다리만 종종걸음)
    Subtle = 1, // 담백하게 (기본)
    Bouncy = 2, // 뚱실하게 (찹쌀떡 탄성)
}

impl BouncePreset {
    pub fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Off,
            2 => Self::Bouncy,
            _ => Self::Subtle,
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Subtle => 0.50,
            Self::Bouncy => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutlineStyle {
    WhiteSticker = 0, // 흰색 스티커 (기본)
    InkOnly = 1,      // 검은 펜선만 (원본 느낌)
    PinkSticker = 2,  // 연분홍 스티커
}

impl OutlineStyle {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::InkOnly,
            2 => Self::PinkSticker,
            _ => Self::WhiteSticker,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMode {
    ShowDefault = 0,     // 기본 커서 함께 표시
    HidePointerOnly = 1, // 화살표·손가락만 숨김 (텍스트·크기조절 유지)
    HideAll = 2,         // 모든 Windows 커서 숨김
}

impl CursorMode {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::HidePointerOnly,
            2 => Self::HideAll,
            _ => Self::ShowDefault,
        }
    }

    #[inline]
    pub fn hides_pointer(self) -> bool {
        !matches!(self, Self::ShowDefault)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguagePref {
    Auto = 0,    // 자동 (시스템 언어)
    Korean = 1,  // 한국어
    English = 2, // English
}

impl LanguagePref {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Korean,
            2 => Self::English,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLang {
    Korean,
    English,
}

const LANG_KOREAN: u16 = 0x0012;

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

/// Pure resolver from user language preference and Windows LANGID to effective UI language.
/// Primary language ID (`lang_id & 0x03ff`) == `0x0012` (`LANG_KOREAN`) yields Korean;
/// all non-Korean locales (`en-US`, `ja-JP`, `zh-TW`, `de-DE`, etc.) yield English.
#[inline]
pub fn resolve_ui_lang_for_id(pref: LanguagePref, sys_lang_id: u16) -> UiLang {
    match pref {
        LanguagePref::Korean => UiLang::Korean,
        LanguagePref::English => UiLang::English,
        LanguagePref::Auto => {
            if (sys_lang_id & 0x03ff) == LANG_KOREAN {
                UiLang::Korean
            } else {
                UiLang::English
            }
        }
    }
}

#[inline]
pub fn effective_ui_lang(pref: LanguagePref) -> UiLang {
    match pref {
        LanguagePref::Korean => UiLang::Korean,
        LanguagePref::English => UiLang::English,
        LanguagePref::Auto => {
            let sys_lang_id = unsafe { GetUserDefaultUILanguage() };
            resolve_ui_lang_for_id(pref, sys_lang_id)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppConfig {
    pub character: CharacterPreset,
    pub scale: ScalePreset,
    pub speed: SpeedPreset,
    pub outline: OutlineStyle,
    pub cursor_mode: CursorMode,
    pub auto_pause_fullscreen: bool,
    pub pixel_style: PixelStyle,
    pub bounce: BouncePreset,
    pub typing_motion: bool,
    pub language: LanguagePref,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            character: CharacterPreset::Doro,
            scale: ScalePreset::Recommended,
            speed: SpeedPreset::Normal,
            outline: OutlineStyle::WhiteSticker,
            cursor_mode: CursorMode::ShowDefault,
            auto_pause_fullscreen: true,
            pixel_style: PixelStyle::Off,
            bounce: BouncePreset::Subtle,
            typing_motion: true,
            language: LanguagePref::Auto,
        }
    }
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn load_config() -> AppConfig {
    let mut cfg = AppConfig::default();
    let subkey = to_wide_null(APP_REG_PATH);
    let mut hkey: HKEY = std::ptr::null_mut();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if res != ERROR_SUCCESS {
        return cfg;
    }

    if let Some(v) = query_dword(hkey, "ScaleV2") {
        cfg.scale = ScalePreset::from_u32(v);
    }
    if let Some(v) = query_dword(hkey, "Speed") {
        cfg.speed = SpeedPreset::from_u32(v);
    }
    if let Some(v) = query_dword(hkey, "OutlineStyle") {
        cfg.outline = OutlineStyle::from_u32(v);
    }
    if let Some(v) = query_dword(hkey, "CursorMode") {
        cfg.cursor_mode = CursorMode::from_u32(v);
    }
    if let Some(v) = query_dword(hkey, "AutoPauseFullscreen") {
        cfg.auto_pause_fullscreen = v != 0;
    }
    if let Some(v) = query_dword(hkey, "PixelMode") {
        cfg.pixel_style = PixelStyle::from_u32(v);
    }
    if let Some(v) = query_dword(hkey, "WalkBounce") {
        cfg.bounce = BouncePreset::from_u32(v);
    }
    if let Some(v) = query_dword(hkey, "TypingMotion") {
        cfg.typing_motion = v != 0;
    }
    if let Some(v) = query_dword(hkey, "Language") {
        cfg.language = LanguagePref::from_u32(v);
    }
    unsafe {
        RegCloseKey(hkey);
    }
    cfg
}

pub fn save_config(cfg: AppConfig) {
    let subkey = to_wide_null(APP_REG_PATH);
    let mut hkey: HKEY = std::ptr::null_mut();
    let res = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if res != ERROR_SUCCESS {
        return;
    }
    set_dword(hkey, "ScaleV2", cfg.scale as u32);
    set_dword(hkey, "Speed", cfg.speed as u32);
    set_dword(hkey, "OutlineStyle", cfg.outline as u32);
    set_dword(hkey, "CursorMode", cfg.cursor_mode as u32);
    set_dword(
        hkey,
        "AutoPauseFullscreen",
        if cfg.auto_pause_fullscreen { 1 } else { 0 },
    );
    set_dword(hkey, "PixelMode", cfg.pixel_style as u32);
    set_dword(hkey, "WalkBounce", cfg.bounce as u32);
    set_dword(hkey, "TypingMotion", if cfg.typing_motion { 1 } else { 0 });
    set_dword(hkey, "Language", cfg.language as u32);
    unsafe {
        RegCloseKey(hkey);
    }
}

fn query_dword(hkey: HKEY, name: &str) -> Option<u32> {
    let wname = to_wide_null(name);
    let mut val: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let mut reg_type: u32 = 0;
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            wname.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            (&mut val as *mut u32).cast::<u8>(),
            &mut size,
        )
    };
    if res == ERROR_SUCCESS && reg_type == REG_DWORD {
        Some(val)
    } else {
        None
    }
}

fn set_dword(hkey: HKEY, name: &str, val: u32) {
    let wname = to_wide_null(name);
    unsafe {
        RegSetValueExW(
            hkey,
            wname.as_ptr(),
            0,
            REG_DWORD,
            (&val as *const u32).cast::<u8>(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide_null(RUN_REG_PATH);
    let mut hkey: HKEY = std::ptr::null_mut();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if res != ERROR_SUCCESS {
        return false;
    }
    let wname = to_wide_null(RUN_VALUE_NAME);
    let mut reg_type: u32 = 0;
    let mut size: u32 = 0;
    let q = unsafe {
        RegQueryValueExW(
            hkey,
            wname.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    q == ERROR_SUCCESS && reg_type == REG_SZ && size > 2
}

pub fn set_autostart_enabled(enable: bool) -> bool {
    let subkey = to_wide_null(RUN_REG_PATH);
    let mut hkey: HKEY = std::ptr::null_mut();
    let res = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if res != ERROR_SUCCESS {
        return false;
    }
    let wname = to_wide_null(RUN_VALUE_NAME);
    let ok = if enable {
        if let Ok(exe) = std::env::current_exe() {
            let quoted = format!("\"{}\"", exe.display());
            let wval = to_wide_null(&quoted);
            let bytes_len = (wval.len() * std::mem::size_of::<u16>()) as u32;
            unsafe {
                RegSetValueExW(
                    hkey,
                    wname.as_ptr(),
                    0,
                    REG_SZ,
                    wval.as_ptr().cast::<u8>(),
                    bytes_len,
                ) == ERROR_SUCCESS
            }
        } else {
            false
        }
    } else {
        let del = unsafe { RegDeleteValueW(hkey, wname.as_ptr()) };
        del == ERROR_SUCCESS || del == 2 // ERROR_FILE_NOT_FOUND
    };
    unsafe {
        RegCloseKey(hkey);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preset_parsing_and_clamping() {
        assert_eq!(ScalePreset::from_u32(0), ScalePreset::Small);
        assert_eq!(ScalePreset::from_u32(1), ScalePreset::Normal);
        assert_eq!(ScalePreset::from_u32(2), ScalePreset::Recommended);
        assert_eq!(ScalePreset::from_u32(3), ScalePreset::Large);
        assert_eq!(ScalePreset::from_u32(4), ScalePreset::King);
        assert_eq!(ScalePreset::from_u32(5), ScalePreset::Ultra4K);
        assert_eq!(ScalePreset::from_u32(6), ScalePreset::Tiny);
        assert_eq!(ScalePreset::from_u32(7), ScalePreset::Mini);
        assert_eq!(ScalePreset::from_u32(999), ScalePreset::Recommended);

        assert_eq!(SpeedPreset::from_u32(0), SpeedPreset::Chill);
        assert_eq!(SpeedPreset::from_u32(1), SpeedPreset::Normal);
        assert_eq!(SpeedPreset::from_u32(2), SpeedPreset::Turbo);
        assert_eq!(SpeedPreset::from_u32(42), SpeedPreset::Normal);

        assert_eq!(OutlineStyle::from_u32(0), OutlineStyle::WhiteSticker);
        assert_eq!(OutlineStyle::from_u32(1), OutlineStyle::InkOnly);
        assert_eq!(OutlineStyle::from_u32(2), OutlineStyle::PinkSticker);
        assert_eq!(OutlineStyle::from_u32(99), OutlineStyle::WhiteSticker);

        assert_eq!(CursorMode::from_u32(0), CursorMode::ShowDefault);
        assert_eq!(CursorMode::from_u32(1), CursorMode::HidePointerOnly);
        assert_eq!(CursorMode::from_u32(2), CursorMode::HideAll);
        assert_eq!(CursorMode::from_u32(77), CursorMode::ShowDefault);
        assert!(!CursorMode::ShowDefault.hides_pointer());
        assert!(CursorMode::HidePointerOnly.hides_pointer());
        assert!(CursorMode::HideAll.hides_pointer());

        assert!((ScalePreset::Tiny.factor() - 0.50).abs() < 1e-6);
        assert!((ScalePreset::Mini.factor() - 0.68).abs() < 1e-6);
        assert!((ScalePreset::Small.factor() - 0.85).abs() < 1e-6);
        assert!((ScalePreset::Recommended.factor() - 1.16).abs() < 1e-6);
        assert!((ScalePreset::Ultra4K.factor() - 2.20).abs() < 1e-6);
        assert_eq!(BouncePreset::from_u32(0), BouncePreset::Off);
        assert_eq!(BouncePreset::from_u32(1), BouncePreset::Subtle);
        assert_eq!(BouncePreset::from_u32(2), BouncePreset::Bouncy);
        assert_eq!(BouncePreset::from_u32(99), BouncePreset::Subtle);
        assert!((BouncePreset::Off.factor() - 0.0).abs() < 1e-6);
        assert!((BouncePreset::Subtle.factor() - 0.50).abs() < 1e-6);
        assert!((BouncePreset::Bouncy.factor() - 1.0).abs() < 1e-6);
        assert!(SpeedPreset::Turbo.multiplier() > SpeedPreset::Normal.multiplier());

        let def = AppConfig::default();
        assert_eq!(def.character, CharacterPreset::Doro);
        assert_eq!(def.scale, ScalePreset::Recommended);
        assert_eq!(def.outline, OutlineStyle::WhiteSticker);
        assert_eq!(def.cursor_mode, CursorMode::ShowDefault);
        assert_eq!(def.pixel_style, PixelStyle::Off);
        assert!(def.auto_pause_fullscreen);
        assert!(def.typing_motion);
        assert_eq!(def.language, LanguagePref::Auto);
    }

    #[test]
    fn test_language_pref_and_auto_detection() {
        assert_eq!(LanguagePref::from_u32(0), LanguagePref::Auto);
        assert_eq!(LanguagePref::from_u32(1), LanguagePref::Korean);
        assert_eq!(LanguagePref::from_u32(2), LanguagePref::English);
        assert_eq!(LanguagePref::from_u32(3), LanguagePref::Auto);
        assert_eq!(LanguagePref::from_u32(99), LanguagePref::Auto);
        assert_eq!(LanguagePref::from_u32(u32::MAX), LanguagePref::Auto);

        for lang in [LanguagePref::Auto, LanguagePref::Korean, LanguagePref::English] {
            assert_eq!(LanguagePref::from_u32(lang as u32), lang);
        }

        // Auto detection: Korean primary language (0x0012) -> Korean; all others -> English
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Auto, 0x0412), UiLang::Korean); // ko-KR
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Auto, 0x0012), UiLang::Korean); // neutral ko
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Auto, 0x0409), UiLang::English); // en-US
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Auto, 0x0411), UiLang::English); // ja-JP
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Auto, 0x0404), UiLang::English); // zh-TW
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Auto, 0x0407), UiLang::English); // de-DE
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Auto, 0x0000), UiLang::English);

        // Manual overrides ignore system LANGID
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Korean, 0x0409), UiLang::Korean);
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::Korean, 0x0411), UiLang::Korean);
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::English, 0x0412), UiLang::English);
        assert_eq!(resolve_ui_lang_for_id(LanguagePref::English, 0x0411), UiLang::English);

        assert_eq!(effective_ui_lang(LanguagePref::Korean), UiLang::Korean);
        assert_eq!(effective_ui_lang(LanguagePref::English), UiLang::English);
    }

    #[test]
    fn test_v4_character_and_pixel_style_registry_compat() {
        assert_eq!(CharacterPreset::from_u32(0), CharacterPreset::Doro);
        assert_eq!(CharacterPreset::from_u32(1), CharacterPreset::Doro);
        assert_eq!(CharacterPreset::from_u32(2), CharacterPreset::Doro);
        assert_eq!(CharacterPreset::from_u32(3), CharacterPreset::Doro);
        assert_eq!(CharacterPreset::from_u32(99), CharacterPreset::Doro);

        // v3.2 compatibility: PixelMode=1 maps to Retro, PixelMode=2 maps to Soft
        assert_eq!(PixelStyle::from_u32(0), PixelStyle::Off);
        assert_eq!(PixelStyle::from_u32(1), PixelStyle::Retro);
        assert_eq!(PixelStyle::from_u32(2), PixelStyle::Soft);
        assert_eq!(PixelStyle::from_u32(42), PixelStyle::Off);

        for p in [PixelStyle::Off, PixelStyle::Retro, PixelStyle::Soft] {
            assert_eq!(PixelStyle::from_u32(p as u32), p);
        }
    }
}
