#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod i18n;
mod icons;
mod theme;
mod view;

use std::time::Duration;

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
use view::{Msg, State, tray_strings_for, tray_style_for, unix_now};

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

    /// `last_run` 是上次清理的 Unix 秒（持久化在 `StatisticLastReduct`）
    fn due(&self, percent: u32, last_run: u64) -> Option<RegionMask> {
        if !self.privileged || self.mask == 0 || (!self.threshold_enabled && !self.interval_enabled)
        {
            return None;
        }

        let age = unix_now().saturating_sub(last_run);

        if age < AUTOCLEAN_COOLDOWN_SECS {
            return None;
        }

        let by_threshold = self.threshold_enabled && percent >= self.threshold;
        let by_interval = self.interval_enabled && age >= self.interval_secs;

        (by_threshold || by_interval).then_some(self.mask)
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

    for arg in std::env::args().skip(1) {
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
            state.update(cx, |this, cx| this.start_clean(mask, false, cx));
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

                        if tx.send_blocking(Msg::Sample(snapshot)).is_err() {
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
                    window.on_window_should_close(cx, |_, _| {
                        mr_platform::toggle_window_by_title(WINDOW_TITLE);
                        false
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

    /// 冷却期已过的上次清理时间
    fn stale() -> u64 {
        unix_now().saturating_sub(AUTOCLEAN_COOLDOWN_SECS + 1)
    }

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
        assert!(auto.due(99, stale()).is_none());
    }

    #[test]
    fn auto_clean_triggers_above_threshold() {
        let auto = auto_clean(10, true);
        let mask = auto.due(50, stale()).expect("超过阈值应当触发");
        assert_eq!(mask & REGION_FREEZES, 0);
        assert_ne!(mask & 0x01, 0);
    }

    #[test]
    fn auto_clean_ignores_below_threshold() {
        let auto = auto_clean(90, true);
        assert!(auto.due(50, stale()).is_none());
    }

    #[test]
    fn auto_clean_respects_cooldown() {
        let auto = auto_clean(10, true);
        // 刚清理过（last_run = 现在）时不得重复触发
        assert!(auto.due(50, unix_now()).is_none(), "冷却期内不应重复触发");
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

        assert_eq!(auto.due(50, stale()), Some(REGION_ALL));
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
        assert!(auto.due(5, unix_now() - 90).is_some(), "间隔到点应当触发");
        // 刚清理过则不应触发
        assert!(auto.due(5, unix_now()).is_none());
    }
}
