//! 按需读取进程工作集。悬浮窗复用主窗口的采样结果。
use super::*;
use gpui::{Bounds, WindowBounds, WindowControlArea, WindowKind, WindowOptions, point, size};
use mr_core::processes::{ProcessUsage, top_processes};

#[derive(Default)]
pub(super) struct Ranking {
    pub rows: Option<Result<Vec<ProcessUsage>, String>>,
    pub pending: bool,
    last: Option<Instant>,
}

impl State {
    pub(super) fn show_processes(&mut self, cx: &mut Context<Self>) {
        self.ui.info = Some(Info::Processes);
        self.ranking.rows = None;
        self.refresh_processes(true, cx);
    }

    pub(super) fn refresh_processes(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.ranking.pending
            || (!force
                && self
                    .ranking
                    .last
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(5)))
        {
            return;
        }
        self.ranking.pending = true;
        self.ranking.last = Some(Instant::now());
        let tx = self.tx.clone();
        cx.background_executor()
            .spawn(async move {
                let result = top_processes().map_err(|e| e.to_string());
                let _ = tx.send(Msg::Processes(result)).await;
            })
            .detach();
    }

    pub(super) fn render_processes(
        &self,
        pal: &Palette,
        s: &'static Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let content = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(s.local("进程排行", "Top processes")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(pal.muted))
                            .child(s.local("每 5 秒更新", "Refreshes every 5 s")),
                    ),
            )
            .child(div().text_xs().text_color(rgb(pal.muted)).child(s.local(
                "按工作集排序 · 仅显示可读取的前 10 个进程",
                "Top 10 readable processes by working set",
            )))
            .child(match self.ranking.rows.as_ref() {
                None => div().child(s.local("正在读取…", "Loading…")),
                Some(Err(error)) => div().text_color(rgb(pal.danger)).child(error.clone()),
                Some(Ok(rows)) if rows.is_empty() => {
                    div().child(s.local("没有可读取的进程", "No accessible processes"))
                }
                Some(Ok(rows)) => {
                    let largest = rows[0].bytes.max(1) as f32;
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.))
                        .children(rows.iter().map(|p| {
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .text_sm()
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex_1()
                                                .truncate()
                                                .child(p.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(pal.muted))
                                                .child(format!("PID {}", p.pid)),
                                        )
                                        .child(
                                            div()
                                                .w(px(78.))
                                                .text_right()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(format_bytes(p.bytes)),
                                        ),
                                )
                                .child(
                                    div().h(px(3.)).bg(rgb(pal.border)).rounded_full().child(
                                        div()
                                            .h_full()
                                            .rounded_full()
                                            .bg(rgb(pal.metrics[0]))
                                            .w(relative(p.bytes as f32 / largest)),
                                    ),
                                )
                        }))
                }
            });
        self.info_dialog(pal, cx, content)
    }

    fn widget_data(&self) -> Widget {
        let percent = self.snapshot.physical_percent();
        let pal = *self.palette();
        let color = if percent >= self.settings.tray_level_danger {
            pal.danger
        } else if percent >= self.settings.tray_level_warning {
            pal.warning
        } else {
            pal.accent
        };
        Widget {
            pal,
            color,
            memory: self.snapshot.physical,
            lang: self.settings.lang(),
        }
    }

    pub(super) fn update_widget(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.widget {
            let data = self.widget_data();
            if window
                .update(cx, |widget, _, cx| {
                    *widget = data;
                    cx.notify();
                })
                .is_err()
            {
                self.widget = None;
            }
        }
    }

    pub(super) fn toggle_widget(&mut self, cx: &mut Context<Self>) {
        if self.widget_opening {
            return;
        }
        if let Some(window) = self.widget.take()
            && window
                .update(cx, |_, window, _| window.remove_window())
                .is_ok()
        {
            return;
        }
        self.open_widget(true, cx);
    }

    pub(super) fn open_widget(&mut self, show: bool, cx: &mut Context<Self>) {
        let data = self.widget_data();
        self.widget_opening = true;
        let bounds = cx.primary_display().map(|display| {
            let work = display.visible_bounds();
            let size = size(px(224.), px(62.));
            WindowBounds::Windowed(Bounds::new(
                point(work.right() - size.width - px(18.), work.top() + px(24.)),
                size,
            ))
        });
        let open = cx.open_window(
            WindowOptions {
                kind: WindowKind::PopUp,
                window_bounds: bounds,
                titlebar: None,
                show,
                focus: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            move |_, cx| cx.new(|_| data),
        );
        cx.spawn(async move |this, cx| {
            let result = open.await;
            let _ = this.update(cx, |this, cx| {
                this.widget_opening = false;
                match result {
                    Ok(handle) => this.widget = Some(handle),
                    Err(err) => {
                        this.tone = Tone::Danger;
                        this.status = err.to_string().into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub(super) struct Widget {
    pal: Palette,
    color: u32,
    memory: mr_core::memory::MemoryObject,
    lang: Lang,
}

impl Widget {
    fn content(&self) -> gpui::Div {
        let pal = self.pal;
        let memory = self.memory;
        let s = self.lang.strings();
        div()
            .size_full()
            .flex()
            .items_center()
            .font_family("Segoe UI")
            .bg(rgb(pal.surface))
            .text_color(rgb(pal.text))
            .border_1()
            .border_color(rgb(pal.border))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .px(px(12.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(5.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(self.color))
                                    .child(if memory.total_bytes > 0 {
                                        format!("{:.1}%", memory.percent())
                                    } else {
                                        "—".into()
                                    }),
                            )
                            .child(div().text_xs().text_color(rgb(pal.muted)).child(format!(
                                "{} {}",
                                s.local("可用", "Free"),
                                format_bytes(memory.free_bytes)
                            ))),
                    )
                    .child(
                        div()
                            .h(px(4.))
                            .w_full()
                            .rounded_full()
                            .bg(rgb(pal.border))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(self.color))
                                    .w(relative(memory.percent_u32() as f32 / 100.)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("widget-close")
                    .w(px(30.))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(pal.muted))
                    .text_size(px(19.))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(pal.surface_hover)).text_color(rgb(pal.danger)))
                    .on_click(|_, window, _| window.remove_window())
                    .child("×"),
            )
    }
}

impl Render for Widget {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.content()
    }
}
