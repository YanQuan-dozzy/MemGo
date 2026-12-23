//! 从已有 memgo.log 生成按日汇总，不额外保存清理明细。
use super::*;
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read};

#[derive(Default)]
struct Day {
    total: u64,
    passed: u64,
    readings: u64,
    change: i128,
}

#[derive(Default)]
pub(super) struct Report(BTreeMap<String, Day>);

fn parse_line(line: &str) -> Option<(&str, bool, Option<i64>)> {
    let mut fields = line.split_ascii_whitespace();
    let date = fields.next()?.strip_prefix('[')?;
    if date.len() != 10
        || !date.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return None;
    }
    let time = fields.next()?.strip_suffix(']')?;
    if time.len() != 8
        || !time.bytes().enumerate().all(|(i, b)| {
            if i == 2 || i == 5 {
                b == b':'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return None;
    }
    // 上面已验证定长 ASCII 格式。无效日期不能挤掉最近 30 天中的有效记录。
    let year = date[..4].parse::<u32>().ok()?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match &date[5..7] {
        "02" if leap => 29,
        "02" => 28,
        "04" | "06" | "09" | "11" => 30,
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
        _ => return None,
    };
    if year == 0
        || !(1..=days).contains(&date[8..].parse::<u8>().ok()?)
        || &time[..2] > "23"
        || &time[3..5] > "59"
        || &time[6..] > "59"
    {
        return None;
    }
    let mask = u32::from_str_radix(fields.next()?.strip_prefix("mask=0x")?, 16).ok()?;
    if mask == 0 || mask & !REGION_ALL != 0 {
        return None;
    }
    let value = fields.next()?.strip_prefix("freed=")?;
    let freed = if value == "NA" {
        None
    } else {
        Some(value.parse().ok()?)
    };
    if fields.next()? != "bytes" {
        return None;
    }
    let passed = fields.next()?.strip_prefix("ok=")?.parse().ok()?;
    fields.next().is_none().then_some((date, passed, freed))
}

impl Report {
    pub(super) fn read(mut reader: impl BufRead) -> io::Result<Self> {
        // 正常日志行不到 100 字节。损坏或缺少换行时，不为整份日志分配内存。
        const MAX_LINE: usize = 256;
        let mut days = BTreeMap::<String, Day>::new();
        let mut line = Vec::with_capacity(MAX_LINE);
        loop {
            line.clear();
            let len = reader
                .by_ref()
                .take(MAX_LINE as u64)
                .read_until(b'\n', &mut line)?;
            if len == 0 {
                break;
            }
            if len == MAX_LINE && !line.ends_with(b"\n") {
                reader.skip_until(b'\n')?;
                continue;
            }
            let Some((date, ok, freed)) = std::str::from_utf8(&line).ok().and_then(parse_line)
            else {
                continue;
            };
            let day = days.entry(date.into()).or_default();
            day.total += 1;
            day.passed += u64::from(ok);
            if let Some(bytes) = freed {
                day.readings += 1;
                day.change -= i128::from(bytes);
            }
            if days.len() > 30 {
                days.pop_first();
            }
        }
        Ok(Self(days))
    }

    fn load(path: PathBuf) -> io::Result<Self> {
        match std::fs::File::open(path) {
            Ok(file) => Self::read(BufReader::new(file)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn csv(&self) -> String {
        use std::fmt::Write;
        let mut csv =
            String::from("\u{feff}date,cleanups,passed,valid_readings,mean_change_bytes\r\n");
        for (date, day) in &self.0 {
            let mean = if day.readings == 0 {
                String::new()
            } else {
                (day.change / i128::from(day.readings)).to_string()
            };
            let _ = write!(
                csv,
                "{date},{},{},{},{mean}\r\n",
                day.total, day.passed, day.readings
            );
        }
        csv
    }
}

impl State {
    pub(super) fn show_daily(&mut self, cx: &mut Context<Self>) {
        self.ui.info = Some(Info::Daily);
        cx.notify();
        self.daily = None;
        let path = self.config_path.with_file_name("memgo.log");
        let load = cx
            .background_executor()
            .spawn(async move { Report::load(path) });
        // 新记录写入后取消上一次读取的回调，避免过期结果覆盖新日报。
        self.daily_task = Some(cx.spawn(async move |this, cx| {
            let report = load.await.map_err(|err| err.to_string());
            let _ = this.update(cx, |state, cx| {
                state.daily = Some(report);
                cx.notify();
            });
        }));
    }

    pub(super) fn render_daily(
        &self,
        pal: &Palette,
        s: &'static Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let populated = matches!(&self.daily, Some(Ok(report)) if !report.0.is_empty());
        let content = div().flex().flex_col().gap(px(12.))
            .child(self.report_header(populated, pal, s, cx))
            .child(div().text_xs().text_color(rgb(pal.muted)).child(
                s.local("memgo.log · 最近 30 个有记录的日期", "memgo.log · Last 30 logged days")))
            .child(match &self.daily {
                None => div().child(s.local("读取中…", "Loading…")),
                Some(Err(err)) => div().text_color(rgb(pal.danger)).child(err.clone()),
                Some(Ok(report)) if report.0.is_empty() => div().text_sm().child(s.local(
                    "没有可用记录。在「设置 → 高级」启用清理日志后，后续清理将计入日报。",
                    "No log entries. Enable logging in Settings → Advanced to include future cleanups.")),
                Some(Ok(report)) => div().flex().flex_col().gap(px(8.))
                    .child(day_row(s.local("日期", "Date"), s.local("成功 / 总计", "Passed / all").into(), s.local("平均占用变化", "Avg. change").into()).text_color(rgb(pal.muted)))
                    .children(report.0.iter().rev().map(|(date, day)| {
                        let mean = if day.readings == 0 { "—".to_owned() } else {
                            format!("{:+.1} MB", day.change as f64 / day.readings as f64 / 1048576.)
                        };
                        day_row(date, format!("{} / {}", day.passed, day.total), mean)
                    })),
            });
        self.info_dialog(pal, cx, content)
    }
}

fn day_row(date: &str, passed: String, mean: String) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .text_sm()
        .child(div().flex_1().child(date.to_owned()))
        .child(div().w(px(88.)).text_center().child(passed))
        .child(div().flex_1().text_right().child(mean))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_summary_ignores_invalid_lines_and_missing_deltas() {
        let input = b"[2026-12-20 09:00:00] mask=0xE7 freed=120 bytes ok=true\ninvalid\n[2026-12-20 10:00:00] mask=0xE7 freed=-20 bytes ok=false\n[2026-12-20 11:00:00] mask=0x01 freed=NA bytes ok=true\n";
        let report = Report::read(&input[..]).unwrap();
        assert_eq!(report.csv().lines().nth(1), Some("2026-12-20,3,2,2,-50"));
    }

    #[test]
    fn damaged_lines_do_not_hide_or_distort_valid_days() {
        let mut log = b"[2024-02-29 23:59:59] mask=0xE7 freed=10 bytes ok=true\r\n\xff\n".to_vec();
        log.extend([b' '; 8192]);
        log.extend_from_slice(b"[2026-01-01 00:00:00] mask=0x01 freed=99 bytes ok=true\n");
        for stamp in [
            "2026-02-29 01:00:00",
            "2026-04-31 12:00:00",
            "2026-01-01 24:00:00",
            "2026-13-01 11:11:11",
        ] {
            log.extend_from_slice(
                format!("[{stamp}] mask=0x01 freed=99 bytes ok=true\n").as_bytes(),
            );
        }
        log.extend_from_slice(b"[2026-01-01 01:00:00] mask=0x100 freed=1 bytes ok=true\n[2026-01-01 02:00:00] mask=0x01 freed=NA bytes ok=false");
        let report = Report::read(log.as_slice()).unwrap();
        assert_eq!(
            report.csv().lines().skip(1).collect::<Vec<_>>(),
            ["2024-02-29,1,1,1,-10", "2026-01-01,1,0,0,"]
        );
    }

    #[test]
    fn keeps_latest_thirty_dates_even_if_log_is_out_of_order() {
        let data = (1..=31)
            .rev()
            .map(|n| format!("[2026-01-{n:02} 09:00:00] mask=0x01 freed=0 bytes ok=true\n"))
            .collect::<String>();
        let report = Report::read(data.as_bytes()).unwrap();
        assert_eq!(report.0.len(), 30);
        assert!(!report.0.contains_key("2026-01-01"));
    }
}
