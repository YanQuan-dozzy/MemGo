#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod i18n;
mod icons;
mod theme;
mod view;

use std::time::{Duration, Instant};

use async_channel::unbounded;
use gpui::{
    App, AppContext as _, AsyncApp, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions,
    px, size,
};
use gpui_platform::application;
use mr_core::{
    MemorySnapshot, REGION_ALL, REGION_DEFAULT, REGION_FREEZES, RegionMask, Settings,
    acquire_single_instance, enable_cleanup_privileges, is_elevated,
};
use mr_platform::{Hotkey, Tray, activate_window_by_title, frame};
use view::{Msg, State, tray_strings_for, tray_style_for};

const SINGLE_INSTANCE_NAME: &str = "Global\\MemGo.SingleInstance";
const WINDOW_TITLE: &str = env!("CARGO_BIN_NAME");

/// 托盘提示与原版一致：三组占用率
fn tray_tip(snapshot: &MemorySnapshot, strings: &i18n::Strings) -> String {
    format!(
        "{WINDOW_TITLE}\n{}: {:.2}%\n{}: {:.2}%\n{}: {:.2}%",
        strings.group_physical,
        snapshot.physical.percent(),
        strings.group_virtual,
        snapshot.page_file.percent(),
        strings.group_system,
        snapshot.system_cache.percent()
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CleanTrigger {
    Manual,
    Threshold,
    Interval,
    Both,
}

/// 自动清理判定，对齐原版行为：
/// - 只在已提权时生效（不会为了自动清理去弹 UAC）
/// - 两次自动清理之间至少间隔 30 秒
/// - 未开启 `IsAllowStandbyListCleanup` 时不动待机/已修改列表
struct AutoClean {
    threshold_enabled: bool,
    threshold: u32,
    interval_enabled: bool,
    interval_secs: u64,
    mask: RegionMask,
    privileged: bool,
}

/// 原版 `AUTOREDUCT_COOLDOWN`
const AUTOCLEAN_COOLDOWN_SECS: u64 = 30;

/// 只把连续的有效采样计入高占用时间，休眠、采样中断和规则变更都会重新计时。
struct PressureWatch {
    streak: Option<(Instant, Instant, u32, u32)>,
    reference: Instant,
    previous_age: Duration,
}

impl PressureWatch {
    // 只在启动时用系统时间换算上次清理距今多久。运行期间调时不会跳过冷却或阻塞定时清理。
    fn from_last_run(last_run: u64, now: u64, reference: Instant) -> Self {
        Self {
            streak: None,
            reference,
            previous_age: Duration::from_secs(now.saturating_sub(last_run)),
        }
    }

    fn cleaned(&mut self, now: Instant) {
        self.streak = None;
        self.reference = now;
        self.previous_age = Duration::ZERO;
    }

    fn evaluate(
        &mut self,
        settings: &Settings,
        can_run: bool,
        snapshot: &MemorySnapshot,
        sampled_at: Instant,
        fullscreen: impl FnOnce() -> bool,
    ) -> Option<(RegionMask, CleanTrigger)> {
        let mut auto = AutoClean::from_settings(settings, can_run);
        if !can_run
            || auto.mask == 0
            || !(auto.threshold_enabled || auto.interval_enabled)
            || (settings.pause_fullscreen && fullscreen())
        {
            self.streak = None;
            return None;
        }
        auto.threshold_enabled = self.ready(settings, snapshot, sampled_at);
        let age = self
            .previous_age
            .saturating_add(sampled_at.saturating_duration_since(self.reference));
        let trigger = auto.due(snapshot.physical_percent(), age.as_secs())?;
        Some((auto.mask, trigger))
    }

    fn ready(&mut self, settings: &Settings, snapshot: &MemorySnapshot, now: Instant) -> bool {
        let threshold = settings.autoreduct_value;
        let seconds = settings.smart_seconds;
        if !settings.autoreduct_enable
            || snapshot.physical.total_bytes == 0
            || snapshot.physical_percent() < threshold
        {
            self.streak = None;
            return false;
        }
        if !settings.smart_enabled {
            self.streak = None;
            return true;
        }
        let start = match self.streak {
            Some((start, prev, t, s))
                if t == threshold
                    && s == seconds
                    && now.duration_since(prev) < Duration::from_millis(2500) =>
            {
                start
            }
            _ => now,
        };
        self.streak = Some((start, now, threshold, seconds));
        now.duration_since(start).as_secs() >= seconds as u64
    }
}

impl AutoClean {
    fn from_settings(settings: &Settings, elevated: bool) -> Self {
        let mask = if settings.is_allow_standby_list_cleanup {
            settings.reduct_mask
        } else {
            settings.reduct_mask & !REGION_FREEZES
        };

        Self {
            threshold_enabled: settings.autoreduct_enable,
            threshold: settings.autoreduct_value,
            interval_enabled: settings.autoreduct_interval_enable,
            interval_secs: settings.autoreduct_interval_value as u64 * 60,
            mask,
            privileged: elevated,
        }
    }

    fn due(&self, percent: u32, age: u64) -> Option<CleanTrigger> {
        if !self.privileged || self.mask == 0 || (!self.threshold_enabled && !self.interval_enabled)
        {
            return None;
        }

        if age < AUTOCLEAN_COOLDOWN_SECS {
            return None;
        }

        let by_threshold = self.threshold_enabled && percent >= self.threshold;
        let by_interval = self.interval_enabled && age >= self.interval_secs;

        match (by_threshold, by_interval) {
            (true, true) => Some(CleanTrigger::Both),
            (true, false) => Some(CleanTrigger::Threshold),
            (false, true) => Some(CleanTrigger::Interval),
            _ => None,
        }
    }
}

struct Options {
    elevated: bool,
    handoff: Option<u128>,
    mask: Option<RegionMask>,
    clean_now: bool,
    full: bool,
    help: bool,
}

fn parse_options() -> Options {
    let mut options = Options {
        elevated: false,
        handoff: None,
        mask: None,
        clean_now: false,
        full: false,
        help: false,
    };

    for arg in std::env::args_os().skip(1) {
        let Some(arg) = arg.to_str() else { continue };
        match arg.to_ascii_lowercase().as_str() {
            "--elevated" => options.elevated = true,
            // 与原版一致：-clean 清理默认区域，-clean:full 清理全部区域
            "-clean" | "--clean" => options.clean_now = true,
            "-clean:full" | "--clean:full" => {
                options.clean_now = true;
                options.full = true;
            }
            "-help" | "--help" | "-h" => options.help = true,
            _ => {
                if let Some(value) = arg.strip_prefix("--handoff=") {
                    options.handoff = value.parse().ok();
                }
                if let Some(value) = arg.strip_prefix("--mask=")
                    && let Ok(parsed) = value.parse::<u32>()
                {
                    options.mask = Some(parsed & REGION_ALL);
                }
            }
        }
    }

    options
}

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--screenshots")
    {
        #[cfg(feature = "screenshots")]
        if let Some(dir) = std::env::args_os().nth(2) {
            return view::screenshots::run(dir.into());
        }
        eprintln!(
            "Use tools/shot.ps1 or enable the screenshots feature and supply an output directory."
        );
        std::process::exit(2);
    }
    let options = parse_options();

    if options.help {
        println!("Available options for MemGo.exe:");
        println!("  -clean        清理默认内存区域");
        println!("  -clean:full   清理全部内存区域");
        println!("  -help         显示本帮助");
        return;
    }

    let elevated = is_elevated();
    if let Some(id) = options.handoff {
        if !options.elevated || !elevated {
            return;
        }
        if let Err(err) = mr_core::elevate::take_over_instance(SINGLE_INSTANCE_NAME, id) {
            eprintln!("接管单实例失败：{err}");
            return;
        }
    } else if !acquire_single_instance(SINGLE_INSTANCE_NAME) {
        // 已有实例：把它唤到前台
        activate_window_by_title(WINDOW_TITLE);
        return;
    }

    let (config_path, mut settings) = mr_core::settings::load_config();
    // 以当前系统的启动项为准，避免把旧配置中的标记当成已存在的任务。
    let (autostart, use_task) = mr_platform::win::startup_status();
    settings.skip_uac_warning = use_task;
    // 提权后启用清理所需的进程特权（SeProfileSingleProcess / SeIncreaseQuota）
    if elevated {
        let _ = enable_cleanup_privileges();
    }

    // 单区域清理只对本次生效，不能覆盖用户的常规清理选择。
    let startup_mask = if options.clean_now {
        Some(if options.full {
            REGION_ALL
        } else {
            REGION_DEFAULT
        })
    } else {
        options
            .mask
            .filter(|&mask| options.elevated && elevated && mask != 0)
    };

    let (tx, rx) = unbounded::<Msg>();

    let hotkey = (settings.hotkey_clean_enable && elevated)
        .then(|| Hotkey::from_setting(settings.hotkey_clean));

    let menu = mr_platform::TrayMenuState {
        mask: settings.reduct_mask,
        elevated,
        threshold_enabled: settings.autoreduct_enable,
        threshold_value: settings.autoreduct_value,
        interval_enabled: settings.autoreduct_interval_enable,
        interval_value: settings.autoreduct_interval_value,
        strings: tray_strings_for(i18n::Lang::resolve(&settings.language).strings()),
        actions: mr_platform::TrayActions {
            left: settings.tray_action_dc,
            middle: settings.tray_action_mc,
        },
    };

    let tray = Tray::start(tray_style_for(&settings), hotkey, menu, {
        let tx = tx.clone();
        move |event| {
            let _ = tx.send_blocking(Msg::Tray(event));
        }
    });

    if tray.is_none() {
        eprintln!("[tray] 托盘图标创建失败");
    }

    let start_minimized = settings.is_start_minimized && tray.is_some() && !options.elevated;

    application().run(move |cx: &mut App| {
        let tx_for_state = tx.clone();
        let state = cx.new(move |cx| {
            State::new(
                settings,
                config_path,
                elevated,
                autostart,
                tray,
                tx_for_state,
                cx,
            )
        });

        if let Some(mask) = startup_mask {
            state.update(cx, |this, cx| {
                this.start_clean(mask, CleanTrigger::Manual, cx)
            });
        }

        let state_for_window = state.clone();
        let weak = state.downgrade();

        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Ok(msg) = rx.recv().await {
                let Some(entity) = weak.upgrade() else { break };
                entity.update(cx, |this, cx| this.handle(msg, cx));
            }
        })
        .detach();

        // 每秒采样一次内存，同时刷新托盘图标
        {
            let tx = tx.clone();
            std::thread::Builder::new()
                .name("mr-sample".into())
                .spawn(move || {
                    loop {
                        let snapshot = MemorySnapshot::sample();

                        if tx
                            .send_blocking(Msg::Sample(snapshot, Instant::now()))
                            .is_err()
                        {
                            break;
                        }

                        std::thread::sleep(Duration::from_secs(1));
                    }
                })
                .expect("启动采样线程失败");
        }

        let available = cx
            .primary_display()
            .map(|d| f32::from(d.visible_bounds().size.height))
            .unwrap_or(720.);
        let (width, height) = frame::initial_size(available);
        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(WINDOW_TITLE.into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                is_resizable: true,
                window_min_size: Some(size(px(frame::MIN_WIDTH), px(360.))),
                // 原版「最小化启动」直接创建隐藏窗口，托盘保持可用
                focus: !start_minimized,
                show: !start_minimized,
                ..Default::default()
            },
            move |window, cx| {
                if tray.is_some() {
                    window.on_window_should_close(cx, |window, _| {
                        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                        if let Ok(handle) = HasWindowHandle::window_handle(window)
                            && let RawWindowHandle::Win32(handle) = handle.as_raw()
                        {
                            mr_platform::win::hide_window(handle.hwnd.get());
                            return false;
                        }
                        true
                    });
                }
                state_for_window
            },
        )
        .detach_and_log_err(cx);

        if !start_minimized {
            cx.activate(true);
        }
    });

    // GPUI 消息循环已结束，退出进程、让出单实例锁前必须完成托盘清理。
    if let Some(tray) = tray {
        tray.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mr_core::REGION_ALL;

    const AFTER_COOLDOWN: u64 = AUTOCLEAN_COOLDOWN_SECS + 1;

    fn auto_clean(threshold: u32, privileged: bool) -> AutoClean {
        let settings = Settings {
            autoreduct_enable: true,
            autoreduct_value: threshold,
            ..Settings::default()
        };

        AutoClean::from_settings(&settings, privileged)
    }

    #[test]
    fn extreme_tray_font_size_is_clamped() {
        let settings = Settings::parse("[memgo]\nTrayFont=-2147483648|400|0|0|0|Segoe UI");
        assert_eq!(tray_style_for(&settings).font_height, -40);
    }

    #[test]
    fn auto_clean_requires_elevation() {
        let auto = auto_clean(10, false);
        assert!(auto.due(99, AFTER_COOLDOWN).is_none());
    }

    #[test]
    fn auto_clean_triggers_above_threshold() {
        let auto = auto_clean(10, true);
        assert_eq!(auto.due(50, AFTER_COOLDOWN), Some(CleanTrigger::Threshold));
        assert_eq!(auto.mask & REGION_FREEZES, 0);
        assert_ne!(auto.mask & 0x01, 0);
    }

    #[test]
    fn auto_clean_ignores_below_threshold() {
        let auto = auto_clean(90, true);
        assert!(auto.due(50, AFTER_COOLDOWN).is_none());
    }

    #[test]
    fn auto_clean_respects_cooldown() {
        let auto = auto_clean(10, true);
        // 刚清理过（last_run = 现在）时不得重复触发
        assert!(auto.due(50, 0).is_none(), "冷却期内不应重复触发");
    }

    #[test]
    fn auto_clean_keeps_freeze_regions_when_allowed() {
        let settings = Settings {
            autoreduct_enable: true,
            autoreduct_value: 1,
            is_allow_standby_list_cleanup: true,
            reduct_mask: REGION_ALL,
            ..Settings::default()
        };

        let auto = AutoClean::from_settings(&settings, true);

        assert_eq!(auto.due(50, AFTER_COOLDOWN), Some(CleanTrigger::Threshold));
        assert_eq!(auto.mask, REGION_ALL);
    }

    #[test]
    fn auto_clean_triggers_by_interval() {
        let settings = Settings {
            autoreduct_interval_enable: true,
            autoreduct_interval_value: 1,
            ..Settings::default()
        };

        let auto = AutoClean::from_settings(&settings, true);

        // 90 秒前清理过，1 分钟间隔应当到点
        assert_eq!(auto.due(5, 90), Some(CleanTrigger::Interval));
        // 刚清理过则不应触发
        assert!(auto.due(5, 0).is_none());
    }

    #[test]
    fn completion_restarts_cooldown_even_after_long_uptime() {
        let settings = Settings {
            autoreduct_enable: true,
            ..Default::default()
        };
        let start = Instant::now();
        let mut watch = PressureWatch::from_last_run(0, 3600, start);
        let mut sample = MemorySnapshot::default();
        sample.physical.total_bytes = 100;
        sample.physical.used_bytes = 98;
        watch.cleaned(start);
        for seconds in [0, 29, 30] {
            let due = watch.evaluate(
                &settings,
                true,
                &sample,
                start + Duration::from_secs(seconds),
                || false,
            );
            assert_eq!(due.is_some(), seconds == 30);
        }
    }

    #[test]
    fn interval_uses_elapsed_time_even_if_last_run_is_in_the_future() {
        let settings = Settings {
            autoreduct_interval_enable: true,
            autoreduct_interval_value: 1,
            ..Default::default()
        };
        let start = Instant::now();
        for (last_run, remaining) in [(u64::MAX, 60), (960, 20), (940, 0)] {
            let mut watch = PressureWatch::from_last_run(last_run, 1000, start);
            let mut check = |elapsed| {
                watch
                    .evaluate(
                        &settings,
                        true,
                        &MemorySnapshot::default(),
                        start + Duration::from_secs(elapsed),
                        || false,
                    )
                    .map(|(_, trigger)| trigger)
            };
            if remaining > 0 {
                assert_eq!(check(remaining - 1), None);
            }
            assert_eq!(check(remaining), Some(CleanTrigger::Interval));
        }
    }

    #[test]
    fn smart_cleanup_requires_continuous_pressure_and_resets_on_interruptions() {
        let mut settings = Settings {
            autoreduct_enable: true,
            smart_enabled: true,
            smart_seconds: 2,
            pause_fullscreen: true,
            ..Default::default()
        };
        let start = Instant::now();
        let mut watch = PressureWatch::from_last_run(0, 3600, start);
        let mut check = |s: &Settings, seconds, percent, fullscreen| {
            let mut sample = MemorySnapshot::default();
            sample.physical.total_bytes = 100;
            sample.physical.used_bytes = percent;
            watch
                .evaluate(
                    s,
                    true,
                    &sample,
                    start + Duration::from_secs(seconds),
                    || fullscreen,
                )
                .map(|(_, trigger)| trigger)
        };
        for (time, usage, fullscreen) in [
            (0, 90, false),
            (1, 89, false),
            (2, 94, false),
            (3, 95, true),
            (4, 91, false),
            (5, 90, false),
            (9, 91, false),
            (10, 91, false),
        ] {
            assert_eq!(check(&settings, time, usage, fullscreen), None);
        }
        settings.autoreduct_value = 89;
        assert_eq!(check(&settings, 11, 92, false), None);
        assert_eq!(check(&settings, 12, 92, false), None);
        assert_eq!(
            check(&settings, 13, 92, false),
            Some(CleanTrigger::Threshold)
        );
        settings.autoreduct_interval_enable = true;
        assert_eq!(check(&settings, 14, 93, true), None);
        assert_eq!(
            check(&settings, 15, 93, false),
            Some(CleanTrigger::Interval)
        );
        settings.pause_fullscreen = false;
        settings.smart_enabled = false;
        assert_eq!(check(&settings, 16, 93, true), Some(CleanTrigger::Both));
    }

    #[test]
    fn auto_clean_reports_both_triggers_for_one_run() {
        let settings = Settings {
            autoreduct_enable: true,
            autoreduct_value: 80,
            autoreduct_interval_enable: true,
            autoreduct_interval_value: 1,
            ..Settings::default()
        };
        let auto = AutoClean::from_settings(&settings, true);
        assert_eq!(auto.due(80, 90), Some(CleanTrigger::Both));
    }
}
