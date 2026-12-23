//! 配置导入需确认，成功写入磁盘后才更新当前进程、热键和托盘。
use super::*;
use win::FileAction;

impl State {
    pub(super) fn file_action(&mut self, action: FileAction, cx: &mut Context<Self>) {
        let Some(hwnd) = self.ui.hwnd else { return };
        let s = self.strings();
        let result = win::choose_file(hwnd, action).and_then(|path| {
            let Some(path) = path else { return Ok(()) };
            let ext = if action == FileAction::Report {
                "csv"
            } else {
                "ini"
            };
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ext))
            {
                return Err(format!(
                    "{} .{ext}",
                    s.local("文件扩展名应为", "Expected extension")
                ));
            }
            match action {
                FileAction::Import => {
                    let settings = Settings::import(&path).map_err(|e| {
                        format!("{} {e}", s.local("配置读取失败", "Cannot read settings"))
                    })?;
                    self.ui.pending_import = Some(settings);
                    self.ui.confirm_dont_ask = false;
                    self.ui.confirm = Some(Confirm::Import);
                }
                FileAction::Export => {
                    self.settings.save(&path).map_err(|e| e.to_string())?;
                    self.status = s.local("已导出配置", "Settings exported").into();
                    self.tone = Tone::Success;
                }
                FileAction::Report => {
                    let csv = if self.ui.info == Some(Info::Daily) {
                        let Some(Ok(report)) = &self.daily else {
                            return Ok(());
                        };
                        report.csv()
                    } else {
                        self.monitor.csv()
                    };
                    mr_core::settings::save_atomic(&path, csv.as_bytes())
                        .map_err(|e| e.to_string())?;
                    self.status = s.local("已导出清理报表", "Report exported").into();
                    self.tone = Tone::Success;
                    self.ui.info = None;
                }
            }
            Ok(())
        });
        if let Err(err) = result {
            self.ui.info = None;
            self.status = err.into();
            self.tone = Tone::Danger;
        }
        cx.notify();
    }

    pub(super) fn import_summary(&self, s: &Strings) -> String {
        let Some(next) = &self.ui.pending_import else {
            return String::new();
        };
        let mut parts = vec![format!("{} {}", s.regions, next.reduct_mask.count_ones())];
        if next.autoreduct_enable {
            parts.push(format!("{}%", next.autoreduct_value));
        }
        if next.autoreduct_interval_enable {
            parts.push(format!("{} {}", next.autoreduct_interval_value, s.minutes));
        }
        if !next.autoreduct_enable && !next.autoreduct_interval_enable {
            parts.push(s.local("自动清理关闭", "Auto cleanup off").into());
        }
        if next.reduct_mask & REGION_FREEZES != 0 {
            parts.push(
                s.local(
                    "含可能引发卡顿的区域",
                    "Includes areas that may cause stutters",
                )
                .into(),
            );
        }
        parts.join(" · ")
    }

    pub(super) fn apply_import(&mut self, cx: &mut Context<Self>) {
        let Some(mut next) = self.ui.pending_import.take() else {
            return;
        };
        next.statistic_last_reduct = self.settings.statistic_last_reduct;
        next.skip_uac_warning = self.settings.skip_uac_warning;
        if let Err(err) = next.save(&self.config_path) {
            self.status = format!("{}{}", self.strings().status_saved_error, err).into();
            self.tone = Tone::Danger;
            return;
        }
        self.settings = next;
        self.pressure = PressureWatch::default();
        self.apply_always_on_top(self.settings.always_on_top);
        self.status = self
            .strings()
            .local("配置已导入", "Settings imported")
            .into();
        self.tone = Tone::Success;
        self.sync_tray(cx);
    }
}
