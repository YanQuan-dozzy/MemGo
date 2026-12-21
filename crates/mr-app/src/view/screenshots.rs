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
    ("guide", 360, 360, true, false, |ui| ui.guide = true),
    ("about", 418, 649, false, false, |ui| ui.about = true),
    ("confirm", 360, 360, false, true, |ui| {
        ui.confirm = Some(Confirm::Clean(REGION_ALL))
    }),
];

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
