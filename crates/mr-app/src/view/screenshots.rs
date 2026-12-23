//! 将应用自身的 GPUI 场景直接渲染为 PNG。没有桌面抓屏、弹窗、输入事件或托盘。
use super::*;
use gpui::{App, AsyncApp, WindowOptions};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
    SetWindowPos,
};

type Scene = (&'static str, u32, u32, bool, bool, fn(&mut Ui));
const SCENES: &[Scene] = &[
    ("main", 418, 649, false, false, |_| {}),
    ("compact", 360, 360, false, true, |_| {}),
    ("wide", 850, 395, true, false, |_| {}),
    ("wide-en", 760, 360, false, true, |_| {}),
    ("mid", 390, 520, true, false, |_| {}),
    ("settings-menu", 360, 360, true, true, |ui| {
        ui.menu = Some(Menu::Settings)
    }),
    ("min-memory", 360, 550, true, true, |ui| {
        ui.page = Some(Page::Memory)
    }),
    ("general", 418, 649, false, false, |ui| {
        ui.page = Some(Page::General)
    }),
    ("memory", 418, 649, false, true, |ui| {
        ui.page = Some(Page::Memory)
    }),
    ("appearance", 418, 649, true, false, |ui| {
        ui.page = Some(Page::Appearance)
    }),
    ("tray", 360, 550, false, true, |ui| {
        ui.page = Some(Page::Tray)
    }),
    ("advanced", 418, 649, false, false, |ui| {
        ui.page = Some(Page::Advanced)
    }),
    ("regions", 360, 360, true, false, |ui| {
        ui.regions_popup = true
    }),
    ("help", 418, 649, false, false, |ui| {
        ui.menu = Some(Menu::Help)
    }),
    ("guide", 360, 360, true, false, |ui| {
        ui.info = Some(Info::Guide)
    }),
    ("about", 418, 649, false, false, |ui| {
        ui.info = Some(Info::About)
    }),
    ("view-menu", 360, 360, false, true, |ui| {
        ui.menu = Some(Menu::View)
    }),
    ("file-menu", 360, 360, true, false, |ui| {
        ui.menu = Some(Menu::File)
    }),
    ("import", 360, 360, true, true, |ui| {
        ui.pending_import = Some(Settings {
            autoreduct_enable: true,
            reduct_mask: REGION_ALL,
            ..Default::default()
        });
        ui.confirm = Some(Confirm::Import);
    }),
    ("processes", 418, 649, false, false, |ui| {
        ui.info = Some(Info::Processes)
    }),
    ("processes-en", 360, 360, true, true, |ui| {
        ui.info = Some(Info::Processes)
    }),
    ("smart", 418, 649, false, false, |ui| {
        ui.page = Some(Page::Memory)
    }),
    ("trend", 418, 649, false, false, |ui| {
        ui.info = Some(Info::Trend)
    }),
    ("trend-en", 360, 360, true, true, |ui| {
        ui.info = Some(Info::Trend)
    }),
    ("history-empty", 360, 360, false, true, |ui| {
        ui.info = Some(Info::History)
    }),
    ("history", 418, 649, true, false, |ui| {
        ui.info = Some(Info::History)
    }),
    ("history-en", 360, 360, false, true, |ui| {
        ui.info = Some(Info::History)
    }),
    ("daily", 418, 649, false, false, |ui| {
        ui.info = Some(Info::Daily)
    }),
    ("daily-en", 360, 360, true, true, |ui| {
        ui.info = Some(Info::Daily)
    }),
    ("confirm", 360, 360, false, true, |ui| {
        ui.confirm = Some(Confirm::Clean(REGION_ALL))
    }),
];

// 用模拟读数验证折线和部分失败的排版，不调用清理或写入配置。
fn preview_monitor(state: &mut State, name: &str) {
    state.elevated = name == "smart";
    state.settings.smart_enabled = state.elevated;
    state.settings.autoreduct_enable = state.elevated;
    state.settings.pause_fullscreen = state.elevated;
    if state.ui.info == Some(Info::Daily) {
        let mut log = String::new();
        for day in 1..=7 {
            for i in 0..day + 2 {
                log.push_str(&format!(
                    "[2026-01-{day:02} {i:02}:00:00] mask=0xE7 freed={} bytes ok={}\n",
                    (day * 41 + i * 13) * 1048576,
                    i != 5
                ));
            }
        }
        state.daily = Some(Ok(daily::Report::read(log.as_bytes()).unwrap()));
    } else if state.ui.info == Some(Info::Processes) {
        state.ranking.rows = Some(Ok([
            "Browser.exe",
            "Editor.exe",
            "Photos.exe",
            "Search.exe",
            "Explorer.exe",
            "Music.exe",
            "Terminal.exe",
            "Notes.exe",
            "Player.exe",
            "Settings.exe",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, name)| mr_core::processes::ProcessUsage {
            pid: 10400 + i as u32 * 12,
            name: name.into(),
            bytes: (2450 << 20) / (i as u64 + 1),
        })
        .collect()));
    } else if state.ui.info == Some(Info::Trend) {
        let mut sample = state.snapshot;
        sample.physical.total_bytes = 10000;
        for i in 0..60 {
            sample.physical.used_bytes =
                6580 + i * 12 + (i * 71 % 130) - if i >= 38 { 800 } else { 0 };
            state.monitor.sample(&sample);
        }
        state.snapshot.physical.used_bytes =
            state.snapshot.physical.total_bytes * sample.physical.used_bytes / 10000;
        state.snapshot.physical.free_bytes =
            state.snapshot.physical.total_bytes - state.snapshot.physical.used_bytes;
    } else if matches!(name, "history" | "history-en") {
        for (time, trigger, ok, mb) in [
            ("09:10", CleanTrigger::Manual, true, 1270),
            ("09:40", CleanTrigger::Interval, false, -12),
            ("09:58", CleanTrigger::Threshold, true, 320),
        ] {
            let mut report = CleanReport {
                before: state.snapshot,
                after: state.snapshot,
                steps: vec![
                    mr_core::StepResult {
                        label: "工作集",
                        ok: true,
                        code: 0,
                    },
                    mr_core::StepResult {
                        label: "系统文件缓存",
                        ok,
                        code: if ok { 0 } else { 5 },
                    },
                ],
            };
            report.after.physical.used_bytes = report
                .before
                .physical
                .used_bytes
                .saturating_add_signed(-mb * 1024 * 1024);
            state.monitor.record(
                format!("2026-01-01 {time}:00"),
                mr_core::REGION_WORKING_SET | mr_core::REGION_SYSTEM_FILE_CACHE,
                trigger,
                report,
            );
        }
    }
}

/// GPUI 的隐藏窗口会延迟应用初始尺寸。只调整自己创建的隐藏测试窗口。
fn resize_hidden(handle: isize, w: i32, h: i32) -> anyhow::Result<()> {
    let hwnd = HWND(handle as *mut _);
    let mut outer = RECT::default();
    let mut client = RECT::default();
    unsafe {
        anyhow::ensure!(
            !IsWindowVisible(hwnd).as_bool(),
            "expected a hidden test window"
        );
        GetWindowRect(hwnd, &mut outer)?;
        GetClientRect(hwnd, &mut client)?;
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            w + outer.right - outer.left - client.right,
            h + outer.bottom - outer.top - client.bottom,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        )?;
    }
    Ok(())
}

async fn capture(
    dir: PathBuf,
    window: gpui::WindowHandle<State>,
    cx: &mut AsyncApp,
) -> anyhow::Result<()> {
    std::fs::create_dir_all(&dir)?;
    let draw = |cx: &mut AsyncApp| {
        cx.update_window(window.into(), |_, win, cx| {
            win.refresh();
            win.draw(cx).clear(cx);
        })
    };
    draw(cx)?;
    for &(name, w, h, dark, en, setup) in SCENES {
        let (hwnd, scale) = window.update(cx, |state, window, cx| {
            state.settings.use_dark_theme = dark;
            state.set_language(Some(if en { Lang::En } else { Lang::Zh }));
            let hwnd = state.ui.hwnd;
            state.ui = Ui {
                hwnd,
                ..Default::default()
            };
            setup(&mut state.ui);
            state.snapshot = MemorySnapshot::sample();
            state.monitor = monitor::Monitor::default();
            preview_monitor(state, name);
            cx.notify();
            (hwnd, window.scale_factor())
        })?;
        let width = (w as f32 * scale).round() as u32;
        let height = (h as f32 * scale).round() as u32;
        resize_hidden(
            hwnd.ok_or_else(|| anyhow::anyhow!("missing test HWND"))?,
            width as i32,
            height as i32,
        )?;
        cx.background_executor()
            .timer(Duration::from_millis(70))
            .await;
        draw(cx)?;
        cx.background_executor()
            .timer(Duration::from_millis(60))
            .await;
        draw(cx)?;
        let result = window.update(cx, |_, win, _| win.render_to_image())??;
        anyhow::ensure!(
            result.dimensions() == (width, height),
            "{name}: unexpected image dimensions {:?}",
            result.dimensions()
        );
        anyhow::ensure!(
            result.pixels().any(|p| p != result.get_pixel(0, 0)),
            "{name}: empty frame"
        );
        result.save(dir.join(format!("{name}.png")))?;
        println!("{name} {width}x{height}");
    }
    window.update(cx, |state, _, cx| {
        state.set_language(Some(Lang::Zh));
        state.open_widget(false, cx);
    })?;
    for _ in 0..100 {
        cx.background_executor()
            .timer(Duration::from_millis(30))
            .await;
        if !window.update(cx, |state, _, _| state.widget_opening)? {
            break;
        }
    }
    let widget = window
        .update(cx, |state, _, cx| {
            state.update_widget(cx);
            state.widget
        })?
        .ok_or_else(|| anyhow::anyhow!("missing widget"))?;
    let (handle, scale) = widget.update(cx, |_, win, _| {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let RawWindowHandle::Win32(handle) = win.window_handle().unwrap().as_raw() else {
            unreachable!()
        };
        (handle.hwnd.get(), win.scale_factor())
    })?;
    let (w, h) = ((224. * scale).round() as i32, (62. * scale).round() as i32);
    resize_hidden(handle, w, h)?;
    cx.background_executor()
        .timer(Duration::from_millis(100))
        .await;
    cx.update_window(widget.into(), |_, win, cx| {
        win.refresh();
        win.draw(cx).clear(cx);
    })?;
    let image = widget.update(cx, |_, win, _| win.render_to_image())??;
    anyhow::ensure!(
        image.dimensions() == (w as u32, h as u32)
            && image.pixels().any(|p| p != image.get_pixel(0, 0)),
        "invalid widget frame"
    );
    image.save(dir.join("widget.png"))?;
    println!("widget {w}x{h}");
    widget.update(cx, |_, win, _| win.remove_window())?;
    Ok(())
}

pub(crate) fn run(dir: PathBuf) {
    gpui_platform::application().run(move |cx: &mut App| {
        let (tx, _rx) = async_channel::unbounded();
        let window = cx.open_window(
            WindowOptions {
                show: false,
                focus: false,
                ..Default::default()
            },
            |_, cx| {
                cx.new(|cx| {
                    State::new(
                        Settings::default(),
                        mr_core::settings::CONFIG_FILE_NAME.into(),
                        false,
                        false,
                        None,
                        tx,
                        cx,
                    )
                })
            },
        );
        cx.spawn(async move |cx: &mut AsyncApp| {
            let window = window.await.expect("create hidden renderer");
            if let Err(err) = capture(dir, window, cx).await {
                eprintln!("Screenshot error: {err:#}");
                std::process::exit(1);
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
