//! 主界面与设置界面。
//!
//! 对齐原版：菜单栏、三组内存指标、分裂式清理按钮、5 页设置、确认对话框、关于。

use crate::{CleanTrigger, PressureWatch, WINDOW_TITLE, tray_tip};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use async_channel::Sender;
use gpui::{
    Context, FontWeight, IntoElement, Keystroke, MouseButton, ParentElement, Render, Rgba,
    SharedString, Styled, Window, div, prelude::*, px, relative, rgb, rgba,
};
use mr_core::{
    CleanReport, MemorySnapshot, REGION_ALL, REGION_COMBINE_LISTS, REGION_FREEZES,
    REGION_REGISTRY_CACHE, REGIONS, RegionInfo, RegionMask, Settings, format_bytes,
};
use mr_platform::win;
use mr_platform::{
    Tray, TrayActions, TrayEvent, TrayMenuState, TrayStrings, TrayStyle, parse_logfont,
};

use crate::i18n::{ACTION_CLEAN, ACTION_SHOW, ACTION_TASKMGR, Lang, Strings};
use crate::theme::{Palette, palette};

/// 配置里的语言字符串 → 具体语言
trait SettingsLang {
    fn lang(&self) -> Lang;
}

impl SettingsLang for Settings {
    fn lang(&self) -> Lang {
        Lang::resolve(&self.language)
    }
}

pub enum Msg {
    Sample(MemorySnapshot, Instant),
    Cleaned(CleanReport),
    Processes(Result<Vec<mr_core::processes::ProcessUsage>, String>),
    ElevationFinished(Result<(), String>),
    Tray(TrayEvent),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Success,
    Warn,
    Danger,
}

impl Tone {
    fn color(self, pal: &Palette) -> Rgba {
        match self {
            Tone::Normal => rgb(pal.muted),
            Tone::Success => rgb(pal.accent),
            Tone::Warn => rgb(pal.warning),
            Tone::Danger => rgb(pal.danger),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    File,
    View,
    Settings,
    Help,
}

const MENU_BUTTON_WIDTH: f32 = 60.;
impl Menu {
    fn width(self) -> f32 {
        if self == Self::Settings { 332. } else { 224. }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    General,
    Memory,
    Appearance,
    Tray,
    Advanced,
}

const PAGES: [Page; 5] = [
    Page::General,
    Page::Memory,
    Page::Appearance,
    Page::Tray,
    Page::Advanced,
];

/// 确认对话框的类型
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    /// 清理前确认（原版 `IsShowReductConfirmation`）
    Clean(RegionMask),
    /// 启用待机/已修改列表前的警告（原版 `IsShowWarningConfirmation`）
    Warning(RegionMask),
    /// 恢复默认设置
    Reset,
    Import,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Info {
    About,
    Guide,
    Trend,
    History,
    Processes,
    Daily,
}

/// 界面临时状态
#[derive(Default)]
struct Ui {
    edit: Option<Edit>,
    pub menu: Option<Menu>,
    pub regions_popup: bool,
    pub page: Option<Page>,
    info: Option<Info>,
    pub confirm: Option<Confirm>,
    pub confirm_dont_ask: bool,
    pending_import: Option<Settings>,
    /// 三个指标分组的折叠状态（原版每组右上角的 ^）
    pub collapsed: [bool; 3],
    pub hwnd: Option<isize>,
    title_dark: Option<bool>,
}

pub struct State {
    snapshot: MemorySnapshot,
    monitor: monitor::Monitor,
    daily: Option<Result<daily::Report, String>>,
    daily_task: Option<gpui::Task<()>>,
    pressure: PressureWatch,
    ranking: desktop::Ranking,
    widget: Option<gpui::WindowHandle<desktop::Widget>>,
    widget_opening: bool,
    settings: Settings,
    config_path: PathBuf,
    elevated: bool,
    elevating: bool,
    running: Option<(RegionMask, CleanTrigger)>,
    hotkey: Option<u32>,
    hotkey_failed: bool,
    status: SharedString,
    tone: Tone,
    tray: Option<Tray>,
    tx: Sender<Msg>,
    ui: Ui,
    autostart: bool,
    /// 首次渲染时应用置顶
    pending_topmost: bool,
    /// 根节点焦点（用于 F2 / Esc 快捷键）
    focus: gpui::FocusHandle,
    focus_applied: bool,
    /// 系统是否支持清空注册表缓存（win8.1+）
    supports_registry: bool,
    /// 系统是否支持合并内存列表（win10+）
    supports_combine: bool,
}

/// 把 ini 的 `Tray*` 键翻译成托盘外观
pub fn tray_style_for(settings: &Settings) -> TrayStyle {
    let mut style = TrayStyle {
        text_color: settings.tray_color_text,
        bg_color: settings.tray_color_bg,
        warning_color: settings.tray_color_warning,
        danger_color: settings.tray_color_danger,
        warning_level: settings.tray_level_warning,
        danger_level: settings.tray_level_danger,
        change_bg: settings.tray_change_bg,
        show_border: settings.tray_show_border,
        round_corners: settings.tray_round_corners,
        use_antialiasing: settings.tray_use_antialiasing,
        use_transparency: settings.tray_use_transparency,
        ..TrayStyle::default()
    };

    let font = settings
        .extras
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("TrayFont"))
        .map(|(_, value)| value.as_str());

    if let Some((height, weight, face)) = font.and_then(parse_logfont) {
        style.font_height = -(height.saturating_abs().clamp(8, 20) * 2);
        style.font_weight = weight;
        style.font_family = face;
    }

    style
}

/// 托盘菜单文案（本地化）
pub fn tray_strings_for(strings: &Strings) -> TrayStrings {
    let mut region_names: [String; 8] = Default::default();
    for (index, name) in strings.region_names.iter().enumerate() {
        region_names[index] = (*name).to_string();
    }

    TrayStrings {
        show: strings.show_window.to_string(),
        clean: strings.clean.to_string(),
        regions: strings.tray_regions.to_string(),
        threshold: strings.tray_threshold.to_string(),
        interval: strings.tray_interval.to_string(),
        settings: strings.settings_item.to_string(),
        guide: strings.guide.to_string(),
        about: strings.about.to_string(),
        exit: strings.exit.to_string(),
        disable: if strings.is_zh {
            "关闭".into()
        } else {
            "Disable".into()
        },
        region_names,
        threshold_unit: "%".into(),
        interval_unit: if strings.is_zh {
            " 分钟".into()
        } else {
            " min.".into()
        },
    }
}

impl State {
    pub fn new(
        settings: Settings,
        config_path: PathBuf,
        elevated: bool,
        autostart: bool,
        tray: Option<Tray>,
        tx: Sender<Msg>,
        cx: &mut Context<Self>,
    ) -> Self {
        let strings = settings.lang().strings();
        let pending_topmost = settings.always_on_top;
        let hotkey = (settings.hotkey_clean_enable && elevated).then_some(settings.hotkey_clean);

        Self {
            snapshot: MemorySnapshot::sample(),
            monitor: monitor::Monitor::default(),
            daily: None,
            daily_task: None,
            pressure: PressureWatch::from_last_run(
                settings.statistic_last_reduct,
                unix_now(),
                Instant::now(),
            ),
            ranking: desktop::Ranking::default(),
            widget: None,
            widget_opening: false,
            status: strings.status_ready.into(),
            tone: Tone::Normal,
            hotkey,
            hotkey_failed: false,
            settings,
            config_path,
            elevated,
            elevating: false,
            running: None,
            tray,
            tx,
            ui: Ui::default(),
            autostart,
            pending_topmost,
            focus: cx.focus_handle(),
            focus_applied: false,
            supports_registry: win::supports_registry_cache(),
            supports_combine: win::supports_combine_memory_lists(),
        }
    }

    fn strings(&self) -> &'static Strings {
        self.settings.lang().strings()
    }

    fn palette(&self) -> &'static Palette {
        palette(self.settings.use_dark_theme)
    }

    fn menu_state(&self) -> TrayMenuState {
        TrayMenuState {
            mask: self.settings.reduct_mask,
            elevated: self.elevated,
            threshold_enabled: self.settings.autoreduct_enable,
            threshold_value: self.settings.autoreduct_value,
            interval_enabled: self.settings.autoreduct_interval_enable,
            interval_value: self.settings.autoreduct_interval_value,
            strings: tray_strings_for(self.strings()),
            actions: TrayActions {
                left: self.settings.tray_action_dc,
                middle: self.settings.tray_action_mc,
            },
        }
    }

    fn save_settings(&mut self) {
        if let Err(err) = self.settings.save(&self.config_path) {
            self.status = format!("{}{}", self.strings().status_saved_error, err).into();
            self.tone = Tone::Danger;
        }
    }

    /// 保存配置并同步托盘（外观 + 菜单）
    fn persist(&mut self, cx: &mut Context<Self>) {
        self.save_settings();
        self.sync_tray(cx);
    }

    fn sync_tray(&mut self, cx: &mut Context<Self>) {
        if let Some(tray) = self.tray {
            tray.update_style(tray_style_for(&self.settings));
            tray.update_menu(self.menu_state());
            let hotkey = (self.settings.hotkey_clean_enable && self.elevated)
                .then_some(self.settings.hotkey_clean);
            if self.hotkey != hotkey {
                self.hotkey = hotkey;
                self.hotkey_failed = false;
                tray.update_hotkey(hotkey);
            }
        }

        cx.notify();
    }

    pub fn handle(&mut self, msg: Msg, cx: &mut Context<Self>) {
        match msg {
            Msg::Sample(snapshot, sampled_at) => {
                if sampled_at.elapsed() >= Duration::from_secs(2) {
                    self.pressure.streak = None;
                    return;
                }
                self.snapshot = snapshot;
                self.monitor.sample(&snapshot);
                self.update_widget(cx);
                let visible = self.ui.hwnd.is_none_or(win::window_visible);
                if self.ui.info == Some(Info::Processes) && visible {
                    self.refresh_processes(false, cx);
                }
                if let Some(tray) = self.tray {
                    tray.update(
                        snapshot.physical_percent(),
                        &tray_tip(&snapshot, self.strings()),
                    );
                }
                // 采样线程只传数据。每次按当前设置判断，避免修改后仍使用启动时的规则。
                let can_run = self.elevated && !self.busy() && self.ui.confirm.is_none();
                if let Some((mask, trigger)) = self.pressure.evaluate(
                    &self.settings,
                    can_run,
                    &snapshot,
                    sampled_at,
                    win::fullscreen_active,
                ) {
                    self.start_clean(mask, trigger, cx);
                }
                // 设置和静态对话框不显示实时指标，继续采样但无需每秒重绘。
                if !visible
                    || (self.ui.info != Some(Info::Trend)
                        && (self.ui.page.is_some() || self.ui.info.is_some()))
                {
                    return;
                }
            }
            Msg::Processes(result) => {
                self.ranking.pending = false;
                if self.ui.info == Some(Info::Processes) {
                    self.ranking.rows = Some(result);
                }
            }
            Msg::Cleaned(report) => {
                let Some((mask, trigger)) = self.running.take() else {
                    return;
                };
                self.snapshot = report.after;

                // 原版每次清理都会把时间写进 StatisticLastReduct
                self.settings.statistic_last_reduct = unix_now();
                self.pressure.cleaned(Instant::now());
                let record = self
                    .monitor
                    .record(win::local_timestamp(), mask, trigger, report);
                let strings = self.settings.lang().strings();

                if record.report.all_ok() {
                    self.status = record.status(strings).into();
                    self.tone = Tone::Success;
                } else {
                    self.status = strings.status_failed(&record.failures(strings)).into();
                    self.tone = Tone::Warn;
                }

                if self.settings.log_clean_results {
                    match Self::write_log(&self.config_path, record) {
                        Ok(()) if self.ui.info == Some(Info::Daily) => self.show_daily(cx),
                        Ok(()) => {}
                        Err(err) => {
                            self.status = format!(
                                "{} · {} {err}",
                                self.status,
                                strings.local("日志写入失败", "Log write failed")
                            )
                            .into();
                            self.tone = Tone::Warn;
                        }
                    }
                }

                if let Some(tray) = self.tray
                    && self.settings.balloon_clean_results
                {
                    tray.notify(
                        self.strings().app_name,
                        &self.status,
                        self.settings.is_notifications_sound,
                    );
                }

                // 只有清理时间改变，无需重建托盘菜单或使图标缓存失效。
                self.save_settings();
            }
            Msg::ElevationFinished(Ok(())) => cx.quit(),
            Msg::ElevationFinished(Err(err)) => {
                self.elevating = false;
                self.status = err.into();
                self.tone = Tone::Danger;
            }
            Msg::Tray(event) => self.handle_tray(event, cx),
        }
        cx.notify();
    }

    fn handle_tray(&mut self, event: TrayEvent, cx: &mut Context<Self>) {
        match event {
            TrayEvent::HotkeyFailed => self.hotkey_failed = true,
            TrayEvent::HotkeyClean => {
                if self.hotkey.is_some() && self.ui.edit.is_none() && self.ui.confirm.is_none() {
                    self.start_clean(self.settings.reduct_mask, CleanTrigger::Manual, cx);
                }
            }
            TrayEvent::Show => {
                // 与原版一致：显示/隐藏来回切换
                if let Some(handle) = self.main_window() {
                    win::toggle_window(handle);
                }
            }
            TrayEvent::Clean => self.request_clean(self.settings.reduct_mask, cx),
            TrayEvent::ToggleRegion(mask) => self.toggle_region(mask, cx),
            TrayEvent::SetThreshold(value) => {
                self.settings.autoreduct_enable = true;
                self.settings.autoreduct_value = value;
                self.persist(cx);
            }
            TrayEvent::SetInterval(value) => {
                self.settings.autoreduct_interval_enable = true;
                self.settings.autoreduct_interval_value = value;
                self.persist(cx);
            }
            TrayEvent::DisableThreshold => {
                self.settings.autoreduct_enable = false;
                self.persist(cx);
            }
            TrayEvent::DisableInterval => {
                self.settings.autoreduct_interval_enable = false;
                self.persist(cx);
            }
            TrayEvent::Settings => {
                self.open_from_tray(cx);
                self.ui.page = Some(Page::General);
            }
            TrayEvent::Guide => {
                self.open_from_tray(cx);
                self.ui.info = Some(Info::Guide);
            }
            TrayEvent::About => {
                self.open_from_tray(cx);
                self.ui.info = Some(Info::About);
            }
            TrayEvent::Exit => {
                cx.quit();
            }
        }
    }

    fn main_window(&self) -> Option<isize> {
        self.ui
            .hwnd
            .or_else(|| win::find_window(WINDOW_TITLE, false))
    }

    fn show_main_window(&self, cx: &mut Context<Self>) {
        if let Some(handle) = self.main_window() {
            win::activate_window(handle);
        }
        cx.activate(true);
    }

    fn open_from_tray(&mut self, cx: &mut Context<Self>) {
        self.ui.menu = None;
        self.ui.regions_popup = false;
        self.ui.info = None;
        self.ui.edit = None;
        self.show_main_window(cx);
    }

    fn write_log(
        config_path: &std::path::Path,
        record: &monitor::CleanRecord,
    ) -> std::io::Result<()> {
        let log = config_path.with_file_name("memgo.log");
        let line = format!(
            "[{}] mask={:#04X} freed={} bytes ok={}\n",
            record.stamp,
            record.mask,
            record
                .change()
                .map(|n| n.to_string())
                .unwrap_or_else(|| "NA".into()),
            record.report.all_ok()
        );
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .and_then(|mut file| std::io::Write::write_all(&mut file, line.as_bytes()))
    }

    /// 低版本系统上注册表缓存（win8.1+）与合并内存列表（win10+）不可用
    fn region_supported(&self, mask: RegionMask) -> bool {
        if mask & REGION_REGISTRY_CACHE != 0 {
            return self.supports_registry;
        }

        if mask & REGION_COMBINE_LISTS != 0 {
            return self.supports_combine;
        }

        true
    }

    /// 切换清理区域：待机/已修改列表需要警告确认（原版 `IsShowWarningConfirmation`）
    fn toggle_region(&mut self, mask: RegionMask, cx: &mut Context<Self>) {
        if !self.elevated || !self.region_supported(mask) || self.ui.confirm.is_some() {
            return;
        }

        let enabling = self.settings.reduct_mask & mask == 0;

        if enabling && mask & REGION_FREEZES != 0 && self.settings.is_show_warning_confirmation {
            self.ui.confirm = Some(Confirm::Warning(mask));
            self.ui.confirm_dont_ask = false;
            // 托盘菜单触发时窗口可能是最小化的，先把主窗拉到前台
            self.show_main_window(cx);
            cx.notify();
            return;
        }

        self.apply_region_toggle(mask, cx);
    }

    fn apply_region_toggle(&mut self, mask: RegionMask, cx: &mut Context<Self>) {
        self.settings.reduct_mask = (self.settings.reduct_mask ^ mask) & REGION_ALL;
        self.persist(cx);
    }

    /// 恢复默认设置（原版设置窗口的「重置」）
    fn reset_settings(&mut self, cx: &mut Context<Self>) {
        self.settings = Settings {
            statistic_last_reduct: self.settings.statistic_last_reduct,
            skip_uac_warning: self.settings.skip_uac_warning,
            ..Settings::default()
        };
        self.set_language(None);
        self.apply_always_on_top(false);
        self.persist(cx);
    }

    fn busy(&self) -> bool {
        self.elevating || self.running.is_some()
    }

    fn request_clean(&mut self, mask: RegionMask, cx: &mut Context<Self>) {
        if self.busy() || self.ui.confirm.is_some() || mask == 0 {
            return;
        }

        if self.settings.is_show_reduct_confirmation {
            self.ui.confirm = Some(Confirm::Clean(mask));
            self.ui.confirm_dont_ask = false;
            self.show_main_window(cx);
            cx.notify();
            return;
        }

        self.start_clean(mask, CleanTrigger::Manual, cx);
    }

    pub(super) fn start_clean(
        &mut self,
        mask: RegionMask,
        trigger: CleanTrigger,
        cx: &mut Context<Self>,
    ) {
        if self.busy() || self.ui.confirm.is_some() || mask == 0 {
            return;
        }

        let automatic = trigger != CleanTrigger::Manual;
        if !self.elevated {
            if automatic {
                return;
            }

            self.relaunch(Some(mask), cx);
            return;
        }
        self.running = Some((mask, trigger));
        self.pressure.streak = None;
        self.status = SharedString::from(if automatic {
            self.strings().status_auto_cleaning
        } else {
            self.strings().status_cleaning
        });
        self.tone = Tone::Normal;
        cx.notify();

        let tx = self.tx.clone();
        if let Err(err) = std::thread::Builder::new()
            .name("mr-clean".into())
            .spawn(move || {
                let report = mr_core::clean(mask);
                let _ = tx.send_blocking(Msg::Cleaned(report));
            })
        {
            self.running = None;
            self.status = err.to_string().into();
            self.tone = Tone::Danger;
        }
    }

    fn relaunch(&mut self, mask: Option<RegionMask>, cx: &mut Context<Self>) {
        if self.elevated || self.busy() {
            return;
        }
        let portable = if std::env::args_os().any(|a| a == "-portable" || a == "--portable") {
            " -portable"
        } else {
            ""
        };
        let action = mask.map(|m| format!("--mask={m}")).unwrap_or_default();
        self.elevating = true;
        self.status = self.strings().status_elevating.into();
        self.tone = Tone::Normal;
        let tx = self.tx.clone();
        if let Err(err) = std::thread::Builder::new()
            .name("mr-elevate".into())
            .spawn(move || {
                let result = mr_core::elevate::restart_as_admin(&format!("{action}{portable}"));
                let _ = tx.send_blocking(Msg::ElevationFinished(result));
            })
        {
            self.handle(Msg::ElevationFinished(Err(err.to_string())), cx);
            return;
        }
        cx.notify();
    }

    fn open_config(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = self.config_path.parent()
            && let Err(err) = win::open_config_dir(dir)
        {
            self.status = err.to_string().into();
            self.tone = Tone::Danger;
            cx.notify();
        }
    }

    fn set_language(&mut self, lang: Option<Lang>) {
        self.settings.language = lang.map(Lang::code).unwrap_or_default().into();
        self.status = self.strings().status_ready.into();
        self.tone = Tone::Normal;
    }

    fn apply_always_on_top(&self, topmost: bool) {
        if let Some(hwnd) = self.ui.hwnd {
            win::set_always_on_top(hwnd, topmost);
        }
    }

    fn set_autostart(&mut self, enable: bool) {
        self.apply_startup(enable, false);
    }

    fn toggle_skip_uac(&mut self) {
        self.apply_startup(true, !self.settings.skip_uac_warning);
    }

    fn apply_startup(&mut self, enabled: bool, use_task: bool) {
        let result = if use_task {
            win::install_uac_task()
        } else {
            win::set_autostart(enabled)
        };

        match result {
            Ok(()) => {
                self.autostart = enabled;
                self.settings.skip_uac_warning = use_task;
            }
            Err(err) => {
                (self.autostart, self.settings.skip_uac_warning) = win::startup_status();
                self.status = err.into();
                self.tone = Tone::Danger;
            }
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

impl Render for State {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 取一次 HWND，用于置顶/取色等 Win32 操作
        if self.ui.hwnd.is_none() {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = HasWindowHandle::window_handle(window)
                && let RawWindowHandle::Win32(handle) = handle.as_raw()
            {
                self.ui.hwnd = Some(handle.hwnd.get());
            }

            if let Some(hwnd) = self.ui.hwnd {
                // 换掉 GPUI 的默认窗口图标（资源 id 1，见 resources/app.rc）
                win::set_window_icon(hwnd, 1, window.scale_factor());
                if self.pending_topmost {
                    win::set_always_on_top(hwnd, true);
                    self.pending_topmost = false;
                }
            }
        }

        if let Some(hwnd) = self.ui.hwnd
            && self.ui.title_dark != Some(self.settings.use_dark_theme)
        {
            win::set_dark_titlebar(hwnd, self.settings.use_dark_theme);
            self.ui.title_dark = Some(self.settings.use_dark_theme);
        }

        let pal = *self.palette();
        let strings = self.strings();
        if !self.focus_applied {
            self.focus_applied = true;
            window.focus(&self.focus, cx);
        }

        let viewport = window.viewport_size();
        let mut root = div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if !event.is_held {
                    this.handle_key(&event.keystroke, cx);
                }
            }))
            .font_family("Segoe UI")
            .text_size(px(14.))
            .bg(rgb(pal.bg))
            .text_color(rgb(pal.text));

        if let Some(page) = self.ui.page {
            root = root.child(self.render_settings(page, &pal, cx));
        } else {
            root = root
                .child(self.render_menu_bar(&pal, cx))
                .child(
                    div()
                        .id("metrics")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .px(px(if viewport.height < px(555.) { 12. } else { 16. }))
                        .py(px(if viewport.height < px(555.) { 8. } else { 16. }))
                        .child(self.render_info(&pal, viewport, cx)),
                )
                .child(self.render_action_bar(&pal, viewport.height < px(555.), cx));

            if self.ui.menu.is_some() || self.ui.regions_popup {
                let mut overlay = div().absolute().inset_0().occlude().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.ui.menu = None;
                        this.ui.regions_popup = false;
                        cx.notify();
                    }),
                );
                if let Some(menu) = self.ui.menu {
                    let start = px(8. + menu as u8 as f32 * MENU_BUTTON_WIDTH);
                    let offset = start
                        .min(viewport.width - px(menu.width() + 8.))
                        .max(px(0.));
                    overlay = overlay.top(px(40.)).child(
                        div()
                            .absolute()
                            .left(offset)
                            .top(px(2.))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(self.render_menu(menu, &pal, cx)),
                    );
                } else {
                    overlay = overlay.child(
                        div()
                            .absolute()
                            .right(px(16.))
                            .bottom(px(66.))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(self.render_regions_popup(&pal, cx)),
                    );
                }
                root = root.child(overlay);
            }
        }

        let modal = if self.ui.confirm.is_some() {
            Some(self.render_confirm(&pal, strings, cx).into_any_element())
        } else if let Some(edit) = &self.ui.edit {
            Some(self.render_editor(edit, &pal, cx).into_any_element())
        } else {
            self.ui.info.map(|info| match info {
                Info::Guide => self.render_guide(&pal, strings, cx).into_any_element(),
                Info::About => self.render_about(&pal, strings, cx).into_any_element(),
                Info::Trend => self
                    .render_trend(&pal, strings, viewport.height < px(500.), cx)
                    .into_any_element(),
                Info::History => self.render_history(&pal, strings, cx).into_any_element(),
                Info::Processes => self.render_processes(&pal, strings, cx).into_any_element(),
                Info::Daily => self.render_daily(&pal, strings, cx).into_any_element(),
            })
        };
        root.when_some(modal, |root, panel| {
            root.child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0x07182177))
                    .child(panel),
            )
        })
    }
}

impl State {
    fn handle_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let name = key.key.as_str();
        if self.ui.confirm.is_some() {
            if name == "escape" {
                self.ui.confirm = None;
                self.ui.pending_import = None;
                self.ui.confirm_dont_ask = false;
            } else if name == "enter" {
                self.accept_confirm(cx);
            }
        } else if self.ui.edit.is_some() {
            self.edit_key(key, cx);
        } else if self.ui.info.is_some() {
            if matches!(name, "escape" | "enter") {
                self.ui.info = None;
            }
        } else if name == "escape" {
            if self.ui.menu.take().is_none()
                && !std::mem::take(&mut self.ui.regions_popup)
                && self.ui.page.take().is_none()
                && self.tray.is_some()
                && let Some(handle) = self.main_window()
            {
                win::hide_window(handle);
            }
        } else if !key.modifiers.control && !key.modifiers.alt && !key.modifiers.shift {
            match name {
                "f1" | "f2" | "f3" | "f4" | "f5" | "f6" => {
                    self.ui.menu = None;
                    self.ui.regions_popup = false;
                    match name {
                        "f1" => self.ui.info = Some(Info::About),
                        "f3" => self.ui.info = Some(Info::Trend),
                        "f4" => self.ui.info = Some(Info::History),
                        "f5" => self.show_processes(cx),
                        "f6" => self.toggle_widget(cx),
                        _ => self.ui.page = Some(Page::General),
                    }
                }
                "enter"
                    if self.ui.page.is_none()
                        && self.ui.menu.is_none()
                        && !self.ui.regions_popup =>
                {
                    self.request_clean(self.settings.reduct_mask, cx);
                }
                _ => return,
            }
        }
        cx.notify();
    }
}

mod components;
mod daily;
mod desktop;
mod editor;
mod files;
mod monitor;
use editor::Edit;

#[cfg(feature = "screenshots")]
pub(crate) mod screenshots;
