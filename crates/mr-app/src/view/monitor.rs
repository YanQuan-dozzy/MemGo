//! 最近的物理内存读数和清理结果，仅在本次运行期间保留。
use super::*;
use gpui::{PathBuilder, canvas, point};
use std::collections::VecDeque;

const SAMPLES: usize = 60;
const RECORDS: usize = 20;

#[derive(Default)]
pub(super) struct Monitor {
    usage: VecDeque<f32>,
    history: VecDeque<CleanRecord>,
}

pub(super) struct CleanRecord {
    pub stamp: String,
    pub mask: RegionMask,
    trigger: CleanTrigger,
    pub report: CleanReport,
}

impl Monitor {
    pub fn has_records(&self) -> bool {
        !self.history.is_empty()
    }

    // 数值按字节导出，变化量与界面一致，负号表示占用下降。
    pub fn csv(&self) -> String {
        use std::fmt::Write;
        let mut csv = String::from(
            "\u{feff}local_time,trigger,mask,before_bytes,after_bytes,change_bytes,success_count,area_count,failures\r\n",
        );
        let bytes = |m: &MemorySnapshot| {
            if m.physical.total_bytes > 0 {
                m.physical.used_bytes.to_string()
            } else {
                String::new()
            }
        };
        for record in self.history.iter().rev() {
            let r = &record.report;
            let s = Lang::En.strings();
            let _ = write!(
                csv,
                "{},{},{:#04X},{},{},{},{},{},\"{}\"\r\n",
                record.stamp,
                record.source(s),
                record.mask,
                bytes(&r.before),
                bytes(&r.after),
                record
                    .change()
                    .map(|n| (-n).to_string())
                    .unwrap_or_default(),
                r.steps.len() - r.failed().count(),
                r.steps.len(),
                record.failures(s).replace('"', "\"\"")
            );
        }
        csv
    }

    fn summary(&self, s: &Strings) -> String {
        let total = self.history.len();
        let passed = self.history.iter().filter(|r| r.report.all_ok()).count();
        let changes = self.history.iter().filter_map(CleanRecord::change);
        let count = changes.clone().count();
        let mean = if count == 0 {
            "—".to_string()
        } else {
            let mb = -changes.sum::<i64>() as f64 / (count as f64 * 1048576.);
            format!("{mb:+.1} MB")
        };
        if s.is_zh {
            format!("{passed}/{total} 次全部成功 · 平均占用变化 {mean}")
        } else {
            format!("{passed}/{total} passed · Avg. change {mean}")
        }
    }

    pub fn sample(&mut self, snapshot: &MemorySnapshot) {
        if snapshot.physical.total_bytes == 0 {
            return;
        }
        if self.usage.len() == SAMPLES {
            self.usage.pop_front();
        }
        self.usage
            .push_back(snapshot.physical.percent().min(100.) as f32);
    }

    pub fn record(
        &mut self,
        stamp: String,
        mask: RegionMask,
        trigger: CleanTrigger,
        report: CleanReport,
    ) -> &CleanRecord {
        if self.history.len() == RECORDS {
            self.history.pop_back();
        }
        self.history.push_front(CleanRecord {
            stamp,
            mask,
            trigger,
            report,
        });
        &self.history[0]
    }
}

impl CleanRecord {
    fn source(&self, s: &Strings) -> &'static str {
        match self.trigger {
            CleanTrigger::Manual => s.local("手动", "Manual"),
            CleanTrigger::Threshold => s.local("占用率", "Threshold"),
            CleanTrigger::Interval => s.local("定时", "Timer"),
            CleanTrigger::Both => s.local("占用率 + 定时", "Threshold + timer"),
        }
    }

    pub fn failures(&self, s: &Strings) -> String {
        REGIONS
            .iter()
            .enumerate()
            .filter(|(_, region)| self.mask & region.mask != 0)
            .zip(&self.report.steps)
            .filter(|(_, step)| !step.ok)
            .map(|((i, _), step)| format!("{} ({:#X})", s.region_names[i], step.code))
            .collect::<Vec<_>>()
            .join(s.local("、", ", "))
    }

    pub(super) fn change(&self) -> Option<i64> {
        (self.report.before.physical.total_bytes != 0
            && self.report.after.physical.total_bytes != 0)
            .then(|| self.report.freed_bytes())
    }

    pub fn status(&self, s: &Strings) -> String {
        match self.change() {
            Some(n) if n > 0 => s.status_cleaned(&change_size(n)),
            Some(n) if n < 0 => format!(
                "{} {}",
                s.local("清理后占用增加", "Usage increased by"),
                change_size(n)
            ),
            Some(_) => s
                .local("清理完成，占用未变", "Cleaned up, usage unchanged")
                .into(),
            None => s
                .local("清理完成，读数不可用", "Cleaned up, usage unavailable")
                .into(),
        }
    }
}

fn change_size(bytes: i64) -> String {
    if bytes.unsigned_abs() < 1024 * 1024 {
        "<1 MB".into()
    } else {
        format_bytes(bytes.unsigned_abs())
    }
}

fn title(text: &'static str) -> gpui::Div {
    div()
        .text_size(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn row(label: &'static str, value: String, pal: &Palette) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .text_sm()
        .child(div().text_color(rgb(pal.muted)).child(label))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
}

// 上下留出半个百分点，避免读数平稳时把很小的波动放大到整个图表。
fn chart_range(samples: &VecDeque<f32>) -> (f32, f32) {
    let min = samples.iter().copied().fold(100., f32::min);
    let max = samples.iter().copied().fold(0., f32::max);
    ((min - 0.5).floor().max(0.), (max + 0.5).ceil().min(100.))
}

fn chart(samples: &VecDeque<f32>, pal: &Palette, compact: bool) -> impl IntoElement {
    let (low, high) = chart_range(samples);
    let samples = samples.clone();
    let color = rgb(pal.metrics[0]);
    let grid = rgb(pal.border);
    let height = if compact { 40. } else { 84. };
    div()
        .flex()
        .gap(px(8.))
        .items_center()
        .child(
            div()
                .h(px(height + 16.))
                .flex()
                .flex_col()
                .justify_between()
                .text_xs()
                .text_color(rgb(pal.muted))
                .child(format!("{high:.0}%"))
                .child(format!("{low:.0}%")),
        )
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let mut lines = PathBuilder::stroke(px(1.));
                    for level in [0., 0.5, 1.] {
                        let y = bounds.top() + bounds.size.height * level;
                        lines.move_to(point(bounds.left(), y));
                        lines.line_to(point(bounds.right(), y));
                    }
                    if let Ok(path) = lines.build() {
                        window.paint_path(path, grid);
                    }
                    let mut line = PathBuilder::stroke(px(2.));
                    let mut area = PathBuilder::fill();
                    let mut left = bounds.right();
                    // 最右侧为最新值，启动后逐步填满固定的 60 个采样位置。
                    for (i, value) in samples.iter().rev().enumerate() {
                        left =
                            bounds.right() - bounds.size.width * (i as f32 / (SAMPLES - 1) as f32);
                        let p = point(
                            left,
                            bounds.bottom() - bounds.size.height * ((value - low) / (high - low)),
                        );
                        if i == 0 {
                            line.move_to(p);
                            area.move_to(bounds.bottom_right());
                            if samples.len() == 1 {
                                line.line_to(point(left - px(4.), p.y));
                            }
                        } else {
                            line.line_to(p);
                        }
                        area.line_to(p);
                    }
                    area.line_to(point(left, bounds.bottom()));
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, color.alpha(0.13));
                    }
                    if let Ok(path) = line.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .flex_1()
            .h(px(height)),
        )
}

impl State {
    pub(super) fn render_trend(
        &self,
        pal: &Palette,
        s: &'static Strings,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let m = self.snapshot;
        let usage = &self.monitor.usage;
        let available = |ok: bool, value: String| if ok { value } else { "—".into() };
        let caption = div()
            .text_xs()
            .text_color(rgb(pal.muted))
            .child(if s.is_zh {
                format!("最近 {} 次采样 · 每秒一次", usage.len())
            } else if usage.len() == 1 {
                "1 sample · 1 per second".into()
            } else {
                format!("{} samples · 1 per second", usage.len())
            });
        let content = div()
            .flex()
            .flex_col()
            .gap(px(if compact { 2. } else { 10. }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(title(s.trend))
                    .child(caption),
            )
            .child(
                row(
                    s.group_physical,
                    available(
                        m.physical.total_bytes != 0,
                        format!("{:.2}%", m.physical.percent()),
                    ),
                    pal,
                )
                .text_color(rgb(pal.accent)),
            )
            .when(!usage.is_empty(), |d| d.child(chart(usage, pal, compact)))
            .child(div().h(px(1.)).bg(rgb(pal.border)))
            .child(row(
                s.local("已提交 / 上限", "Commit / limit"),
                available(
                    m.commit_limit_bytes != 0,
                    format!(
                        "{} / {}",
                        format_bytes(m.commit_total_bytes),
                        format_bytes(m.commit_limit_bytes)
                    ),
                ),
                pal,
            ))
            .child(row(
                s.local("待机内存", "Standby"),
                available(m.memory_lists_available, format_bytes(m.standby_bytes)),
                pal,
            ))
            .child(row(
                s.local("已修改页面", "Modified"),
                available(m.memory_lists_available, format_bytes(m.modified_bytes)),
                pal,
            ))
            .child(div().h(px(1.)).bg(rgb(pal.border)))
            .child(
                div().flex().justify_between().children(
                    [
                        (s.local("进程", "Processes"), m.process_count),
                        (s.local("线程", "Threads"), m.thread_count),
                        (s.local("句柄", "Handles"), m.handle_count),
                    ]
                    .into_iter()
                    .map(|(label, value)| {
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_xs().text_color(rgb(pal.muted)).child(label))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(available(m.page_size != 0, value.to_string())),
                            )
                    }),
                ),
            );
        self.info_dialog(pal, cx, content)
    }

    pub(super) fn report_header(
        &self,
        populated: bool,
        pal: &Palette,
        s: &'static Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let daily = self.ui.info == Some(Info::Daily);
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(title(if daily {
                s.local("按日汇总", "Daily log")
            } else {
                s.history
            }))
            .child(
                div()
                    .id("open-daily")
                    .text_xs()
                    .text_color(rgb(pal.accent))
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if daily {
                            this.ui.info = Some(Info::History);
                            cx.notify();
                        } else {
                            this.show_daily(cx)
                        }
                    }))
                    .child(if daily {
                        s.local("最近清理", "Recent")
                    } else {
                        s.local("按日汇总", "Daily log")
                    }),
            )
            .when(populated, |d| {
                d.child(
                    div()
                        .id("export-csv")
                        .px(px(9.))
                        .py(px(4.))
                        .text_xs()
                        .bg(rgb(pal.surface_active))
                        .text_color(rgb(pal.accent))
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(pal.surface_hover)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.file_action(win::FileAction::Report, cx)
                        }))
                        .child(s.local("导出 CSV", "Export CSV")),
                )
            })
    }

    pub(super) fn render_history(
        &self,
        pal: &Palette,
        s: &'static Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let records = &self.monitor.history;
        let content = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.report_header(!records.is_empty(), pal, s, cx))
            .child(div().text_xs().text_color(rgb(pal.muted)).child(s.local(
                "本次运行最近 20 次清理 · 物理内存占用变化",
                "Last 20 this session · Change in RAM usage",
            )))
            .when(!records.is_empty(), |d| {
                d.child(div().text_sm().child(self.monitor.summary(s)))
            })
            .when(records.is_empty(), |d| {
                d.child(
                    div()
                        .py(px(20.))
                        .text_center()
                        .child(s.local("本次运行尚未清理内存", "No cleanups yet.")),
                )
            })
            .children(records.iter().map(|record| {
                let report = &record.report;
                let ok = report.all_ok();
                let success = report.steps.len() - report.failed().count();
                let delta = match record.change() {
                    Some(0) => s.local("占用未变", "Unchanged").to_owned(),
                    Some(n) => format!("{} {}", if n > 0 { "−" } else { "+" }, change_size(n)),
                    None => "—".to_owned(),
                };
                let color = if !ok { pal.warning } else { pal.accent };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(10.))
                    .bg(rgb(pal.bg))
                    .rounded(px(8.))
                    .child(row(record.source(s), delta, pal))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(div().text_color(rgb(pal.muted)).child(record.stamp.clone()))
                            .child(div().text_color(rgb(color)).child(format!(
                                "{success}/{} {}",
                                report.steps.len(),
                                s.local("成功", "passed")
                            ))),
                    )
                    .when(!ok, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(rgb(pal.warning))
                                .child(record.failures(s)),
                        )
                    })
            }));
        self.info_dialog(pal, cx, content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mr_core::{REGION_STANDBY, REGION_WORKING_SET, StepResult, memory::MemoryObject};

    fn snapshot(mb: u64) -> MemorySnapshot {
        MemorySnapshot {
            physical: MemoryObject {
                total_bytes: 100 << 20,
                used_bytes: mb << 20,
                free_bytes: (100 - mb) << 20,
            },
            ..Default::default()
        }
    }

    fn report() -> CleanReport {
        CleanReport {
            before: snapshot(80),
            after: snapshot(70),
            steps: vec![StepResult {
                label: "工作集",
                ok: true,
                code: 0,
            }],
        }
    }

    #[test]
    fn report_orders_records_and_omits_missing_values() {
        let mut monitor = Monitor::default();
        monitor.record(
            "first".into(),
            REGION_WORKING_SET,
            CleanTrigger::Manual,
            report(),
        );
        let mut failed = report();
        failed.after = MemorySnapshot::default();
        failed.steps[0].ok = false;
        failed.steps[0].code = 5;
        monitor.record(
            "second".into(),
            REGION_WORKING_SET,
            CleanTrigger::Interval,
            failed,
        );
        let csv = monitor.csv();
        let lines = csv.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), 3);
        assert!(lines[1].starts_with("first,Manual,0x01,83886080,73400320,-10485760,1,1,"));
        assert!(lines[2].contains("83886080,,,0,1,\"Working set (0x5)\""));
        assert_eq!(
            monitor.summary(Lang::En.strings()),
            "1/2 passed · Avg. change -10.0 MB"
        );
    }

    #[test]
    fn trend_retains_last_valid_samples() {
        let mut monitor = Monitor::default();
        for i in 0..=100 {
            monitor.sample(&snapshot(i));
        }
        monitor.sample(&MemorySnapshot::default());
        assert_eq!(monitor.usage.len(), 60);
        assert_eq!(monitor.usage.front(), Some(&41.));
        assert_eq!(monitor.usage.back(), Some(&100.));
        assert_eq!(chart_range(&monitor.usage), (40., 100.));
    }

    #[test]
    fn constant_usage_has_nonzero_chart_height() {
        for value in [0., 50., 100.] {
            let (low, high) = chart_range(&VecDeque::from([value]));
            assert!(low < high && low <= value && value <= high);
            assert!(low >= 0. && high <= 100.);
        }
    }

    #[test]
    fn history_is_bounded_and_newest_first() {
        let mut monitor = Monitor::default();
        for i in 1..=25 {
            monitor.record(
                i.to_string(),
                REGION_WORKING_SET,
                CleanTrigger::Manual,
                report(),
            );
        }
        assert_eq!(monitor.history.len(), 20);
        assert_eq!(monitor.history[0].stamp, "25");
        assert_eq!(monitor.history[19].stamp, "6");
    }

    #[test]
    fn history_localizes_failures_using_the_original_mask() {
        let mut monitor = Monitor::default();
        let mut report = report();
        report.steps.push(StepResult {
            label: "待机列表",
            ok: false,
            code: 5,
        });
        let record = monitor.record(
            String::new(),
            REGION_WORKING_SET | REGION_STANDBY,
            CleanTrigger::Both,
            report,
        );
        assert_eq!(record.failures(Lang::Zh.strings()), "待机列表 (0x5)");
        assert_eq!(record.failures(Lang::En.strings()), "Standby list (0x5)");
    }

    #[test]
    fn status_distinguishes_growth_and_missing_readings_from_reclaimed_memory() {
        let mut record = CleanRecord {
            stamp: String::new(),
            mask: REGION_WORKING_SET,
            trigger: CleanTrigger::Manual,
            report: report(),
        };
        let s = Lang::Zh.strings();
        assert_eq!(record.status(s), "清理完成，释放 10 MB");
        record.report.after = snapshot(85);
        assert_eq!(record.status(s), "清理后占用增加 5 MB");
        record.report.after.physical.used_bytes = record.report.before.physical.used_bytes + 4096;
        assert_eq!(record.status(s), "清理后占用增加 <1 MB");
        record.report.after = snapshot(80);
        assert_eq!(record.status(s), "清理完成，占用未变");
        record.report.after = MemorySnapshot::default();
        assert_eq!(record.change(), None);
    }
}
