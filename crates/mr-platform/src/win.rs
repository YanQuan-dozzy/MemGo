//! 其它 Win32 系统集成：开机自启、置顶、唤起已有窗口、打开链接、跳过 UAC 的计划任务。

use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::LOGFONTW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, OSVERSIONINFOW};
use windows::Win32::UI::Controls::Dialogs::{
    CC_FULLOPEN, CC_RGBINIT, CF_FORCEFONTEXIST, CF_INITTOLOGFONTSTRUCT, CF_SCREENFONTS,
    CHOOSECOLORW, CHOOSEFONTW, ChooseColorW, ChooseFontW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG,
    ICON_SMALL, IMAGE_ICON, IsIconic, IsWindowVisible, LR_DEFAULTCOLOR, LoadImageW, SW_HIDE,
    SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW, SetForegroundWindow,
    SetWindowPos, ShowWindow, WM_SETICON,
};
use windows::core::{BOOL, PCWSTR};

/// 独立命名，避免把原版的启动项误判为当前程序。
const AUTORUN_NAME: &str = "MemGo";
const AUTORUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// 计划任务名称
const TASK_NAME: &str = AUTORUN_NAME;

#[link(name = "ntdll")]
unsafe extern "system" {
    /// `GetVersionExW` 会被兼容性清单篡改，内核版本用这个更可靠
    fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
}

fn startup_command() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    let mut command = format!("\"{}\"", exe.display());
    if std::env::args_os().any(|a| a == "-portable" || a == "--portable") {
        command.push_str(" -portable");
    }
    Ok(command)
}

fn schtasks() -> Result<Command, String> {
    let mut buffer = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err("无法获取系统目录".into());
    }
    let dir = std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len]));
    let mut command = Command::new(dir.join("schtasks.exe"));
    command.creation_flags(CREATE_NO_WINDOW.0);
    Ok(command)
}

fn has_run_entry() -> bool {
    let Ok(key) = windows_registry::CURRENT_USER.open(AUTORUN_KEY) else {
        return false;
    };

    key.get_string(AUTORUN_NAME).is_ok()
}

pub fn is_autostart_enabled() -> bool {
    has_run_entry() || is_uac_task_installed()
}

/// 分别返回开机自启状态和是否使用计划任务，只查询一次任务计划程序。
pub fn startup_status() -> (bool, bool) {
    let task = is_uac_task_installed();
    (task || has_run_entry(), task)
}

fn set_run_entry(enable: bool) -> Result<(), String> {
    let run_key = || -> Result<windows_registry::Key, String> {
        windows_registry::CURRENT_USER
            .create(AUTORUN_KEY)
            .map_err(|err| err.to_string())
    };

    if enable {
        let value = startup_command()?;

        run_key()?
            .set_string(AUTORUN_NAME, &value)
            .map_err(|err| format!("写入注册表失败：{err}"))
    } else {
        if has_run_entry() {
            run_key()?
                .remove_value(AUTORUN_NAME)
                .map_err(|err| err.to_string())?;
        }
        Ok(())
    }
}

/// 两种启动方式互斥。移除旧方式失败时，撤回本次变更。
fn switch_startup(
    previous: bool,
    enabled: bool,
    mut set: impl FnMut(bool) -> Result<(), String>,
    clear_other: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if previous != enabled {
        set(enabled)?;
    }
    if let Err(err) = clear_other() {
        if previous != enabled
            && let Err(rollback) = set(previous)
        {
            return Err(format!("{err}，恢复启动项失败：{rollback}"));
        }
        return Err(err);
    }
    Ok(())
}

pub fn set_autostart(enable: bool) -> Result<(), String> {
    switch_startup(has_run_entry(), enable, set_run_entry, || {
        if is_uac_task_installed() {
            remove_uac_task()?;
        }
        Ok(())
    })
}

/// 是否已创建"跳过 UAC"的计划任务
pub fn is_uac_task_installed() -> bool {
    schtasks().is_ok_and(|mut cmd| {
        cmd.args(["/Query", "/TN", TASK_NAME])
            .output()
            .is_ok_and(|output| output.status.success())
    })
}

/// 创建 ONLOGON + 最高权限的计划任务，启动时不再弹 UAC
pub fn install_uac_task() -> Result<(), String> {
    switch_startup(
        is_uac_task_installed(),
        true,
        |enabled| {
            if enabled {
                create_uac_task()
            } else {
                remove_uac_task()
            }
        },
        || set_run_entry(false),
    )
}

fn create_uac_task() -> Result<(), String> {
    let output = schtasks()?
        .args([
            "/Create",
            "/TN",
            TASK_NAME,
            "/TR",
            &startup_command()?,
            "/SC",
            "ONLOGON",
            "/RL",
            "HIGHEST",
            "/F",
        ])
        .output()
        .map_err(|err| format!("调用 schtasks 失败：{err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

pub fn remove_uac_task() -> Result<(), String> {
    let output = schtasks()?
        .args(["/Delete", "/TN", TASK_NAME, "/F"])
        .output()
        .map_err(|err| format!("调用 schtasks 失败：{err}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// 仅打开当前配置所在的本地目录。
pub fn open_config_dir(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    Command::new("explorer.exe").arg(path).spawn().map(|_| ())
}

/// 系统版本 (major, minor, build)
pub fn os_version() -> (u32, u32, u32) {
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };

    unsafe {
        if RtlGetVersion(&mut info) == 0 {
            return (info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber);
        }
    }

    // 查询失败时按 Windows 10 处理（GPUI 本身也只支持 Win10+）
    (10, 0, 0)
}

fn version_at_least(major: u32, minor: u32) -> bool {
    let (current_major, current_minor, _) = os_version();
    (current_major, current_minor) >= (major, minor)
}

/// 是否支持清空注册表缓存（原版标注 win8.1+）
pub fn supports_registry_cache() -> bool {
    version_at_least(6, 3)
}

/// 是否支持合并内存列表（原版标注 win10+）
pub fn supports_combine_memory_lists() -> bool {
    version_at_least(10, 0)
}

/// 打开系统字体对话框，返回原版 `TrayFont` 格式（`高度|字重|斜体|下划线|删除线|字体名`）
///
/// `current` 为当前 ini 里保存的值；用户取消时返回 `None`。
pub fn choose_font(current: &str, owner: isize) -> Option<String> {
    let (height, weight, face) =
        crate::tray::parse_logfont(current).unwrap_or((-11, 700, "Segoe UI".to_string()));

    let mut logfont = LOGFONTW {
        lfHeight: height,
        lfWeight: weight,
        ..Default::default()
    };

    let max_len = logfont.lfFaceName.len() - 1;
    for (slot, unit) in logfont.lfFaceName[..max_len]
        .iter_mut()
        .zip(face.encode_utf16())
    {
        *slot = unit;
    }

    unsafe {
        let mut chooser = CHOOSEFONTW {
            lStructSize: size_of::<CHOOSEFONTW>() as u32,
            hwndOwner: HWND(owner as *mut core::ffi::c_void),
            lpLogFont: &mut logfont,
            Flags: CF_INITTOLOGFONTSTRUCT | CF_FORCEFONTEXIST | CF_SCREENFONTS,
            ..Default::default()
        };

        if !ChooseFontW(&mut chooser).as_bool() {
            return None;
        }
    }

    let end = logfont
        .lfFaceName
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(logfont.lfFaceName.len());
    let face = String::from_utf16_lossy(&logfont.lfFaceName[..end]);

    Some(format!(
        "{}|{}|{}|{}|{}|{}",
        logfont.lfHeight,
        logfont.lfWeight,
        logfont.lfItalic,
        logfont.lfUnderline,
        logfont.lfStrikeOut,
        face
    ))
}

/// 打开系统取色对话框；`owner` 为主窗口 HWND
pub fn choose_color(initial: u32, owner: isize) -> Option<u32> {
    unsafe {
        let mut custom = [COLORREF(0); 16];

        let mut chooser = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: HWND(owner as *mut core::ffi::c_void),
            rgbResult: COLORREF(initial & 0x00FF_FFFF),
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };

        if ChooseColorW(&mut chooser).as_bool() {
            Some(chooser.rgbResult.0 & 0x00FF_FFFF)
        } else {
            None
        }
    }
}

/// 给窗口套上可执行文件里内嵌的图标（资源 id 为 `icon_id`）
///
/// GPUI 建窗口时用的是系统默认图标，必须再发一次 `WM_SETICON`，
/// 任务栏与 Alt+Tab 才会显示程序自己的图标。
pub fn set_window_icon(hwnd: isize, icon_id: u16, scale_factor: f32) {
    unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return;
        };

        let resource = PCWSTR(icon_id as usize as *const u16);
        let window = HWND(hwnd as *mut core::ffi::c_void);

        for (kind, logical_size) in [(ICON_SMALL, 16.), (ICON_BIG, 32.)] {
            let size = (logical_size * scale_factor).round() as i32;
            let Ok(icon) = LoadImageW(
                Some(instance.into()),
                resource,
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            ) else {
                continue;
            };

            let _ = SendMessageW(
                window,
                WM_SETICON,
                Some(WPARAM(kind as usize)),
                Some(LPARAM(icon.0 as isize)),
            );
        }
    }
}

/// 让系统绘制的标题栏与应用主题一致，旧版 Windows 可忽略此属性。
pub fn set_dark_titlebar(hwnd: isize, dark: bool) {
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    let enabled = BOOL::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut core::ffi::c_void),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const enabled).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}

/// 窗口置顶
pub fn set_always_on_top(hwnd: isize, topmost: bool) {
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut core::ffi::c_void),
            Some(if topmost {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            }),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

struct FindContext {
    title: Vec<u16>,
    found: isize,
    require_visible: bool,
}

unsafe extern "system" fn enum_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let context = &mut *(lparam.0 as *mut FindContext);

        if context.require_visible && !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }

        let length = GetWindowTextLengthW(hwnd);
        if length <= 0 || (length as usize) > context.title.len() {
            return BOOL(1);
        }

        let mut buffer = vec![0u16; length as usize + 1];
        let copied = GetWindowTextW(hwnd, &mut buffer);
        if copied <= 0 {
            return BOOL(1);
        }

        let title = &buffer[..copied as usize];
        let expected = &context.title[..context.title.len() - 1];

        if title == expected {
            context.found = hwnd.0 as isize;
            return BOOL(0);
        }

        BOOL(1)
    }
}

/// 按标题查找窗口；`visible_only` 为真时只找当前可见的
pub fn find_window(title: &str, visible_only: bool) -> Option<isize> {
    let mut context = FindContext {
        title: title.encode_utf16().chain(Some(0)).collect(),
        found: 0,
        require_visible: visible_only,
    };

    unsafe {
        let _ = EnumWindows(Some(enum_callback), LPARAM((&raw mut context) as isize));
    }

    (context.found != 0).then_some(context.found)
}

/// 按标题查找可见窗口
pub fn find_window_by_title(title: &str) -> Option<isize> {
    find_window(title, true)
}

/// 切换窗口显示状态（原版托盘左键 / 菜单「显示」的行为）
pub fn toggle_window_by_title(title: &str) {
    if let Some(handle) = find_window(title, false) {
        toggle_window(handle);
    }
}

pub fn hide_window(handle: isize) {
    unsafe {
        let _ = ShowWindow(HWND(handle as *mut _), SW_HIDE);
    }
}

pub fn toggle_window(handle: isize) {
    if window_visible(handle) {
        hide_window(handle);
    } else {
        activate_window(handle);
    }
}

/// 找已有实例的主窗口并激活（单实例被拦下时使用；隐藏状态也能拉出来）
pub fn activate_window_by_title(title: &str) -> bool {
    let Some(found) = find_window(title, false) else {
        return false;
    };

    activate_window(found);
    true
}

pub fn activate_window(handle: isize) {
    unsafe {
        let hwnd = HWND(handle as *mut _);
        // 已最大化的窗口从托盘恢复时保持最大化。
        let command = if IsIconic(hwnd).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindow(hwnd, command);
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn system_is_chinese() -> bool {
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 4 }
}

pub fn window_visible(handle: isize) -> bool {
    let hwnd = HWND(handle as *mut _);
    unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Import,
    Export,
    Report,
}

/// 文件对话框只选择路径，取消与系统错误分开处理。
pub fn choose_file(owner: isize, action: FileAction) -> Result<Option<std::path::PathBuf>, String> {
    use windows::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST,
        OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    use windows::core::{PWSTR, w};
    let mut file = vec![0u16; 32768];
    let (name, filter, extension) = match action {
        FileAction::Report => ("MemGo-report.csv", w!("CSV (*.csv)\0*.csv\0"), w!("csv")),
        _ => ("MemGo-backup.ini", w!("INI (*.ini)\0*.ini\0"), w!("ini")),
    };
    let open = action == FileAction::Import;
    if !open {
        for (slot, unit) in file.iter_mut().zip(name.encode_utf16()) {
            *slot = unit;
        }
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: HWND(owner as *mut _),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrFilter: filter,
        nFilterIndex: 1,
        lpstrDefExt: extension,
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if open {
                OFN_FILEMUSTEXIST
            } else {
                OFN_OVERWRITEPROMPT
            },
        ..Default::default()
    };
    let ok = unsafe {
        if open {
            GetOpenFileNameW(&mut dialog)
        } else {
            GetSaveFileNameW(&mut dialog)
        }
    };
    if !ok.as_bool() {
        let code = unsafe { CommDlgExtendedError() }.0;
        return if code == 0 {
            Ok(None)
        } else {
            Err(format!("Win32 0x{code:X}"))
        };
    }
    let len = file.iter().position(|&x| x == 0).unwrap_or(file.len());
    Ok(Some(std::ffi::OsString::from_wide(&file[..len]).into()))
}

/// Shell 可识别演示和独占全屏，窗口边界补充无边框全屏游戏和视频。
pub fn fullscreen_active() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::Shell::{
        QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect,
    };
    unsafe {
        if matches!(
            SHQueryUserNotificationState(),
            Ok(QUNS_PRESENTATION_MODE | QUNS_RUNNING_D3D_FULL_SCREEN)
        ) {
            return true;
        }
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() || hwnd == GetDesktopWindow() || hwnd == GetShellWindow() {
            return false;
        }
        let mut class = [0; 64];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        if matches!(
            String::from_utf16_lossy(&class[..len]).as_str(),
            "WorkerW" | "Progman" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        let mut rect = RECT::default();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        GetWindowRect(hwnd, &mut rect).is_ok()
            && GetMonitorInfoW(monitor, &mut info).as_bool()
            && rect.left <= info.rcMonitor.left
            && rect.right >= info.rcMonitor.right
            && rect.top <= info.rcMonitor.top
            && rect.bottom >= info.rcMonitor.bottom
    }
}

pub fn local_timestamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

#[cfg(test)]
mod tests {
    use super::{os_version, supports_combine_memory_lists, supports_registry_cache};

    #[test]
    fn detects_windows_version() {
        let (major, minor, build) = os_version();
        // 本机必然是 Windows Vista 以上，且 RtlGetVersion 不应返回 0.0
        assert!(major >= 6, "unexpected version {major}.{minor}.{build}");
        // 注册表缓存要求 8.1+，合并内存列表要求 10+，都是单调的
        if supports_combine_memory_lists() {
            assert!(supports_registry_cache());
        }
    }

    #[test]
    fn startup_switch_rolls_back_when_previous_registration_cannot_be_removed() {
        let mut changes = Vec::new();
        let result = super::switch_startup(
            false,
            true,
            |enabled| {
                changes.push(enabled);
                Ok(())
            },
            || Err("denied".into()),
        );
        assert_eq!(result, Err("denied".into()));
        assert_eq!(changes, [true, false]);
    }

    #[test]
    fn startup_switch_preserves_original_on_install_failure() {
        let result = super::switch_startup(
            false,
            true,
            |_| Err("failed".into()),
            || panic!("不应删除原启动项"),
        );
        assert!(result.is_err());
    }
}
