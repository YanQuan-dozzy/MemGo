//! 托盘图标、右键菜单与气泡通知。
//!
//! 托盘运行在独立线程，自带消息泵；所有事件通过回调交给调用方。
//! 菜单结构对齐原版：显示 / 清理 / 内存区域 / 自动清理阈值 / 自动清理间隔 / 设置 / 使用指南 / 关于 / 退出。

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;

use uuid::Uuid;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    NIF_GUID, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, HICON, IDC_ARROW, IsWindow,
    LoadCursorW, MENU_ITEM_FLAGS, MF_CHECKED, MF_DISABLED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SendMessageTimeoutW, SetForegroundWindow, TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu,
    TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY, WM_LBUTTONUP,
    WM_MBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASS_STYLES, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{GUID, PCWSTR, w};

use crate::icon;

/// 托盘回调给 UI 的事件
#[derive(Clone, Debug)]
pub enum TrayEvent {
    /// 显示/激活主窗口
    Show,
    HotkeyFailed,
    HotkeyClean,
    /// 按当前勾选的区域清理
    Clean,
    /// 勾选/取消某个清理区域
    ToggleRegion(u32),
    /// 设定自动清理阈值并启用
    SetThreshold(u32),
    /// 设定自动清理间隔（分钟）并启用
    SetInterval(u32),
    /// 关闭自动清理阈值
    DisableThreshold,
    /// 关闭自动清理间隔
    DisableInterval,
    /// 打开设置
    Settings,
    /// 打开本地使用指南
    Guide,
    /// 关于
    About,
    /// 退出
    Exit,
}

/// 单击 / 中键的托盘动作（原版 `TrayActionDc` / `TrayActionMc`）
#[derive(Clone, Copy, Debug)]
pub struct TrayActions {
    pub left: u32,
    pub middle: u32,
}

impl Default for TrayActions {
    fn default() -> Self {
        // 0 = 显示/隐藏窗口，1 = 清理，2 = 任务管理器
        Self { left: 0, middle: 1 }
    }
}

/// 菜单文本（由调用方做本地化）
#[derive(Clone, Debug)]
#[cfg_attr(test, derive(Default))]
pub struct TrayStrings {
    pub show: String,
    pub clean: String,
    pub regions: String,
    pub threshold: String,
    pub interval: String,
    pub settings: String,
    pub guide: String,
    pub about: String,
    pub exit: String,
    pub disable: String,
    /// 8 个清理区域名称，顺序与原版菜单一致
    pub region_names: [String; 8],
    /// 自动清理预设的单位后缀，例如 "%"、" min."
    pub threshold_unit: String,
    pub interval_unit: String,
}

/// 每次弹菜单时读取的快照
#[derive(Clone, Debug)]
#[cfg_attr(test, derive(Default))]
pub struct TrayMenuState {
    pub mask: u32,
    pub elevated: bool,
    pub threshold_enabled: bool,
    pub threshold_value: u32,
    pub interval_enabled: bool,
    pub interval_value: u32,
    pub strings: TrayStrings,
    pub actions: TrayActions,
}

/// 菜单中 8 个清理区域的掩码，顺序与原版一致
const REGION_MASKS: [u32; 8] = [0x01, 0x02, 0x80, 0x10, 0x08, 0x04, 0x40, 0x20];
/// 待机列表 / 已修改页面列表（原版标 * 的两项）
const FREEZE_MASKS: [u32; 2] = [0x08, 0x10];

/// 全局热键。`HotkeyClean` 在原版里是 `MAKEWORD(VK, HOTKEYF)`
#[derive(Clone, Copy, Debug)]
pub struct Hotkey {
    /// Win32 `MOD_*` 组合
    pub modifiers: u32,
    pub virtual_key: u32,
}

impl Hotkey {
    /// 把原版 `HotkeyClean` 的 `MAKEWORD(VK, HOTKEYF)` 转成 Win32 修饰键 + 虚拟键码
    pub fn from_setting(value: u32) -> Self {
        let virtual_key = value & 0x00FF;
        let flags = (value >> 8) & 0x00FF;

        // HOTKEYF_SHIFT=0x1, HOTKEYF_CONTROL=0x2, HOTKEYF_ALT=0x4
        // MOD_ALT=0x1, MOD_CONTROL=0x2, MOD_SHIFT=0x4
        let modifiers = (flags & 0x02) | ((flags & 0x04) >> 2) | ((flags & 0x01) << 2);

        Self {
            modifiers,
            virtual_key,
        }
    }
}

/// 托盘外观与阈值，全部来自 ini 的 `Tray*` 键
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayStyle {
    pub font_family: String,
    /// 负值表示字符高度（与 LOGFONT 一致）
    pub font_height: i32,
    pub font_weight: i32,
    pub text_color: u32,
    pub bg_color: u32,
    pub warning_color: u32,
    pub danger_color: u32,
    pub warning_level: u32,
    pub danger_level: u32,
    /// true：超阈值时换背景色；false：超阈值时换文字色（与原版一致）
    pub change_bg: bool,
    pub show_border: bool,
    pub round_corners: bool,
    pub use_antialiasing: bool,
    pub use_transparency: bool,
}

impl Default for TrayStyle {
    fn default() -> Self {
        Self {
            font_family: "Segoe UI".into(),
            font_height: -22,
            font_weight: 700,
            text_color: 0x00FF_FFFF,
            bg_color: 0x0040_8000,
            warning_color: 0x0040_80FF,
            danger_color: 0x0024_1CEC,
            warning_level: 70,
            danger_level: 90,
            change_bg: true,
            show_border: false,
            round_corners: false,
            use_antialiasing: false,
            use_transparency: false,
        }
    }
}

impl TrayStyle {
    /// 返回 (文字色, 背景色)
    pub fn colors(&self, percent: u32) -> (u32, u32) {
        let danger = percent >= self.danger_level;
        let warning = percent >= self.warning_level;

        if self.change_bg {
            let bg = if danger {
                self.danger_color
            } else if warning {
                self.warning_color
            } else {
                self.bg_color
            };
            (self.text_color, bg)
        } else {
            let fg = if danger {
                self.danger_color
            } else if warning {
                self.warning_color
            } else {
                self.text_color
            };
            (fg, self.bg_color)
        }
    }
}

/// 解析原版 `TrayFont` 的序列化值，形如 `-11|400|0|0|1|Segoe UI`
pub fn parse_logfont(value: &str) -> Option<(i32, i32, String)> {
    let mut parts = value.split('|');
    let height = parts.next()?.trim().parse::<i32>().ok()?;
    let weight = parts.next()?.trim().parse::<i32>().ok()?;

    parts.next();
    parts.next();
    parts.next();

    let face = parts.next().unwrap_or("Segoe UI").trim();
    let face = if face.is_empty() { "Segoe UI" } else { face };

    Some((height, weight, face.to_string()))
}

const WM_TRAY: u32 = WM_APP + 1;
const WM_SET_HOTKEY: u32 = WM_APP + 2;
const HOTKEY_ID: i32 = 0xA1;

const CMD_SHOW: usize = 1;
const CMD_CLEAN: usize = 2;
const CMD_SETTINGS: usize = 3;
const CMD_GUIDE: usize = 4;
const CMD_ABOUT: usize = 5;
const CMD_EXIT: usize = 6;
const CMD_DISABLE_THRESHOLD: usize = 299;
const CMD_DISABLE_INTERVAL: usize = 399;
const CMD_REGION_BASE: usize = 100;
const CMD_THRESHOLD_BASE: usize = 300;
const CMD_INTERVAL_BASE: usize = 400;

static STYLE: OnceLock<Mutex<TrayStyle>> = OnceLock::new();
static MENU: OnceLock<Mutex<TrayMenuState>> = OnceLock::new();
static ON_EVENT: OnceLock<Box<dyn Fn(TrayEvent) + Send + Sync>> = OnceLock::new();

/// 当前托盘正在使用的图标句柄。
///
/// 必须先装上新图标、再销毁旧图标：如果提前销毁，下一次 `CreateIconIndirect`
/// 很可能复用同一地址，Explorer 会认为图标未变化而不重绘。
static CURRENT_ICON: AtomicIsize = AtomicIsize::new(0);
static ICON_PERCENT: AtomicU32 = AtomicU32::new(u32::MAX);

// Explorer 将 GUID 绑定到可执行文件路径。便携版移动目录、调试版和发布版
// 需要各自的标识，同一路径重启或提权时则应沿用原标识。
fn tray_guid() -> GUID {
    static ID: OnceLock<GUID> = OnceLock::new();
    *ID.get_or_init(|| {
        const NAMESPACE: Uuid = Uuid::from_u128(0x72593940_0521_457f_8086_ea019e955018);
        let exe = std::env::current_exe().unwrap_or_default();
        GUID::from_u128(Uuid::new_v5(&NAMESPACE, exe.as_os_str().as_encoded_bytes()).as_u128())
    })
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uFlags: NIF_GUID,
        guidItem: tray_guid(),
        ..Default::default()
    }
}

fn delete_icon(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
    }
}

fn replace_icon(new_icon: isize) {
    let old = CURRENT_ICON.swap(new_icon, Ordering::SeqCst);

    if old != 0 {
        unsafe {
            let _ = DestroyIcon(HICON(old as *mut core::ffi::c_void));
        }
    }
}

fn dispatch(event: TrayEvent) {
    if let Some(callback) = ON_EVENT.get() {
        callback(event);
    }
}

fn menu_snapshot() -> Option<TrayMenuState> {
    MENU.get()
        .and_then(|menu| menu.lock().ok().map(|guard| guard.clone()))
}

fn copy_utf16(dst: &mut [u16], src: &str) {
    let wide: Vec<u16> = src
        .encode_utf16()
        .take(dst.len().saturating_sub(1))
        .collect();
    dst[..wide.len()].copy_from_slice(&wide);
    dst[wide.len()] = 0;
}

/// 原版 `_app_generate_array`：{10,20,...,80} ∪ {value-2 ..= value+2}，去重排序后取前 13 个
fn generate_presets(value: u32, max_value: u32) -> Vec<u32> {
    let mut values: Vec<u32> = (1..=8).map(|i| i * 10).collect();

    let start = if value > 2 { value - 2 } else { 1 };
    for candidate in start..=value + 2 {
        if candidate >= 5 {
            values.push(candidate);
        }
    }

    values.push(value);
    values.sort_unstable();
    values.dedup();
    values.retain(|item| *item <= max_value);
    values.truncate(13);
    values
}

fn item_flags(checked: bool, enabled: bool) -> MENU_ITEM_FLAGS {
    let mut flags = MF_STRING.0;

    if checked {
        flags |= MF_CHECKED.0;
    }

    if !enabled {
        flags |= MF_GRAYED.0 | MF_DISABLED.0;
    }

    MENU_ITEM_FLAGS(flags)
}

fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn show_menu(hwnd: HWND) {
    let Some(state) = menu_snapshot() else { return };
    let strings = &state.strings;

    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };

        let append = |flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
            let wide = to_wide(text);
            let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
        };

        append(item_flags(false, true), CMD_SHOW, &strings.show);
        append(
            item_flags(false, true),
            CMD_CLEAN,
            &format!("{}...", strings.clean),
        );

        // 内存区域子菜单
        let Ok(regions) = CreatePopupMenu() else {
            return;
        };
        {
            for (index, mask) in REGION_MASKS.iter().enumerate() {
                let mut name = strings.region_names[index].clone();
                if FREEZE_MASKS.contains(mask) {
                    name.push('*');
                }

                // 与原版一致：注册表缓存（win8.1+）/ 合并内存列表（win10+）在低版本上置灰
                let supported = if *mask & 0x40 != 0 {
                    crate::win::supports_registry_cache()
                } else if *mask & 0x20 != 0 {
                    crate::win::supports_combine_memory_lists()
                } else {
                    true
                };

                let wide = to_wide(&name);
                let _ = AppendMenuW(
                    regions,
                    item_flags(state.mask & mask != 0, state.elevated && supported),
                    CMD_REGION_BASE + index,
                    PCWSTR(wide.as_ptr()),
                );
            }
        }

        // 自动清理阈值子菜单
        let Ok(threshold) = CreatePopupMenu() else {
            return;
        };
        let threshold_presets = generate_presets(state.threshold_value, 100);
        {
            let wide = to_wide(&strings.disable);
            let _ = AppendMenuW(
                threshold,
                item_flags(!state.threshold_enabled, state.elevated),
                CMD_DISABLE_THRESHOLD,
                PCWSTR(wide.as_ptr()),
            );
            let _ = AppendMenuW(threshold, MF_SEPARATOR, 0, w!(""));

            for (index, value) in threshold_presets.iter().enumerate() {
                let text = format!("{value}{}", strings.threshold_unit);
                let wide = to_wide(&text);
                let _ = AppendMenuW(
                    threshold,
                    item_flags(
                        state.threshold_enabled && state.threshold_value == *value,
                        state.elevated,
                    ),
                    CMD_THRESHOLD_BASE + index,
                    PCWSTR(wide.as_ptr()),
                );
            }
        }

        // 自动清理间隔子菜单
        let Ok(interval) = CreatePopupMenu() else {
            return;
        };
        let interval_presets = generate_presets(state.interval_value, 1440);
        {
            let wide = to_wide(&strings.disable);
            let _ = AppendMenuW(
                interval,
                item_flags(!state.interval_enabled, state.elevated),
                CMD_DISABLE_INTERVAL,
                PCWSTR(wide.as_ptr()),
            );
            let _ = AppendMenuW(interval, MF_SEPARATOR, 0, w!(""));

            for (index, value) in interval_presets.iter().enumerate() {
                let text = format!("{value}{}", strings.interval_unit);
                let wide = to_wide(&text);
                let _ = AppendMenuW(
                    interval,
                    item_flags(
                        state.interval_enabled && state.interval_value == *value,
                        state.elevated,
                    ),
                    CMD_INTERVAL_BASE + index,
                    PCWSTR(wide.as_ptr()),
                );
            }
        }

        let wide = to_wide(&strings.regions);
        let _ = AppendMenuW(
            menu,
            windows::Win32::UI::WindowsAndMessaging::MF_POPUP | MF_STRING,
            regions.0 as usize,
            PCWSTR(wide.as_ptr()),
        );

        let wide = to_wide(&strings.threshold);
        let _ = AppendMenuW(
            menu,
            windows::Win32::UI::WindowsAndMessaging::MF_POPUP | MF_STRING,
            threshold.0 as usize,
            PCWSTR(wide.as_ptr()),
        );

        let wide = to_wide(&strings.interval);
        let _ = AppendMenuW(
            menu,
            windows::Win32::UI::WindowsAndMessaging::MF_POPUP | MF_STRING,
            interval.0 as usize,
            PCWSTR(wide.as_ptr()),
        );

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));

        append(item_flags(false, true), CMD_SETTINGS, &strings.settings);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
        append(item_flags(false, true), CMD_GUIDE, &strings.guide);
        append(item_flags(false, true), CMD_ABOUT, &strings.about);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
        append(item_flags(false, true), CMD_EXIT, &strings.exit);

        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);

        // 不先置前台，点击菜单外部无法关闭
        let _ = SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_RETURNCMD,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);

        let id = command.0 as usize;

        let event = match id {
            CMD_SHOW => Some(TrayEvent::Show),
            CMD_CLEAN => Some(TrayEvent::Clean),
            CMD_SETTINGS => Some(TrayEvent::Settings),
            CMD_GUIDE => Some(TrayEvent::Guide),
            CMD_ABOUT => Some(TrayEvent::About),
            CMD_EXIT => Some(TrayEvent::Exit),
            CMD_DISABLE_THRESHOLD => Some(TrayEvent::DisableThreshold),
            CMD_DISABLE_INTERVAL => Some(TrayEvent::DisableInterval),
            _ => None,
        };

        let event = event.or_else(|| {
            if (CMD_REGION_BASE..CMD_REGION_BASE + 8).contains(&id) {
                Some(TrayEvent::ToggleRegion(REGION_MASKS[id - CMD_REGION_BASE]))
            } else if (CMD_THRESHOLD_BASE..CMD_THRESHOLD_BASE + threshold_presets.len())
                .contains(&id)
            {
                Some(TrayEvent::SetThreshold(
                    threshold_presets[id - CMD_THRESHOLD_BASE],
                ))
            } else if (CMD_INTERVAL_BASE..CMD_INTERVAL_BASE + interval_presets.len()).contains(&id)
            {
                Some(TrayEvent::SetInterval(
                    interval_presets[id - CMD_INTERVAL_BASE],
                ))
            } else {
                None
            }
        });

        if let Some(event) = event {
            dispatch(event);
        }
    }
}

fn run_action(action: u32) {
    match action {
        1 => dispatch(TrayEvent::Clean),
        2 => {
            let _ = std::process::Command::new("taskmgr.exe").spawn();
        }
        _ => dispatch(TrayEvent::Show),
    }
}

// RegisterHotKey 必须在拥有托盘 HWND 的线程上执行。
fn bind_hotkey(hwnd: HWND, hotkey: Option<Hotkey>) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
        if let Some(key) = hotkey
            && RegisterHotKey(
                Some(hwnd),
                HOTKEY_ID,
                HOT_KEY_MODIFIERS(key.modifiers) | MOD_NOREPEAT,
                key.virtual_key,
            )
            .is_err()
        {
            dispatch(TrayEvent::HotkeyFailed);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            match lparam.0 as u32 {
                WM_LBUTTONUP => {
                    let action = menu_snapshot().map(|state| state.actions.left).unwrap_or(0);
                    run_action(action);
                }
                WM_MBUTTONUP => {
                    let action = menu_snapshot()
                        .map(|state| state.actions.middle)
                        .unwrap_or(1);
                    run_action(action);
                }
                WM_RBUTTONUP => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_SET_HOTKEY => {
            bind_hotkey(
                hwnd,
                (wparam.0 != 0).then(|| Hotkey::from_setting(wparam.0 as u32)),
            );
            LRESULT(0)
        }
        WM_HOTKEY if wparam.0 == HOTKEY_ID as usize => {
            dispatch(TrayEvent::HotkeyClean);
            LRESULT(0)
        }
        // WM_CLOSE 由 DefWindowProcW 销毁窗口。注销或关机时同样走 WM_DESTROY。
        WM_ENDSESSION if wparam.0 != 0 => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            delete_icon(hwnd);
            unsafe {
                let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
            }
            replace_icon(0);
            ICON_PERCENT.store(u32::MAX, Ordering::Relaxed);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// 托盘句柄：可在任意线程调用 `update` / `update_menu` / `notify` / `shutdown`
#[derive(Clone, Copy)]
pub struct Tray {
    hwnd: isize,
}

impl Tray {
    /// 启动托盘线程；`NIM_ADD` 失败时返回 `None`
    pub fn start<F>(
        style: TrayStyle,
        hotkey: Option<Hotkey>,
        menu: TrayMenuState,
        on_event: F,
    ) -> Option<Tray>
    where
        F: Fn(TrayEvent) + Send + Sync + 'static,
    {
        let _ = STYLE.set(Mutex::new(style));
        let _ = MENU.set(Mutex::new(menu));
        let _ = ON_EVENT.set(Box::new(on_event));

        // 零容量通道保证超时后不会留下无人接管的托盘窗口。
        let (ready_tx, ready_rx) = mpsc::sync_channel::<isize>(0);

        std::thread::Builder::new()
            .name("mr-tray".into())
            .spawn(move || unsafe {
                let instance = match GetModuleHandleW(None) {
                    Ok(instance) => instance,
                    Err(_) => return,
                };
                let class_name = w!("MemGoTrayWindow");

                let window_class = WNDCLASSW {
                    style: WNDCLASS_STYLES(0),
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: instance.into(),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    lpszClassName: class_name,
                    ..Default::default()
                };
                RegisterClassW(&window_class);

                let hwnd = match CreateWindowExW(
                    Default::default(),
                    class_name,
                    w!("MemGo.Tray"),
                    WS_OVERLAPPED,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(instance.into()),
                    None,
                ) {
                    Ok(hwnd) => hwnd,
                    Err(_) => return,
                };

                let placeholder = STYLE
                    .get()
                    .and_then(|style| style.lock().ok().map(|guard| guard.clone()))
                    .unwrap_or_default();
                let icon = icon::render(
                    "--",
                    &placeholder,
                    placeholder.text_color,
                    placeholder.bg_color,
                );

                let mut data = icon_data(hwnd);
                data.uFlags |= NIF_ICON | NIF_MESSAGE | NIF_TIP;
                data.uCallbackMessage = WM_TRAY;
                data.hIcon = icon.unwrap_or_default();
                copy_utf16(&mut data.szTip, "MemGo");

                // 已取得单实例锁，只移除本程序上次异常退出留下的同一项。
                delete_icon(hwnd);
                replace_icon(data.hIcon.0 as isize);
                if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                    let _ = DestroyWindow(hwnd);
                    return;
                }

                bind_hotkey(hwnd, hotkey);
                if ready_tx.send(hwnd.0 as isize).is_err() {
                    let _ = DestroyWindow(hwnd);
                    return;
                }

                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            })
            .ok()?;

        let hwnd = ready_rx.recv_timeout(Duration::from_secs(3)).ok()?;
        Some(Tray { hwnd })
    }

    fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut core::ffi::c_void)
    }

    /// 刷新托盘图标上的百分比与提示文字
    pub fn update(&self, percent: u32, tip: &str) {
        // 小数位或其他指标变化只需刷新提示，不必每秒创建一套 GDI 对象。
        let mut data = icon_data(self.hwnd());
        data.uFlags |= NIF_TIP;
        copy_utf16(&mut data.szTip, tip);
        if ICON_PERCENT.load(Ordering::Relaxed) == percent
            && unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool()
        {
            return;
        }

        let Some(mut style) = STYLE
            .get()
            .and_then(|style| style.lock().ok().map(|guard| guard.clone()))
        else {
            return;
        };

        let (text_color, bg_color) = style.colors(percent);
        if style.change_bg && (percent >= style.warning_level || percent >= style.danger_level) {
            style.use_transparency = false;
        }

        let Some(icon) = icon::render(&percent.to_string(), &style, text_color, bg_color) else {
            return;
        };

        data.uFlags |= NIF_ICON;
        data.hIcon = icon;
        unsafe {
            if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                // Explorer 重启会丢失注册，即使占用率没变也要恢复图标和鼠标回调。
                data.uFlags |= NIF_MESSAGE;
                data.uCallbackMessage = WM_TRAY;
                if !IsWindow(Some(data.hWnd)).as_bool()
                    || !Shell_NotifyIconW(NIM_ADD, &data).as_bool()
                {
                    let _ = DestroyIcon(icon);
                    return;
                }
            }
        }

        // 装上新的之后再释放旧的，避免句柄地址复用导致 Explorer 不重绘
        ICON_PERCENT.store(percent, Ordering::Relaxed);
        replace_icon(icon.0 as isize);
    }

    pub fn update_hotkey(&self, value: Option<u32>) {
        unsafe {
            let _ = PostMessageW(
                Some(self.hwnd()),
                WM_SET_HOTKEY,
                WPARAM(value.unwrap_or(0) as usize),
                LPARAM(0),
            );
        }
    }

    /// 更新下次弹菜单时使用的状态与文案
    pub fn update_menu(&self, menu: TrayMenuState) {
        if let Some(state) = MENU.get()
            && let Ok(mut guard) = state.lock()
        {
            *guard = menu;
        }
    }

    /// 热更新托盘外观（颜色/阈值/字体等），无需重启
    pub fn update_style(&self, style: TrayStyle) {
        if let Some(state) = STYLE.get()
            && let Ok(mut guard) = state.lock()
            && *guard != style
        {
            *guard = style;
            ICON_PERCENT.store(u32::MAX, Ordering::Relaxed);
        }
    }

    /// 弹出气泡通知
    pub fn notify(&self, title: &str, text: &str, sound: bool) {
        let mut data = icon_data(self.hwnd());
        data.uFlags |= NIF_INFO;
        data.dwInfoFlags = if sound {
            NIIF_INFO
        } else {
            NIIF_INFO | NIIF_NOSOUND
        };

        copy_utf16(&mut data.szInfoTitle, title);
        copy_utf16(&mut data.szInfo, text);

        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    /// 同步等待 WM_DESTROY 删除图标，避免进程先于托盘线程退出。
    pub fn shutdown(&self) {
        let closed = unsafe {
            SendMessageTimeoutW(
                self.hwnd(),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
                SMTO_BLOCK | SMTO_ABORTIFHUNG,
                2000,
                None,
            )
        };
        if closed.0 == 0 {
            // 托盘线程无响应时，直接请求 Explorer 移除图标。
            delete_icon(self.hwnd());
        }
    }
}

/// 供内部使用：把 `u32` 的 `RGB()` 值转成 `COLORREF`
pub(crate) fn color_ref(value: u32) -> COLORREF {
    COLORREF(value & 0x00FF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_identity_survives_window_changes() {
        let old = icon_data(HWND(1usize as _));
        let new = icon_data(HWND(2usize as _));
        assert!(old.uFlags.contains(NIF_GUID) && new.uFlags.contains(NIF_GUID));
        assert_ne!(old.guidItem, GUID::zeroed());
        assert_eq!(old.guidItem, new.guidItem);
    }

    #[test]
    #[ignore = "需要 Windows Explorer，会短暂显示测试程序的托盘图标"]
    fn tray_shutdown_removes_icon_before_returning() {
        for _ in 0..3 {
            let tray = Tray::start(TrayStyle::default(), None, TrayMenuState::default(), |_| {})
                .expect("创建托盘");
            tray.update(50, "MemGo tray test");
            let data = icon_data(tray.hwnd());
            // 只删除测试进程的注册，模拟 Explorer 重启。
            let removed = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) }.as_bool();
            tray.update(50, "MemGo tray test");
            let present = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool();
            tray.shutdown();
            assert!(removed);
            assert!(present);
            assert!(!unsafe { IsWindow(Some(data.hWnd)) }.as_bool());
            assert!(!unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool());
            assert_eq!(CURRENT_ICON.load(Ordering::SeqCst), 0);
        }
    }

    #[test]
    fn decodes_original_hotkey_value() {
        let hotkey = Hotkey::from_setting(624);
        assert_eq!(hotkey.virtual_key, 0x70);
        assert_eq!(hotkey.modifiers, 0x02);
    }

    #[test]
    fn maps_all_hotkeyf_flags() {
        let hotkey = Hotkey::from_setting((0x07 << 8) | 0x41);
        assert_eq!(hotkey.virtual_key, 0x41);
        assert_eq!(hotkey.modifiers, 0x07);
    }

    #[test]
    fn tray_style_thresholds_pick_expected_colors() {
        let style = TrayStyle {
            warning_level: 70,
            danger_level: 90,
            change_bg: true,
            ..TrayStyle::default()
        };

        assert_eq!(style.colors(10).1, style.bg_color);
        assert_eq!(style.colors(75).1, style.warning_color);
        assert_eq!(style.colors(95).1, style.danger_color);
    }

    #[test]
    fn parses_logfont_value() {
        let (height, weight, face) = parse_logfont("-11|400|0|0|1|Microsoft YaHei UI").unwrap();
        assert_eq!(height, -11);
        assert_eq!(weight, 400);
        assert_eq!(face, "Microsoft YaHei UI");
    }

    #[test]
    fn generates_presets_like_original() {
        let presets = generate_presets(30, 99);
        assert!(presets.contains(&10));
        assert!(presets.contains(&30));
        assert!(presets.contains(&32));
        assert!(presets.contains(&80));
        assert!(presets.len() <= 13);

        for value in [0, 1, 4, 99, 100] {
            assert!(generate_presets(value, 100).contains(&value));
        }
        let presets = generate_presets(1440, 1440);
        assert_eq!(*presets.last().unwrap(), 1440);
    }
}
