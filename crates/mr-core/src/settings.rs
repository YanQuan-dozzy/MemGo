//! MemGo 配置持久化，兼容旧版 Mem Reduct 的 ini。
//!
//! - 写入 `[memgo]` 节，支持读取旧的 `[memreduct]` 节；
//! - 布尔写成 `true` / `false`；
//! - 数值、颜色（`RGB()` 的十进制值）写成十进制；
//! - 便携模式：exe 同目录存在 `portable.dat`、新旧 ini，或命令行带 `-portable`；
//! - 否则落在 `%APPDATA%\MemGo\memgo.ini`。
//!
//! 未被本模块解析的键（例如 `TrayFont`）会在保存时原样保留。

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::clean::{REGION_ALL, REGION_DEFAULT};

pub const SECTION: &str = "memgo";
pub const CONFIG_FILE_NAME: &str = "memgo.ini";
const LEGACY_CONFIG: &str = "memreduct.ini";

/// 原版 `TRAY_COLOR_TEXT` = RGB(0xFF,0xFF,0xFF)
pub const DEFAULT_TRAY_COLOR_TEXT: u32 = 0x00FF_FFFF;
/// 原版 `TRAY_COLOR_BG` = RGB(0x00,0x80,0x40)
pub const DEFAULT_TRAY_COLOR_BG: u32 = 0x0040_8000;
/// 原版 `TRAY_COLOR_WARNING` = RGB(0xFF,0x80,0x40)
pub const DEFAULT_TRAY_COLOR_WARNING: u32 = 0x0040_80FF;
/// 原版 `TRAY_COLOR_DANGER` = RGB(0xEC,0x1C,0x24)
pub const DEFAULT_TRAY_COLOR_DANGER: u32 = 0x0024_1CEC;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// 清理区域掩码（原版 `ReductMask2`）
    pub reduct_mask: u32,

    pub always_on_top: bool,
    pub is_start_minimized: bool,
    pub is_show_reduct_confirmation: bool,
    /// 勾选待机列表 / 已修改页面列表时的警告确认（原版 `IsShowWarningConfirmation`）
    pub is_show_warning_confirmation: bool,

    /// 按占用率自动清理
    pub autoreduct_enable: bool,
    /// 触发阈值 0-100
    pub autoreduct_value: u32,
    pub smart_enabled: bool,
    pub smart_seconds: u32,
    pub pause_fullscreen: bool,
    /// 按间隔自动清理
    pub autoreduct_interval_enable: bool,
    /// 间隔分钟数 1-1440
    pub autoreduct_interval_value: u32,
    /// 自动清理时是否允许清待机/已修改列表
    pub is_allow_standby_list_cleanup: bool,

    pub hotkey_clean_enable: bool,
    /// 原版 `MAKEWORD(VK, HOTKEYF)`
    pub hotkey_clean: u32,

    pub tray_level_warning: u32,
    pub tray_level_danger: u32,
    pub tray_change_bg: bool,
    pub tray_use_transparency: bool,
    pub tray_show_border: bool,
    pub tray_round_corners: bool,
    pub tray_use_antialiasing: bool,
    pub tray_color_text: u32,
    pub tray_color_bg: u32,
    pub tray_color_warning: u32,
    pub tray_color_danger: u32,
    pub tray_action_dc: u32,
    pub tray_action_mc: u32,

    pub balloon_clean_results: bool,
    pub is_notifications_sound: bool,
    pub log_clean_results: bool,
    /// 上次清理时间（Unix 秒，原版 `StatisticLastReduct`）
    pub statistic_last_reduct: u64,

    /// 夜间模式（原版 `UseDarkTheme`）
    pub use_dark_theme: bool,
    /// 开机自启时跳过 UAC 提示，改用最高权限计划任务（原版 `SkipUACWarning`）
    pub skip_uac_warning: bool,
    /// 界面语言，空字符串表示跟随系统
    pub language: String,

    /// 本模块不解析、但需要原样写回的键
    pub extras: Vec<(String, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            reduct_mask: REGION_DEFAULT,

            always_on_top: false,
            is_start_minimized: false,
            // 原版默认会弹一次确认
            is_show_reduct_confirmation: true,
            is_show_warning_confirmation: true,

            autoreduct_enable: false,
            autoreduct_value: 90,
            smart_enabled: false,
            smart_seconds: 10,
            pause_fullscreen: false,
            autoreduct_interval_enable: false,
            autoreduct_interval_value: 30,
            is_allow_standby_list_cleanup: false,

            hotkey_clean_enable: false,
            // MAKEWORD(VK_F1, HOTKEYF_CONTROL)
            hotkey_clean: 0x0000_0270,

            tray_level_warning: 70,
            tray_level_danger: 90,
            tray_change_bg: true,
            tray_use_transparency: false,
            tray_show_border: false,
            tray_round_corners: false,
            tray_use_antialiasing: false,
            tray_color_text: DEFAULT_TRAY_COLOR_TEXT,
            tray_color_bg: DEFAULT_TRAY_COLOR_BG,
            tray_color_warning: DEFAULT_TRAY_COLOR_WARNING,
            tray_color_danger: DEFAULT_TRAY_COLOR_DANGER,
            tray_action_dc: 0,
            tray_action_mc: 1,

            balloon_clean_results: true,
            is_notifications_sound: true,
            log_clean_results: false,
            statistic_last_reduct: 0,

            use_dark_theme: false,
            skip_uac_warning: false,
            language: String::new(),

            extras: Vec::new(),
        }
    }
}

/// 分别返回当前配置和只用于首次读取的旧版配置。
fn config_paths() -> (PathBuf, PathBuf) {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));

    if let Some(dir) = exe_dir
        && (std::env::args_os().any(|arg| arg == "-portable" || arg == "--portable")
            || dir.join("portable.dat").exists()
            || dir.join(LEGACY_CONFIG).is_file()
            || dir.join(CONFIG_FILE_NAME).exists())
    {
        return (dir.join(CONFIG_FILE_NAME), dir.join(LEGACY_CONFIG));
    }

    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    (
        appdata.join("MemGo").join(CONFIG_FILE_NAME),
        appdata.join("MemReduct-Rust").join(LEGACY_CONFIG),
    )
}

pub fn config_path() -> PathBuf {
    config_paths().0
}

pub fn load_config() -> (PathBuf, Settings) {
    let (path, legacy) = config_paths();
    let settings = load_preferred(&path, &legacy);
    (path, settings)
}

fn load_preferred(path: &Path, legacy: &Path) -> Settings {
    match std::fs::read(path) {
        Ok(bytes) => Settings::parse(&decode(&bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Settings::load(legacy),
        Err(_) => Settings::default(),
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_u32(value: &str) -> Option<u32> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse::<u32>().ok()
    }
}

fn clamp(value: u32, min: u32, max: u32) -> u32 {
    value.clamp(min, max)
}

fn parse_u64(value: &str) -> Option<u64> {
    let value = value.trim();
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u64::from_str_radix(hex, 16).ok()
    } else {
        value.parse::<u64>().ok()
    }
}

/// 按 BOM 解码：原版 ini 可能是 ANSI/UTF-8/UTF-16LE（Windows profile API 的行为），
/// 带 BOM 时若不剥离，首行 `[memreduct]` 会匹配失败导致整份配置被忽略。
fn decode(bytes: &[u8]) -> String {
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xFE, 0xFF, rest @ ..] => {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_be_bytes)
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => String::from_utf8_lossy(bytes).into_owned(),
        },
    }
}

impl Settings {
    /// 手动导入时不允许将读取失败或无关的 INI 当成默认配置。
    pub fn import(path: &Path) -> std::io::Result<Self> {
        use std::io::{ErrorKind, Read};
        let invalid = || std::io::Error::from(ErrorKind::InvalidData);
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(1_048_577)
            .read_to_end(&mut bytes)?;
        let utf16 = matches!(bytes.as_slice(), [0xff, 0xfe, ..] | [0xfe, 0xff, ..]);
        if bytes.len() > 1_048_576 || (utf16 && !bytes.len().is_multiple_of(2)) {
            return Err(invalid());
        }
        let text = decode(&bytes);
        if text.contains(['\0', '\u{fffd}']) {
            return Err(invalid());
        }
        // 与序列化器使用同一套已知键，兼容旧配置的十六进制和 0/1。
        let defaults = Self::default().render();
        let mut in_section = false;
        let mut found_mask = false;
        for line in text.lines().map(str::trim) {
            if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                in_section = section.trim().eq_ignore_ascii_case(SECTION)
                    || section.trim().eq_ignore_ascii_case("memreduct");
            } else if in_section && !line.is_empty() && !line.starts_with([';', '#']) {
                let (key, value) = line.split_once('=').ok_or_else(invalid)?;
                let key = key.trim();
                if key.is_empty() {
                    return Err(invalid());
                }
                if key.eq_ignore_ascii_case("ReductMask2") {
                    found_mask = true;
                }
                if let Some((_, default)) = defaults
                    .lines()
                    .filter_map(|s| s.split_once('='))
                    .find(|(name, _)| name.eq_ignore_ascii_case(key))
                {
                    match default {
                        "true" | "false" => {
                            parse_bool(value).ok_or_else(invalid)?;
                        }
                        _ if key.eq_ignore_ascii_case("StatisticLastReduct") => {
                            parse_u64(value).ok_or_else(invalid)?;
                        }
                        _ => {
                            parse_u32(value).ok_or_else(invalid)?;
                        }
                    }
                }
            }
        }
        if !found_mask {
            return Err(invalid());
        }
        Ok(Self::parse(&text))
    }

    /// 读取配置；文件不存在或无法读取时返回默认值
    pub fn load(path: &Path) -> Self {
        match std::fs::read(path) {
            Ok(bytes) => Self::parse(&decode(&bytes)),
            Err(_) => Self::default(),
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        let mut entries: Vec<(String, String)> = Vec::new();
        let mut in_section = false;

        for raw_line in text.lines() {
            let line = raw_line.trim();

            if line.is_empty() {
                continue;
            }

            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                in_section = name.trim().eq_ignore_ascii_case(SECTION)
                    || name.trim().eq_ignore_ascii_case("memreduct");
                continue;
            }

            if !in_section {
                continue;
            }

            if line.starts_with(';') || line.starts_with('#') {
                continue;
            }

            if let Some((key, value)) = line.split_once('=') {
                entries.push((key.trim().to_string(), value.trim().to_string()));
            }
        }

        // 先把所有已知键取出来，剩余的进 extras，保存时原样写回
        let mut extras: Vec<(String, String)> = Vec::new();

        for (key, value) in entries {
            let matched = match key.to_ascii_lowercase().as_str() {
                "reductmask2" => {
                    settings.reduct_mask =
                        parse_u32(&value).unwrap_or(settings.reduct_mask) & REGION_ALL;
                    true
                }
                "alwaysontop" => {
                    settings.always_on_top = parse_bool(&value).unwrap_or(settings.always_on_top);
                    true
                }
                "isstartminimized" => {
                    settings.is_start_minimized =
                        parse_bool(&value).unwrap_or(settings.is_start_minimized);
                    true
                }
                "isshowreductconfirmation" => {
                    settings.is_show_reduct_confirmation =
                        parse_bool(&value).unwrap_or(settings.is_show_reduct_confirmation);
                    true
                }
                "isshowwarningconfirmation" => {
                    settings.is_show_warning_confirmation =
                        parse_bool(&value).unwrap_or(settings.is_show_warning_confirmation);
                    true
                }
                "autoreductenable" => {
                    settings.autoreduct_enable =
                        parse_bool(&value).unwrap_or(settings.autoreduct_enable);
                    true
                }
                "autoreductvalue" => {
                    settings.autoreduct_value = clamp(
                        parse_u32(&value).unwrap_or(settings.autoreduct_value),
                        0,
                        100,
                    );
                    true
                }
                "smartenabled" => {
                    settings.smart_enabled = parse_bool(&value).unwrap_or(settings.smart_enabled);
                    true
                }
                "smartseconds" => {
                    settings.smart_seconds = parse_u32(&value)
                        .unwrap_or(settings.smart_seconds)
                        .clamp(1, 300);
                    true
                }
                "pausefullscreen" => {
                    settings.pause_fullscreen =
                        parse_bool(&value).unwrap_or(settings.pause_fullscreen);
                    true
                }
                "autoreductintervalenable" => {
                    settings.autoreduct_interval_enable =
                        parse_bool(&value).unwrap_or(settings.autoreduct_interval_enable);
                    true
                }
                "autoreductintervalvalue" => {
                    settings.autoreduct_interval_value = clamp(
                        parse_u32(&value).unwrap_or(settings.autoreduct_interval_value),
                        1,
                        1440,
                    );
                    true
                }
                "isallowstandbylistcleanup" => {
                    settings.is_allow_standby_list_cleanup =
                        parse_bool(&value).unwrap_or(settings.is_allow_standby_list_cleanup);
                    true
                }
                "hotkeycleanenable" => {
                    settings.hotkey_clean_enable =
                        parse_bool(&value).unwrap_or(settings.hotkey_clean_enable);
                    true
                }
                "hotkeyclean" => {
                    settings.hotkey_clean = parse_u32(&value).unwrap_or(settings.hotkey_clean);
                    true
                }
                "traylevelwarning" => {
                    settings.tray_level_warning = clamp(
                        parse_u32(&value).unwrap_or(settings.tray_level_warning),
                        0,
                        100,
                    );
                    true
                }
                "trayleveldanger" => {
                    settings.tray_level_danger = clamp(
                        parse_u32(&value).unwrap_or(settings.tray_level_danger),
                        0,
                        100,
                    );
                    true
                }
                "traychangebg" => {
                    settings.tray_change_bg = parse_bool(&value).unwrap_or(settings.tray_change_bg);
                    true
                }
                "trayusetransparency" => {
                    settings.tray_use_transparency =
                        parse_bool(&value).unwrap_or(settings.tray_use_transparency);
                    true
                }
                "trayshowborder" => {
                    settings.tray_show_border =
                        parse_bool(&value).unwrap_or(settings.tray_show_border);
                    true
                }
                "trayroundcorners" => {
                    settings.tray_round_corners =
                        parse_bool(&value).unwrap_or(settings.tray_round_corners);
                    true
                }
                "trayuseantialiasing" => {
                    settings.tray_use_antialiasing =
                        parse_bool(&value).unwrap_or(settings.tray_use_antialiasing);
                    true
                }
                "traycolortext" => {
                    settings.tray_color_text =
                        parse_u32(&value).unwrap_or(settings.tray_color_text);
                    true
                }
                "traycolorbg" => {
                    settings.tray_color_bg = parse_u32(&value).unwrap_or(settings.tray_color_bg);
                    true
                }
                "traycolorwarning" => {
                    settings.tray_color_warning =
                        parse_u32(&value).unwrap_or(settings.tray_color_warning);
                    true
                }
                "traycolordanger" => {
                    settings.tray_color_danger =
                        parse_u32(&value).unwrap_or(settings.tray_color_danger);
                    true
                }
                "trayactiondc" => {
                    settings.tray_action_dc = parse_u32(&value).unwrap_or(settings.tray_action_dc);
                    true
                }
                "trayactionmc" => {
                    settings.tray_action_mc = parse_u32(&value).unwrap_or(settings.tray_action_mc);
                    true
                }
                "ballooncleanresults" => {
                    settings.balloon_clean_results =
                        parse_bool(&value).unwrap_or(settings.balloon_clean_results);
                    true
                }
                "isnotificationssound" => {
                    settings.is_notifications_sound =
                        parse_bool(&value).unwrap_or(settings.is_notifications_sound);
                    true
                }
                "logcleanresults" => {
                    settings.log_clean_results =
                        parse_bool(&value).unwrap_or(settings.log_clean_results);
                    true
                }
                "statisticlastreduct" => {
                    settings.statistic_last_reduct =
                        parse_u64(&value).unwrap_or(settings.statistic_last_reduct);
                    true
                }
                "usedarktheme" => {
                    settings.use_dark_theme = parse_bool(&value).unwrap_or(settings.use_dark_theme);
                    true
                }
                // 旧配置中的上游更新开关已停用，不作为扩展项写回。
                "checkupdates" => true,
                "skipuacwarning" => {
                    settings.skip_uac_warning =
                        parse_bool(&value).unwrap_or(settings.skip_uac_warning);
                    true
                }
                "language" => {
                    settings.language = value.clone();
                    true
                }
                _ => false,
            };

            if !matched {
                extras.push((key, value));
            }
        }

        settings.extras = extras;

        settings
    }

    pub fn render(&self) -> String {
        let mut out = String::new();

        out.push_str(&format!("[{SECTION}]\n"));
        out.push_str(&format!("ReductMask2={}\n", self.reduct_mask));
        out.push_str(&format!("AlwaysOnTop={}\n", self.always_on_top));
        out.push_str(&format!("IsStartMinimized={}\n", self.is_start_minimized));
        out.push_str(&format!(
            "IsShowReductConfirmation={}\n",
            self.is_show_reduct_confirmation
        ));
        out.push_str(&format!(
            "IsShowWarningConfirmation={}\n",
            self.is_show_warning_confirmation
        ));
        out.push_str(&format!("AutoreductEnable={}\n", self.autoreduct_enable));
        out.push_str(&format!("AutoreductValue={}\n", self.autoreduct_value));
        out.push_str(&format!("SmartEnabled={}\n", self.smart_enabled));
        out.push_str(&format!("SmartSeconds={}\n", self.smart_seconds));
        out.push_str(&format!("PauseFullscreen={}\n", self.pause_fullscreen));
        out.push_str(&format!(
            "AutoreductIntervalEnable={}\n",
            self.autoreduct_interval_enable
        ));
        out.push_str(&format!(
            "AutoreductIntervalValue={}\n",
            self.autoreduct_interval_value
        ));
        out.push_str(&format!(
            "IsAllowStandbyListCleanup={}\n",
            self.is_allow_standby_list_cleanup
        ));
        out.push_str(&format!("HotkeyCleanEnable={}\n", self.hotkey_clean_enable));
        out.push_str(&format!("HotkeyClean={}\n", self.hotkey_clean));
        out.push_str(&format!("TrayLevelWarning={}\n", self.tray_level_warning));
        out.push_str(&format!("TrayLevelDanger={}\n", self.tray_level_danger));
        out.push_str(&format!("TrayChangeBg={}\n", self.tray_change_bg));
        out.push_str(&format!(
            "TrayUseTransparency={}\n",
            self.tray_use_transparency
        ));
        out.push_str(&format!("TrayShowBorder={}\n", self.tray_show_border));
        out.push_str(&format!("TrayRoundCorners={}\n", self.tray_round_corners));
        out.push_str(&format!(
            "TrayUseAntialiasing={}\n",
            self.tray_use_antialiasing
        ));
        out.push_str(&format!("TrayColorText={}\n", self.tray_color_text));
        out.push_str(&format!("TrayColorBg={}\n", self.tray_color_bg));
        out.push_str(&format!("TrayColorWarning={}\n", self.tray_color_warning));
        out.push_str(&format!("TrayColorDanger={}\n", self.tray_color_danger));
        out.push_str(&format!("TrayActionDc={}\n", self.tray_action_dc));
        out.push_str(&format!("TrayActionMc={}\n", self.tray_action_mc));
        out.push_str(&format!(
            "BalloonCleanResults={}\n",
            self.balloon_clean_results
        ));
        out.push_str(&format!(
            "IsNotificationsSound={}\n",
            self.is_notifications_sound
        ));
        out.push_str(&format!("LogCleanResults={}\n", self.log_clean_results));
        out.push_str(&format!(
            "StatisticLastReduct={}\n",
            self.statistic_last_reduct
        ));
        out.push_str(&format!("UseDarkTheme={}\n", self.use_dark_theme));
        out.push_str(&format!("SkipUACWarning={}\n", self.skip_uac_warning));

        if !self.language.is_empty() {
            out.push_str(&format!("Language={}\n", self.language));
        }

        for (key, value) in &self.extras {
            out.push_str(&format!("{key}={value}\n"));
        }

        out
    }

    /// 在同目录写完临时文件再替换，写入中断时保留上一份有效配置。
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        save_atomic(path, self.render().as_bytes())
    }
}

pub fn save_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    persist_with_retry(file, path, std::thread::sleep)
}

fn persist_with_retry(
    mut file: tempfile::NamedTempFile,
    path: &Path,
    mut wait: impl FnMut(std::time::Duration),
) -> std::io::Result<()> {
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, WIN32_ERROR,
    };
    // Windows 上其他句柄可能短暂阻止替换。只重试重命名，始终保留旧文件。
    for millis in [5, 10, 20, 40] {
        let err = match file.persist(path) {
            Ok(_) => return Ok(()),
            Err(err) => err,
        };
        if !matches!(
            err.error
                .raw_os_error()
                .map(|code| WIN32_ERROR(code as u32)),
            Some(ERROR_ACCESS_DENIED | ERROR_LOCK_VIOLATION | ERROR_SHARING_VIOLATION)
        ) {
            return Err(err.error);
        }
        file = err.file;
        wait(std::time::Duration::from_millis(millis));
    }
    file.persist(path).map(|_| ()).map_err(|err| err.error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_rejects_truncated_utf16_and_oversized_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transfer.ini");
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(
            "[memgo]\nReductMask2=1"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(Settings::import(&path).unwrap().reduct_mask, 1);
        bytes.push(b'2');
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(
            Settings::import(&path).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        let mut large = b"[memgo]\nReductMask2=1\n;".to_vec();
        large.resize(1_048_577, b'x');
        std::fs::write(&path, large).unwrap();
        assert_eq!(
            Settings::import(&path).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn transient_lock_retries_the_same_atomic_replace() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE_NAME);
        std::fs::write(&path, b"old").unwrap();
        let mut lock = Some(
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&path)
                .unwrap(),
        );
        let mut file = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        file.write_all(b"new").unwrap();
        persist_with_retry(file, &path, |delay| {
            assert_eq!(std::fs::read(&path).unwrap(), b"old");
            drop(lock.take());
            std::thread::sleep(delay);
        })
        .unwrap();
        assert!(lock.is_none());
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn imports_validate_without_falling_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transfer.ini");
        for invalid in [
            "",
            "[other]\nReductMask2=1",
            "[memgo]\nReductMask2=oops",
            "[memgo]\nReductMask2=1\nSmartEnabled=maybe",
        ] {
            std::fs::write(&path, invalid).unwrap();
            assert!(Settings::import(&path).is_err());
        }
        std::fs::write(
            &path,
            "[memreduct]\nReductMask2=0xFF\nSmartEnabled=yes\nSmartSeconds=999",
        )
        .unwrap();
        let settings = Settings::import(&path).unwrap();
        assert!(settings.smart_enabled);
        assert_eq!(settings.smart_seconds, 300);
        settings.save(&path).unwrap();
        assert_eq!(Settings::import(&path).unwrap(), settings);
    }

    #[test]
    fn defaults_match_original() {
        let settings = Settings::default();
        assert_eq!(settings.reduct_mask, 0xE7);
        assert_eq!(settings.autoreduct_value, 90);
        assert_eq!(settings.autoreduct_interval_value, 30);
        assert_eq!(settings.tray_level_warning, 70);
        assert_eq!(settings.tray_level_danger, 90);
        assert_eq!(settings.hotkey_clean, 0x0270);
        assert!(settings.is_show_reduct_confirmation);
        assert!(settings.is_show_warning_confirmation);
        assert_eq!(settings.statistic_last_reduct, 0);
        assert!(!settings.autoreduct_enable);
    }

    #[test]
    fn parses_original_style_values() {
        let text = "\
[memreduct]
ReductMask2=15
AutoreductEnable=true
AutoreductValue=45
AutoreductIntervalValue=1441
TrayFont=-11|400|0|0|1|Segoe UI
";
        let settings = Settings::parse(text);
        assert_eq!(settings.reduct_mask, 0x0F);
        assert!(settings.autoreduct_enable);
        assert_eq!(settings.autoreduct_value, 45);
        // 越界值按原版 clamp 到 1..=1440
        assert_eq!(settings.autoreduct_interval_value, 1440);
        // 未解析的键要保留
        assert_eq!(settings.extras.len(), 1);
        assert_eq!(settings.extras[0].0, "TrayFont");
    }

    #[test]
    fn roundtrip_keeps_all_known_keys() {
        let settings = Settings {
            reduct_mask: 0x2B,
            smart_enabled: true,
            smart_seconds: 120,
            pause_fullscreen: true,
            tray_color_bg: 12345,
            is_show_warning_confirmation: false,
            statistic_last_reduct: 1_700_000_000,
            extras: vec![("TrayFont".into(), "-11|400".into())],
            ..Settings::default()
        };

        let restored = Settings::parse(&settings.render());
        assert_eq!(restored, settings);
        assert_eq!(restored.reduct_mask, 0x2B);
        assert_eq!(restored.tray_color_bg, 12345);
        assert!(!restored.is_show_warning_confirmation);
        assert_eq!(restored.statistic_last_reduct, 1_700_000_000);
        assert_eq!(restored.extras, settings.extras);
    }

    #[test]
    fn failed_replace_preserves_old_config_and_removes_temp_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE_NAME);
        let mut settings = Settings::default();
        settings.save(&path).unwrap();
        let old = settings.clone();
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        settings.always_on_top = true;
        assert!(settings.save(&path).is_err());
        drop(lock);
        assert_eq!(Settings::load(&path), old);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
    }

    #[test]
    fn memgo_prefers_its_own_settings_and_preserves_legacy_file() {
        let dir = std::env::temp_dir().join(format!("memgo-config-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join(CONFIG_FILE_NAME);
        let legacy = dir.join(LEGACY_CONFIG);
        let old = "[memreduct]\nAutoreductValue=63\n";
        std::fs::write(&legacy, old).unwrap();
        let mut settings = load_preferred(&path, &legacy);
        assert_eq!(settings.autoreduct_value, 63);
        settings.autoreduct_value = 81;
        settings.save(&path).unwrap();
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .starts_with("[memgo]")
        );
        assert_eq!(load_preferred(&path, &legacy).autoreduct_value, 81);
        assert_eq!(std::fs::read_to_string(&legacy).unwrap(), old);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(legacy).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn ignores_retired_updater_setting() {
        let settings = Settings::parse("[memreduct]\nCheckUpdates=true\nTrayFont=Custom\n");
        let output = settings.render();
        assert!(!output.contains("CheckUpdates"));
        assert!(output.contains("TrayFont=Custom"));
    }

    #[test]
    fn ignores_other_sections() {
        let text = "[other]\nKey=1\n[memreduct]\nReductMask2=1\n";
        let settings = Settings::parse(text);
        assert_eq!(settings.reduct_mask, 1);
        assert!(settings.extras.is_empty());
    }

    #[test]
    fn decodes_bom_marked_files() {
        let body = "[memreduct]\nReductMask2=5\n";

        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend_from_slice(body.as_bytes());
        assert_eq!(Settings::parse(&decode(&utf8)).reduct_mask, 5);

        let mut utf16le = vec![0xFF, 0xFE];
        for unit in body.encode_utf16() {
            utf16le.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(Settings::parse(&decode(&utf16le)).reduct_mask, 5);
    }
}
