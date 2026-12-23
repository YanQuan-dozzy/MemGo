//! 界面组件：菜单栏、指标面板、分裂按钮、设置页、对话框。

use super::*;

const ROW_H: f32 = 30.0;

/// 8 个清理区域复选框的固定 id
const REGION_IDS: [&str; 8] = [
    "reg-ws", "reg-sfc", "reg-mfc", "reg-mpl", "reg-sbl", "reg-sbp0", "reg-rc", "reg-cml",
];

use super::editor::{Field, hotkey_label};
use crate::theme::colorref_rgb;

use crate::icons::Icon;

fn text_row(pal: &Palette, label: &str, value: String) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .py(px(4.))
        .child(
            div()
                .text_xs()
                .text_color(rgb(pal.muted))
                .child(label.to_string()),
        )
        .child(
            div()
                .text_sm()
                .truncate()
                .text_ellipsis_start()
                .child(value),
        )
}

fn section_title(pal: &Palette, title: &str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .pb(px(4.))
        .child(
            div()
                .text_xs()
                .text_color(rgb(pal.muted))
                .child(title.to_string()),
        )
        .child(div().flex_1().h(px(1.)).bg(rgb(pal.border)))
}

fn card(pal: &Palette) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .p(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(pal.border))
        .bg(rgb(pal.surface))
}

impl State {
    // ---------- 主界面 ----------

    pub(super) fn render_menu_bar(
        &self,
        pal: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = self.strings();
        let entries = [
            (Menu::File, s.file),
            (Menu::View, s.view),
            (Menu::Settings, s.settings_menu),
            (Menu::Help, s.help),
        ];
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(40.))
            .px(px(8.))
            .bg(rgb(pal.surface))
            .border_b_1()
            .border_color(rgb(pal.border))
            .children(entries.into_iter().map(|(menu, label)| {
                div()
                    .id(SharedString::from(format!("menu-{menu:?}")))
                    .w(px(MENU_BUTTON_WIDTH))
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(self.ui.menu == Some(menu), |d| {
                        d.bg(rgb(pal.surface_active)).text_color(rgb(pal.accent))
                    })
                    .hover(|style| style.bg(rgb(pal.surface_hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ui.menu = (this.ui.menu != Some(menu)).then_some(menu);
                        cx.notify();
                    }))
                    .child(label)
            }))
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .pr(px(4.))
                    .text_xs()
                    .text_color(rgb(if self.elevated { pal.accent } else { pal.muted }))
                    .child(if self.elevated {
                        Icon::Shield.draw(15., pal.accent)
                    } else {
                        Icon::Lock.draw(14., pal.muted)
                    })
                    .child(if self.elevated {
                        s.administrator
                    } else {
                        s.standard_user
                    }),
            )
    }

    pub(super) fn render_info(
        &self,
        pal: &Palette,
        viewport: gpui::Size<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = self.strings();
        let height = f32::from(viewport.height);
        let short = height < 555.;
        let wide = viewport.width >= px(760.) && viewport.width > viewport.height * 1.25;
        let compact = short && !wide;
        // 为菜单、底部操作栏、内外间距留出空间。
        let row_height = if wide {
            (height - if short { 132. } else { 164. }).clamp(215., 380.)
        } else if compact {
            ((height - 144.) / 3.).floor().max(72.)
        } else {
            ((height - 188.) / 3.).floor().clamp(122., 184.)
        };
        let groups = [
            (s.group_physical, self.snapshot.physical, Icon::Memory),
            (s.group_virtual, self.snapshot.page_file, Icon::File),
            (s.group_system, self.snapshot.system_cache, Icon::Chip),
        ];
        div()
            .flex()
            .when(!wide, |d| d.flex_col())
            .items_start()
            .gap(px(if compact { 6. } else { 12. }))
            .children(
                groups
                    .into_iter()
                    .enumerate()
                    .map(|(index, (title, obj, glyph))| {
                        let collapsed = self.ui.collapsed[index];
                        let percent = obj.percent();
                        let color = pal.metrics[index];
                        let (bar, ink) = if percent >= self.settings.tray_level_danger as f64 {
                            (colorref_rgb(self.settings.tray_color_danger), pal.danger)
                        } else if percent >= self.settings.tray_level_warning as f64 {
                            (colorref_rgb(self.settings.tray_color_warning), pal.warning)
                        } else {
                            (color, pal.text)
                        };
                        let header = div()
                            .id(("group", index))
                            .flex()
                            .items_center()
                            .gap(px(if compact { 6. } else { 9. }))
                            .h(px(if compact { 20. } else { 36. }))
                            .cursor_pointer()
                            .rounded(px(6.))
                            .hover(|style| style.bg(rgb(pal.surface_hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ui.collapsed[index] = !this.ui.collapsed[index];
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .size(px(if compact { 20. } else { 32. }))
                                    .rounded(px(8.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(rgb(color).alpha(0.11))
                                    .text_color(rgb(color))
                                    .child(glyph.draw(if compact { 15. } else { 20. }, color)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(if compact || wide { 14. } else { 16. }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .when(!wide, |d| {
                                d.child(
                                    div()
                                        .text_size(px(if compact { 16. } else { 21. }))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ink))
                                        .child(format!("{percent:.3}%")),
                                )
                            })
                            .child(
                                if collapsed { Icon::Down } else { Icon::Up }.draw(14., pal.muted),
                            );
                        let stats = [
                            (s.used, obj.used_bytes),
                            (s.free, obj.free_bytes),
                            (s.total, obj.total_bytes),
                        ];
                        card(pal)
                            .flex_shrink_0()
                            .when(wide, |d| d.flex_1().min_w_0())
                            .when(!wide, |d| d.w_full())
                            .px(px(if compact { 10. } else { 15. }))
                            .py(px(if compact { 4. } else { 13. }))
                            .justify_between()
                            .h(px(if collapsed {
                                if compact {
                                    32.
                                } else if wide {
                                    108.
                                } else {
                                    64.
                                }
                            } else {
                                row_height
                            }))
                            .child(header)
                            .when(wide, |d| {
                                d.child(
                                    div()
                                        .text_size(px(26.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ink))
                                        .child(format!("{percent:.3}%")),
                                )
                            })
                            .when(!collapsed, |d| {
                                d.child(
                                    div()
                                        .h(px(if compact { 4. } else { 6. }))
                                        .rounded(px(3.))
                                        .bg(rgb(pal.border))
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative((percent / 100.).clamp(0., 1.) as f32))
                                                .rounded(px(3.))
                                                .bg(rgb(bar)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .when(wide, |d| d.flex_col().gap(px(6.)))
                                        .when(!wide, |d| {
                                            d.items_center().h(px(if compact { 32. } else { 42. }))
                                        })
                                        .justify_between()
                                        .children(stats.into_iter().enumerate().map(
                                            |(i, (label, bytes))| {
                                                div()
                                                    .flex()
                                                    .when(wide, |d| {
                                                        d.items_center().justify_between()
                                                    })
                                                    .when(!wide, |d| d.flex_col().flex_1())
                                                    .when(i > 0 && !wide, |d| {
                                                        d.pl(px(12.))
                                                            .border_l_1()
                                                            .border_color(rgb(pal.border))
                                                    })
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .line_height(px(if compact {
                                                                14.
                                                            } else {
                                                                16.
                                                            }))
                                                            .text_color(rgb(pal.muted))
                                                            .child(label),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(if compact {
                                                                13.
                                                            } else {
                                                                15.
                                                            }))
                                                            .line_height(px(if compact {
                                                                18.
                                                            } else {
                                                                24.
                                                            }))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(format_bytes(bytes)),
                                                    )
                                            },
                                        )),
                                )
                            })
                    }),
            )
    }

    pub(super) fn render_action_bar(
        &self,
        pal: &Palette,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = self.strings();
        let count = self.settings.reduct_mask.count_ones();
        let busy = self.busy();
        let enabled = !busy && count != 0;
        let selected = if s.is_zh {
            format!("已选 {count} 个区域")
        } else {
            format!("{count} areas selected")
        };
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(if compact { 6. } else { 10. }))
            .px(px(if compact { 12. } else { 16. }))
            .pb(px(if compact { 10. } else { 16. }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_xs()
                    .child(
                        div()
                            .size(px(7.))
                            .rounded_full()
                            .bg(if self.tone == Tone::Normal {
                                rgb(pal.accent)
                            } else {
                                self.tone.color(pal)
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(self.tone.color(pal))
                            .child(self.status.clone()),
                    )
                    .child(
                        div()
                            .id("choose-regions")
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .cursor_pointer()
                            .text_color(rgb(pal.muted))
                            .hover(|style| style.text_color(rgb(pal.accent)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ui.page = Some(Page::Memory);
                                cx.notify();
                            }))
                            .child(Icon::Sliders.draw(15., pal.muted))
                            .child(selected),
                    ),
            )
            .child(
                div()
                    .flex()
                    .h(px(if compact { 40. } else { 46. }))
                    .rounded(px(9.))
                    .overflow_hidden()
                    .bg(rgb(pal.accent))
                    .text_color(rgb(pal.on_accent))
                    .child(
                        div()
                            .id("clean-main")
                            .flex()
                            .gap(px(9.))
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .when(enabled, |d| {
                                d.cursor_pointer()
                                    .hover(|style| style.bg(rgb(pal.accent_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request_clean(this.settings.reduct_mask, cx)
                                    }))
                            })
                            .when(!enabled, |d| {
                                d.bg(rgb(pal.border)).text_color(rgb(pal.muted))
                            })
                            .child(
                                if busy { Icon::Clock } else { Icon::Broom }
                                    .draw(19., if enabled { pal.on_accent } else { pal.muted }),
                            )
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(if self.elevating {
                                        s.status_elevating
                                    } else if busy {
                                        s.status_cleaning
                                    } else if count == 0 {
                                        s.local("请先选择清理区域", "Select areas first")
                                    } else {
                                        s.clean
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("clean-regions")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(52.))
                            .border_l_1()
                            .border_color(rgb(pal.on_accent).alpha(0.35))
                            .when(!busy, |d| {
                                d.cursor_pointer()
                                    .hover(|style| style.bg(rgb(pal.accent_hover)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ui.regions_popup = true;
                                        cx.notify();
                                    }))
                            })
                            .child(Icon::Down.draw(17., pal.on_accent)),
                    ),
            )
    }

    // ---------- 下拉面板 ----------

    fn menu_row(
        &self,
        id: &'static str,
        label: String,
        checked: Option<bool>,
        enabled: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut State, &mut Context<State>) + 'static,
    ) -> impl IntoElement {
        let pal = self.palette();
        let glyph = match id {
            "m-settings" | "open-preferences" => Icon::Settings,
            "m-exit" => Icon::Exit,
            "m-top" => Icon::Pin,
            "m-dark" => Icon::Moon,
            "m-confirm" | "m-skipuac" => Icon::Shield,
            "m-startmin" => Icon::Minimize,
            "m-autorun" => Icon::Power,
            "m-zh" | "m-en" | "m-lang-auto" => Icon::Globe,
            "m-config" | "m-import" => Icon::Folder,
            "m-export" | "m-report" => Icon::File,
            "m-trend" => Icon::Trend,
            "m-processes" => Icon::Layers,
            "m-widget" => Icon::Tray,
            "m-history" | "m-daily" => Icon::Clock,
            "m-guide" => Icon::Book,
            "m-about" => Icon::Info,
            "reg-mpl" | "reg-sbl" => Icon::Warn,
            "reg-ws" => Icon::Memory,
            "reg-sfc" | "reg-mfc" => Icon::File,
            "reg-rc" => Icon::Chip,
            _ => Icon::Layers,
        };
        let mut row = div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .min_h(px(
                if REGION_IDS.contains(&id) || self.ui.menu == Some(Menu::View) {
                    26.
                } else {
                    30.
                },
            ))
            .rounded(px(6.))
            .text_sm()
            .child(glyph.draw(
                16.,
                if matches!(glyph, Icon::Warn) {
                    pal.warning
                } else {
                    pal.muted
                },
            ))
            .child(div().flex_1().min_w_0().child(label));

        if enabled {
            row = row
                .cursor_pointer()
                .hover(|style| style.bg(rgb(pal.surface_hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ui.menu = None;
                    this.ui.regions_popup = false;
                    action(this, cx);
                    cx.notify();
                }));
        } else {
            row = row.text_color(rgb(pal.muted));
        }

        if checked == Some(true) {
            row = row.child(Icon::Check.draw(16., pal.accent));
        }

        row
    }

    pub(super) fn render_menu(
        &self,
        menu: Menu,
        pal: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let strings = self.strings();
        let mut rows: Vec<gpui::AnyElement> = Vec::new();

        match menu {
            Menu::File => {
                rows.push(
                    self.menu_row(
                        "m-settings",
                        format!("{}    F2", strings.settings_item),
                        None,
                        true,
                        cx,
                        |this, cx| {
                            this.ui.page = Some(Page::General);
                            cx.notify();
                        },
                    )
                    .into_any_element(),
                );
                for (id, text, action, enabled) in [
                    (
                        "m-import",
                        strings.local("导入配置…", "Import settings…"),
                        win::FileAction::Import,
                        !self.busy(),
                    ),
                    (
                        "m-export",
                        strings.local("导出配置…", "Export settings…"),
                        win::FileAction::Export,
                        true,
                    ),
                    (
                        "m-report",
                        strings.local("导出清理报表…", "Export report…"),
                        win::FileAction::Report,
                        self.monitor.has_records(),
                    ),
                ] {
                    rows.push(
                        self.menu_row(id, text.into(), None, enabled, cx, move |this, cx| {
                            this.file_action(action, cx)
                        })
                        .into_any_element(),
                    );
                }
                rows.push(
                    self.menu_row(
                        "m-daily",
                        strings
                            .local("清理日志按日汇总", "Daily log summary")
                            .into(),
                        None,
                        true,
                        cx,
                        Self::show_daily,
                    )
                    .into_any_element(),
                );
                rows.push(div().h(px(1.)).bg(rgb(pal.border)).into_any_element());
                rows.push(
                    self.menu_row("m-exit", strings.exit.into(), None, true, cx, |_, cx| {
                        cx.quit()
                    })
                    .into_any_element(),
                );
            }
            Menu::View => {
                for (id, label, shortcut, info) in [
                    ("m-trend", strings.trend, "F3", Info::Trend),
                    ("m-history", strings.history, "F4", Info::History),
                    (
                        "m-processes",
                        strings.local("进程排行", "Top processes"),
                        "F5",
                        Info::Processes,
                    ),
                ] {
                    rows.push(
                        self.menu_row(
                            id,
                            format!("{label}    {shortcut}"),
                            None,
                            true,
                            cx,
                            move |this, cx| {
                                if info == Info::Processes {
                                    this.show_processes(cx);
                                } else {
                                    this.ui.info = Some(info);
                                }
                            },
                        )
                        .into_any_element(),
                    );
                }
                rows.push(
                    self.menu_row(
                        "m-widget",
                        strings
                            .local("桌面悬浮窗    F6", "Mini monitor    F6")
                            .into(),
                        Some(self.widget.is_some()),
                        !self.widget_opening,
                        cx,
                        Self::toggle_widget,
                    )
                    .into_any_element(),
                );
                rows.push(div().h(px(1.)).bg(rgb(pal.border)).into_any_element());
                rows.push(
                    self.menu_row(
                        "m-top",
                        strings.always_on_top.into(),
                        Some(self.settings.always_on_top),
                        true,
                        cx,
                        |this, cx| {
                            this.settings.always_on_top = !this.settings.always_on_top;
                            this.apply_always_on_top(this.settings.always_on_top);
                            this.persist(cx);
                        },
                    )
                    .into_any_element(),
                );
                rows.push(
                    self.menu_row(
                        "m-dark",
                        strings.dark_theme.into(),
                        Some(self.settings.use_dark_theme),
                        true,
                        cx,
                        |this, cx| {
                            this.settings.use_dark_theme = !this.settings.use_dark_theme;
                            this.persist(cx);
                        },
                    )
                    .into_any_element(),
                );
                rows.push(
                    self.menu_row(
                        "m-confirm",
                        strings.confirm_before_clean.into(),
                        Some(self.settings.is_show_reduct_confirmation),
                        true,
                        cx,
                        |this, cx| {
                            this.settings.is_show_reduct_confirmation =
                                !this.settings.is_show_reduct_confirmation;
                            this.persist(cx);
                        },
                    )
                    .into_any_element(),
                );
                rows.push(div().h(px(1.)).bg(rgb(pal.border)).into_any_element());

                rows.push(
                    div()
                        .px(px(10.))
                        .text_xs()
                        .text_color(rgb(pal.muted))
                        .child(strings.language)
                        .into_any_element(),
                );
                for lang in [Lang::Zh, Lang::En] {
                    let checked =
                        !self.settings.language.is_empty() && self.settings.lang() == lang;
                    let id: &'static str = if lang == Lang::Zh { "m-zh" } else { "m-en" };
                    rows.push(
                        self.menu_row(
                            id,
                            lang.label().to_string(),
                            Some(checked),
                            true,
                            cx,
                            move |this, cx| {
                                this.set_language(Some(lang));
                                this.persist(cx);
                            },
                        )
                        .into_any_element(),
                    );
                }
                rows.push(
                    self.menu_row(
                        "m-lang-auto",
                        strings.follow_system.into(),
                        Some(self.settings.language.is_empty()),
                        true,
                        cx,
                        |this, cx| {
                            this.set_language(None);
                            this.persist(cx);
                        },
                    )
                    .into_any_element(),
                );
            }
            Menu::Settings => {
                rows.push(
                    self.menu_row(
                        "open-preferences",
                        format!("{}    F2", strings.settings_item),
                        None,
                        true,
                        cx,
                        |this, _| {
                            this.ui.page = Some(Page::General);
                        },
                    )
                    .into_any_element(),
                );
                rows.push(div().h(px(1.)).bg(rgb(pal.border)).into_any_element());
                rows.push(
                    self.menu_row(
                        "m-startmin",
                        strings.start_minimized.into(),
                        Some(self.settings.is_start_minimized),
                        true,
                        cx,
                        |this, cx| {
                            this.settings.is_start_minimized = !this.settings.is_start_minimized;
                            this.persist(cx);
                        },
                    )
                    .into_any_element(),
                );
                rows.push(
                    self.menu_row(
                        "m-autorun",
                        strings.start_with_windows.into(),
                        Some(self.autostart),
                        true,
                        cx,
                        |this, cx| {
                            let enable = !this.autostart;
                            this.set_autostart(enable);
                            this.persist(cx);
                        },
                    )
                    .into_any_element(),
                );
                // 跳过 UAC 需要管理员权限，与原版一致未提权时置灰
                rows.push(
                    self.menu_row(
                        "m-skipuac",
                        strings.skip_uac.into(),
                        Some(self.settings.skip_uac_warning),
                        self.elevated,
                        cx,
                        |this, cx| {
                            this.toggle_skip_uac();
                            this.persist(cx);
                        },
                    )
                    .into_any_element(),
                );
            }
            Menu::Help => {
                rows.push(
                    self.menu_row(
                        "m-guide",
                        strings.guide.into(),
                        None,
                        true,
                        cx,
                        |this, _| {
                            this.ui.info = Some(Info::Guide);
                        },
                    )
                    .into_any_element(),
                );
                rows.push(
                    self.menu_row(
                        "m-config",
                        strings.open_config.into(),
                        None,
                        true,
                        cx,
                        |this, cx| {
                            this.open_config(cx);
                        },
                    )
                    .into_any_element(),
                );
                rows.push(div().h(px(1.)).bg(rgb(pal.border)).into_any_element());
                rows.push(
                    self.menu_row(
                        "m-about",
                        format!("{}    F1", strings.about),
                        None,
                        true,
                        cx,
                        |this, cx| {
                            this.ui.info = Some(Info::About);
                            cx.notify();
                        },
                    )
                    .into_any_element(),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(4.))
            .w(px(menu.width()))
            .shadow_lg()
            .rounded(px(10.))
            .bg(rgb(pal.surface))
            .border_1()
            .border_color(rgb(pal.border))
            .children(rows)
    }

    pub(super) fn render_regions_popup(
        &self,
        pal: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut rows: Vec<gpui::AnyElement> = Vec::new();

        let s = self.strings();
        for (i, region) in REGIONS.into_iter().enumerate() {
            let enabled = self.region_supported(region.mask) && !self.busy();
            rows.push(
                self.menu_row(
                    REGION_IDS[i],
                    self.region_name(i),
                    None,
                    enabled,
                    cx,
                    move |this, cx| {
                        this.request_clean(region.mask, cx);
                    },
                )
                .into_any_element(),
            );
        }
        card(pal)
            .p(px(5.))
            .gap(px(0.))
            .shadow_lg()
            .w(px(300.))
            .child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .text_xs()
                    .text_color(rgb(pal.muted))
                    .child(s.local("仅清理一个区域", "Clean one area only")),
            )
            .children(rows)
            .child(
                div()
                    .px(px(10.))
                    .py(px(4.))
                    .text_xs()
                    .text_color(rgb(pal.warning))
                    .child(s.local("* 可能造成短暂卡顿", "* May briefly freeze the system")),
            )
    }

    fn region_name(&self, index: usize) -> String {
        let mask = REGIONS[index].mask;
        let suffix = match mask {
            REGION_REGISTRY_CACHE => " (Win 8.1+)",
            REGION_COMBINE_LISTS => " (Win 10+)",
            _ if mask & REGION_FREEZES != 0 => " *",
            _ => "",
        };
        format!("{}{suffix}", self.strings().region_names[index])
    }

    // ---------- 对话框 ----------

    pub(super) fn accept_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(confirm) = self.ui.confirm.take() else {
            return;
        };
        let dont_ask = self.ui.confirm_dont_ask;
        self.ui.confirm_dont_ask = false;

        match confirm {
            Confirm::Clean(mask) => {
                if dont_ask {
                    self.settings.is_show_reduct_confirmation = false;
                    self.persist(cx);
                }

                self.start_clean(mask, CleanTrigger::Manual, cx);
            }
            Confirm::Warning(mask) => {
                if dont_ask {
                    self.settings.is_show_warning_confirmation = false;
                    self.persist(cx);
                }

                self.apply_region_toggle(mask, cx);
            }
            Confirm::Reset => self.reset_settings(cx),
            Confirm::Import => self.apply_import(cx),
        }

        cx.notify();
    }

    pub(super) fn render_confirm(
        &self,
        pal: &Palette,
        strings: &'static Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let confirm = self.ui.confirm.unwrap_or(Confirm::Reset);

        let (title, text, names, can_dont_ask) = match confirm {
            Confirm::Clean(mask) => {
                let names = REGIONS
                    .iter()
                    .enumerate()
                    .filter(|(_, region)| mask & region.mask != 0)
                    .map(|(index, _)| strings.region_names[index])
                    .collect::<Vec<_>>()
                    .join(strings.local("、", ", "));

                (strings.confirm_title, strings.confirm_text, names, true)
            }
            Confirm::Warning(mask) => {
                let names = REGIONS
                    .iter()
                    .enumerate()
                    .find(|(_, region)| region.mask == mask)
                    .map(|(index, _)| strings.region_names[index].to_string())
                    .unwrap_or_default();

                (strings.warning_title, strings.warning_text, names, true)
            }
            Confirm::Reset => (strings.reset, strings.reset_confirm, String::new(), false),
            Confirm::Import => (
                strings.local("导入配置", "Import settings"),
                strings.local("替换当前配置？清理区域、自动清理和热键会随之更改。开机启动和上次清理时间保持不变。", "Replace current settings, including cleanup areas, automation and hotkeys? Startup and the last cleanup time will stay unchanged."),
                self.import_summary(strings),
                false,
            ),
        };

        let dont_ask = self.ui.confirm_dont_ask;
        let mut mark = div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(14.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(if dont_ask { pal.accent } else { pal.border }))
            .bg(if dont_ask {
                rgb(pal.accent)
            } else {
                rgb(pal.surface)
            });

        if dont_ask {
            mark = mark.child(Icon::Check.draw(12., pal.on_accent));
        }

        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(16.))
            .w(px(380.))
            .max_w(relative(0.91))
            .rounded(px(12.))
            .bg(rgb(pal.surface))
            .border_1()
            .border_color(rgb(pal.border))
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().text_sm().text_color(rgb(pal.muted)).child(text))
            .when(!names.is_empty(), |panel| {
                panel.child(div().text_xs().text_color(rgb(pal.text)).child(names))
            })
            .when(can_dont_ask, |panel| {
                panel.child(
                    div()
                        .id("confirm-dont-ask")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(26.))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.ui.confirm_dont_ask = !this.ui.confirm_dont_ask;
                            cx.notify();
                        }))
                        .child(mark)
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(pal.muted))
                                .child(strings.dont_ask_again),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("confirm-yes")
                            .flex_1()
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(rgb(pal.accent))
                            .text_color(rgb(pal.on_accent))
                            .text_sm()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.accept_confirm(cx);
                            }))
                            .child(strings.yes),
                    )
                    .child(
                        div()
                            .id("confirm-no")
                            .flex_1()
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(rgb(pal.surface_hover))
                            .text_sm()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ui.confirm = None;
                                this.ui.pending_import = None;
                                this.ui.confirm_dont_ask = false;
                                cx.notify();
                            }))
                            .child(strings.no),
                    ),
            )
    }

    pub(super) fn info_dialog(
        &self,
        pal: &Palette,
        cx: &mut Context<Self>,
        content: gpui::Div,
    ) -> impl IntoElement {
        div()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .w(px(364.))
            .max_w(relative(0.92))
            .max_h(relative(0.92))
            .rounded(px(14.))
            .bg(rgb(pal.surface))
            .border_1()
            .border_color(rgb(pal.border))
            .child(
                div()
                    .id("info-scroll")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
            )
            .child(
                div()
                    .id("info-close")
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .h(px(34.))
                    .rounded(px(7.))
                    .bg(rgb(pal.accent))
                    .text_color(rgb(pal.on_accent))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(pal.accent_hover)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ui.info = None;
                        cx.notify();
                    }))
                    .child(self.strings().close),
            )
    }

    pub(super) fn render_about(
        &self,
        pal: &Palette,
        s: &'static Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mark = std::sync::Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Png,
            include_bytes!("../../resources/app.png").to_vec(),
        ));
        let content = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(gpui::img(mark).size(px(52.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(19.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(s.app_name),
                            )
                            .child(div().text_xs().text_color(rgb(pal.muted)).child(format!(
                                "v{}  ·  {}  ·  GPUI",
                                env!("CARGO_PKG_VERSION"),
                                std::env::consts::ARCH
                            ))),
                    ),
            )
            .child(div().text_sm().child(s.about_text))
            .child(div().h(px(1.)).bg(rgb(pal.border)))
            .child(div().text_xs().text_color(rgb(pal.muted)).child(format!(
                "{}  ·  {}",
                s.local("原作 Henry++", "Original by Henry++"),
                env!("CARGO_PKG_LICENSE")
            )));
        self.info_dialog(pal, cx, content)
    }

    pub(super) fn render_guide(
        &self,
        pal: &Palette,
        s: &'static Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rows = [
            (
                Icon::Broom,
                s.clean,
                s.local(
                    "点击清理按钮会处理已选区域。右侧箭头可单独清理一个区域。",
                    "Clean selected areas with the main button. Use its arrow to clean just one.",
                ),
            ),
            (
                Icon::Clock,
                s.local("自动清理", "Automatic cleanup"),
                s.local(
                    "以管理员身份设置占用率或时间间隔。可要求持续达标，或在全屏时暂停自动清理。",
                    "As administrator, set a threshold or timer. You can require sustained usage or pause during fullscreen.",
                ),
            ),
            (
                Icon::Keyboard,
                s.local("快捷键", "Shortcuts"),
                s.local(
                    "F1 关于  ·  F2 设置  ·  F3 内存趋势  ·  F4 清理记录  ·  F5 进程排行  ·  F6 悬浮窗  ·  Enter 清理  ·  Esc 返回",
                    "F1 About  ·  F2 Settings  ·  F3 Memory trend  ·  F4 Cleanup history  ·  F5 Top processes  ·  F6 Mini monitor  ·  Enter Clean  ·  Esc Back",
                ),
            ),
            (
                Icon::Tray,
                s.page_tray,
                s.local(
                    "关闭窗口后可从托盘恢复。彻底退出请使用文件菜单中的退出。",
                    "Restore the window from the tray. Choose Exit in the File menu to quit.",
                ),
            ),
        ];
        let content = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s.guide),
            )
            .children(rows.into_iter().map(|(icon, title, body)| {
                div()
                    .flex()
                    .gap(px(10.))
                    .child(icon.draw(18., pal.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                            .child(div().text_sm().text_color(rgb(pal.muted)).child(body)),
                    )
            }));
        self.info_dialog(pal, cx, content)
    }

    // ---------- 通用控件 ----------

    fn check_row(
        &self,
        id: &'static str,
        label: String,
        checked: bool,
        enabled: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut State) + 'static,
    ) -> impl IntoElement {
        let pal = self.palette();
        let mut mark = div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(14.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(if checked { pal.accent } else { pal.border }))
            .bg(if checked {
                rgb(pal.accent)
            } else {
                rgb(pal.surface)
            });

        if checked {
            mark = mark.child(Icon::Check.draw(12., pal.on_accent));
        }

        let mut row = div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(ROW_H))
            .min_w_0()
            .px(px(4.))
            .rounded(px(6.))
            .child(mark.flex_shrink_0())
            .child(div().min_w_0().text_sm().child(label));

        if enabled {
            row = row
                .cursor_pointer()
                .hover(|style| style.bg(rgb(pal.surface_hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    action(this);
                    this.persist(cx);
                }));
        } else {
            row = row.text_color(rgb(pal.muted));
        }

        row
    }

    /// 设置页里的清理区域行：低版本系统置灰并给出提示，启用待机/已修改列表时走警告确认
    fn region_row(
        &self,
        pal: &Palette,
        index: usize,
        region: RegionInfo,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let supported = self.region_supported(region.mask);
        let checked = self.settings.reduct_mask & region.mask != 0;
        let enabled = self.elevated && supported;

        let version = match region.mask {
            REGION_REGISTRY_CACHE => Some("Windows 8.1+"),
            REGION_COMBINE_LISTS => Some("Windows 10+"),
            _ => None,
        };
        let label = if version.is_some() {
            self.strings().region_names[index].to_string()
        } else {
            self.region_name(index)
        };
        let mut mark = div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(14.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(if checked { pal.accent } else { pal.border }))
            .bg(if checked {
                rgb(pal.accent)
            } else {
                rgb(pal.surface)
            });

        if checked {
            mark = mark.child(Icon::Check.draw(12., pal.on_accent));
        }

        let mut row = div()
            .id(REGION_IDS[index])
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(34.))
            .flex_1()
            .min_w_0()
            .px(px(4.))
            .rounded(px(6.))
            .child(mark.flex_shrink_0())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .py(px(4.))
                    .child(div().text_size(px(13.)).child(label))
                    .when_some(version, |d, v| {
                        d.child(div().text_xs().text_color(rgb(pal.muted)).child(v))
                    }),
            );

        if enabled {
            row = row
                .cursor_pointer()
                .hover(|style| style.bg(rgb(pal.surface_hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_region(region.mask, cx);
                }));
        } else {
            row = row.text_color(rgb(pal.muted));
        }

        row
    }

    fn chip(
        &self,
        id: SharedString,
        label: &str,
        active: bool,
        enabled: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut State) + 'static,
    ) -> impl IntoElement {
        let pal = self.palette();
        let mut chip = div()
            .id(id)
            .px(px(6.))
            .h(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .text_size(px(13.))
            .bg(if active {
                rgb(pal.accent)
            } else {
                rgb(pal.surface_hover)
            })
            .text_color(if active {
                rgb(pal.on_accent)
            } else {
                rgb(pal.text)
            })
            .child(label.to_string());

        if enabled {
            chip = chip
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    action(this);
                    this.persist(cx);
                }));
        } else {
            chip = chip.text_color(rgb(pal.muted));
        }

        chip
    }

    /// 当前 ini 里的 `TrayFont` 原始值
    fn tray_font_value(&self) -> String {
        self.settings
            .extras
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case("TrayFont"))
            .map(|(_, value)| value.clone())
            .unwrap_or_else(|| "-11|700|0|0|1|Segoe UI".to_string())
    }

    /// 界面上显示的「字体, 字号px, 字重」
    fn tray_font_label(&self) -> String {
        match parse_logfont(&self.tray_font_value()) {
            Some((height, weight, face)) => {
                format!("{face}, {}px, {weight}", height.unsigned_abs().max(1))
            }
            None => self.tray_font_value(),
        }
    }

    fn set_tray_font(&mut self, value: String) {
        if let Some(slot) = self
            .settings
            .extras
            .iter_mut()
            .find(|(key, _)| key.eq_ignore_ascii_case("TrayFont"))
        {
            slot.1 = value;
        } else {
            self.settings.extras.push(("TrayFont".into(), value));
        }
    }

    // ---------- 设置界面 ----------

    pub(super) fn render_settings(
        &self,
        page: Page,
        pal: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let strings = self.strings();

        let mut nav = Vec::new();
        for item in PAGES {
            let (label, glyph) = match item {
                Page::General => (strings.page_general, Icon::Settings),
                Page::Memory => (strings.page_memory, Icon::Memory),
                Page::Appearance => (strings.page_appearance, Icon::Brush),
                Page::Tray => (strings.page_tray, Icon::Tray),
                Page::Advanced => (strings.page_advanced, Icon::Sliders),
            };

            let id = SharedString::from(format!("page-{:?}", item));
            nav.push(
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .h(px(50.))
                    .flex_col()
                    .gap(px(3.))
                    .flex_1()
                    .min_w_0()
                    .justify_center()
                    .rounded(px(6.))
                    .text_size(px(if strings.is_zh { 14. } else { 12. }))
                    .cursor_pointer()
                    .when(page == item, |d| {
                        d.bg(rgb(pal.surface_active))
                            .text_color(rgb(pal.accent))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .hover(|style| style.bg(rgb(pal.surface_hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ui.page = Some(item);
                        cx.notify();
                    }))
                    .child(glyph.draw(17., if item == page { pal.accent } else { pal.muted }))
                    .child(label),
            );
        }

        let content = match page {
            Page::General => self.render_page_general(pal, cx).into_any_element(),
            Page::Memory => self.render_page_memory(pal, cx).into_any_element(),
            Page::Appearance => self.render_page_appearance(pal, cx).into_any_element(),
            Page::Tray => self.render_page_tray(pal, cx).into_any_element(),
            Page::Advanced => self.render_page_advanced(pal, cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(1.))
                    .p(px(6.))
                    .bg(rgb(pal.surface))
                    .border_b_1()
                    .border_color(rgb(pal.border))
                    .children(nav),
            )
            .child(
                div()
                    .id(SharedString::from(format!("scroll-{page:?}")))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .child(content),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(12.))
                    .bg(rgb(pal.surface))
                    .px(px(16.))
                    .py(px(12.))
                    .border_t_1()
                    .border_color(rgb(pal.border))
                    .child(
                        div()
                            .id("settings-reset")
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .text_color(rgb(pal.muted))
                            .hover(|style| style.text_color(rgb(pal.danger)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ui.confirm = Some(Confirm::Reset);
                                this.ui.confirm_dont_ask = false;
                                cx.notify();
                            }))
                            .child(Icon::Reset.draw(15., pal.muted))
                            .child(strings.reset),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(self.tone.color(pal))
                            .when(self.tone == Tone::Danger, |d| d.child(self.status.clone())),
                    )
                    .child(
                        div()
                            .id("settings-close")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(90.))
                            .h(px(34.))
                            .rounded(px(7.))
                            .bg(rgb(pal.accent))
                            .text_color(rgb(pal.on_accent))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(pal.accent_hover)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ui.page = None;
                                cx.notify();
                            }))
                            .child(strings.close),
                    ),
            )
    }

    fn render_page_general(&self, pal: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let strings = self.strings();
        let always_on_top = self.settings.always_on_top;
        let start_minimized = self.settings.is_start_minimized;
        let confirm = self.settings.is_show_reduct_confirmation;
        let autostart = self.autostart;
        let skip_uac = self.settings.skip_uac_warning;
        let lang = (!self.settings.language.is_empty()).then(|| self.settings.lang());

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_title(pal, strings.options))
            .child(
                card(pal)
                    .child(self.check_row(
                        "opt-top",
                        strings.always_on_top.into(),
                        always_on_top,
                        true,
                        cx,
                        |this| {
                            this.settings.always_on_top = !this.settings.always_on_top;
                            this.apply_always_on_top(this.settings.always_on_top);
                        },
                    ))
                    .child(self.check_row(
                        "opt-dark",
                        strings.dark_theme.into(),
                        self.settings.use_dark_theme,
                        true,
                        cx,
                        |this| {
                            this.settings.use_dark_theme = !this.settings.use_dark_theme;
                        },
                    ))
                    .child(self.check_row(
                        "opt-autostart",
                        strings.start_with_windows.into(),
                        autostart,
                        true,
                        cx,
                        |this| {
                            this.set_autostart(!this.autostart);
                        },
                    ))
                    .child(self.check_row(
                        "opt-min",
                        strings.start_minimized.into(),
                        start_minimized,
                        true,
                        cx,
                        |this| {
                            this.settings.is_start_minimized = !this.settings.is_start_minimized;
                        },
                    ))
                    .child(self.check_row(
                        "opt-confirm",
                        strings.confirm_before_clean.into(),
                        confirm,
                        true,
                        cx,
                        |this| {
                            this.settings.is_show_reduct_confirmation =
                                !this.settings.is_show_reduct_confirmation;
                        },
                    ))
                    .child(self.check_row(
                        "opt-uac",
                        strings.skip_uac.into(),
                        skip_uac,
                        self.elevated,
                        cx,
                        |this| {
                            this.toggle_skip_uac();
                        },
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(pal.muted))
                            .child(strings.uac_task_hint),
                    ),
            )
            .child(section_title(pal, strings.language))
            .child(
                card(pal).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(ROW_H))
                        .child(self.chip(
                            SharedString::from("lang-auto"),
                            strings.follow_system,
                            self.settings.language.is_empty(),
                            true,
                            cx,
                            |this| {
                                this.set_language(None);
                            },
                        ))
                        .child(self.chip(
                            SharedString::from("lang-zh"),
                            Lang::Zh.label(),
                            lang == Some(Lang::Zh),
                            true,
                            cx,
                            |this| {
                                this.set_language(Some(Lang::Zh));
                            },
                        ))
                        .child(self.chip(
                            SharedString::from("lang-en"),
                            Lang::En.label(),
                            lang == Some(Lang::En),
                            true,
                            cx,
                            |this| {
                                this.set_language(Some(Lang::En));
                            },
                        )),
                ),
            )
    }

    fn render_page_memory(&self, pal: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let strings = self.strings();
        let elevated = self.elevated;

        let threshold = self.settings.autoreduct_enable;
        let interval = self.settings.autoreduct_interval_enable;
        let hotkey = self.settings.hotkey_clean_enable;
        let regions = card(pal)
            .py(px(6.))
            .children(REGIONS.chunks(2).enumerate().map(|(row, pair)| {
                div()
                    .flex()
                    .gap(px(8.))
                    .children(pair.iter().enumerate().map(|(col, region)| {
                        self.region_row(pal, 2 * row + col, *region, cx)
                            .into_any_element()
                    }))
            }))
            .child(
                div()
                    .text_xs()
                    .px(px(4.))
                    .text_color(rgb(pal.warning))
                    .child(strings.local(
                        "* 清理这些区域时，系统可能短暂卡顿。",
                        "* Cleaning these areas may briefly freeze the system.",
                    )),
            );
        let can_bind = elevated && self.tray.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .when(!elevated, |d| {
                d.child(
                    div()
                        .id("admin-settings")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(6.))
                        .bg(rgb(pal.surface_active))
                        .text_color(rgb(pal.accent))
                        .text_sm()
                        .child(Icon::Shield.draw(16., pal.accent))
                        .child(div().flex_1().child(if self.elevating {
                            strings.status_elevating
                        } else {
                            strings.local(
                                "以管理员身份重启，编辑清理设置",
                                "Restart as administrator to edit settings",
                            )
                        }))
                        .when(!self.elevating, |d| {
                            d.cursor_pointer()
                                .child(Icon::Arrow.draw(16., pal.accent))
                                .on_click(cx.listener(|this, _, _, cx| this.relaunch(None, cx)))
                        }),
                )
            })
            .child(section_title(pal, strings.regions))
            .child(regions)
            .child(section_title(
                pal,
                strings.local("自动清理", "Automatic cleanup"),
            ))
            .child(
                card(pal)
                    .py(px(6.))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(self.check_row(
                                "auto-th",
                                strings.autoreduct_enable.into(),
                                threshold,
                                elevated,
                                cx,
                                |this| {
                                    this.settings.autoreduct_enable =
                                        !this.settings.autoreduct_enable;
                                },
                            ))
                            .child(self.stepper(Field::Threshold, threshold && elevated, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(self.check_row(
                                "auto-smart",
                                strings.local("持续达标才清理", "Sustain threshold").into(),
                                self.settings.smart_enabled,
                                elevated && threshold,
                                cx,
                                |this| this.settings.smart_enabled = !this.settings.smart_enabled,
                            ))
                            .child(self.stepper(
                                Field::Duration,
                                elevated && threshold && self.settings.smart_enabled,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(self.check_row(
                                "auto-int",
                                strings.autoreduct_interval_enable.into(),
                                interval,
                                elevated,
                                cx,
                                |this| {
                                    this.settings.autoreduct_interval_enable =
                                        !this.settings.autoreduct_interval_enable;
                                },
                            ))
                            .child(self.stepper(Field::Interval, interval && elevated, cx)),
                    )
                    .child(
                        self.check_row(
                            "auto-pause",
                            strings
                                .local(
                                    "全屏或演示时暂停自动清理",
                                    "Pause during fullscreen or presentations",
                                )
                                .into(),
                            self.settings.pause_fullscreen,
                            elevated,
                            cx,
                            |this| this.settings.pause_fullscreen = !this.settings.pause_fullscreen,
                        ),
                    ),
            )
            .child(
                card(pal)
                    .py(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(self.check_row(
                                "hk-on",
                                strings.hotkey_enable.into(),
                                hotkey,
                                can_bind,
                                cx,
                                |this| {
                                    this.settings.hotkey_clean_enable =
                                        !this.settings.hotkey_clean_enable;
                                },
                            ))
                            .child(
                                div()
                                    .id("record-hotkey")
                                    .rounded(px(6.))
                                    .px(px(12.))
                                    .py(px(4.))
                                    .bg(rgb(pal.surface_hover))
                                    .when(hotkey && can_bind, |d| {
                                        d.cursor_pointer()
                                            .hover(|style| style.bg(rgb(pal.surface_active)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.ui.edit = Some(Edit::Hotkey(None));
                                                cx.notify();
                                            }))
                                    })
                                    .when(!hotkey || !can_bind, |d| d.opacity(0.5))
                                    .child(hotkey_label(self.settings.hotkey_clean)),
                            ),
                    )
                    .when(self.hotkey_failed, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(rgb(pal.danger))
                                .child(strings.local(
                                    "热键注册失败，请换一组按键。",
                                    "Shortcut unavailable. Choose a different one.",
                                )),
                        )
                    }),
            )
    }

    fn render_page_appearance(&self, pal: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let strings = self.strings();
        let transparency = self.settings.tray_use_transparency;
        let border = self.settings.tray_show_border;
        let round = self.settings.tray_round_corners;
        let change_bg = self.settings.tray_change_bg;
        let antialias = self.settings.tray_use_antialiasing;
        let font_label = self.tray_font_label();

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_title(pal, strings.tray_options))
            .child(
                card(pal)
                    .child(self.check_row(
                        "ap-trans",
                        strings.tray_transparency.into(),
                        transparency,
                        true,
                        cx,
                        |this| {
                            this.settings.tray_use_transparency =
                                !this.settings.tray_use_transparency;
                        },
                    ))
                    .child(self.check_row(
                        "ap-border",
                        strings.tray_border.into(),
                        border,
                        true,
                        cx,
                        |this| {
                            this.settings.tray_show_border = !this.settings.tray_show_border;
                        },
                    ))
                    .child(self.check_row(
                        "ap-round",
                        strings.tray_round.into(),
                        round,
                        true,
                        cx,
                        |this| {
                            this.settings.tray_round_corners = !this.settings.tray_round_corners;
                        },
                    ))
                    .child(self.check_row(
                        "ap-change",
                        strings.tray_change_bg.into(),
                        change_bg,
                        true,
                        cx,
                        |this| {
                            this.settings.tray_change_bg = !this.settings.tray_change_bg;
                        },
                    ))
                    .child(self.check_row(
                        "ap-aa",
                        strings.tray_antialias.into(),
                        antialias,
                        true,
                        cx,
                        |this| {
                            this.settings.tray_use_antialiasing =
                                !this.settings.tray_use_antialiasing;
                        },
                    ))
                    .child(
                        // 原版点开系统字体对话框（ChooseFont）
                        div()
                            .id("ap-font")
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(px(ROW_H))
                            .px(px(4.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(pal.surface_hover)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let current = this.tray_font_value();
                                let hwnd = this.ui.hwnd.unwrap_or(0);

                                // 原生对话框会分派窗口消息，离开当前 GPUI 更新再打开。
                                cx.spawn(async move |state, cx| {
                                    if let Some(value) = win::choose_font(&current, hwnd) {
                                        let _ = state.update(cx, |this, cx| {
                                            this.set_tray_font(value);
                                            this.persist(cx);
                                        });
                                    }
                                })
                                .detach();
                            }))
                            .child(div().text_sm().child(strings.font_hint))
                            .child(div().text_xs().text_color(rgb(pal.muted)).child(font_label)),
                    ),
            )
            .child(section_title(pal, strings.local("颜色", "Colors")))
            .child(
                card(pal).children(
                    [
                        (ColorRole::Text, strings.color_text),
                        (ColorRole::Bg, strings.color_bg),
                        (ColorRole::Warning, strings.color_warning),
                        (ColorRole::Danger, strings.color_danger),
                    ]
                    .into_iter()
                    .map(|(role, label)| self.color_row(pal, role, label, cx).into_any_element()),
                ),
            )
    }

    fn color_row(
        &self,
        pal: &Palette,
        role: ColorRole,
        label: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let value = colorref_rgb(self.color_of(role));
        let id = SharedString::from(format!("color-{:?}", role as u8));

        div()
            .id(id)
            .flex()
            .items_center()
            .justify_between()
            .h(px(ROW_H))
            .px(px(4.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(pal.surface_hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let hwnd = this.ui.hwnd.unwrap_or(0);
                let initial = this.color_of(role);
                cx.spawn(async move |state, cx| {
                    if let Some(color) = win::choose_color(initial, hwnd) {
                        let _ = state.update(cx, |this, cx| {
                            this.set_color(role, color);
                            this.persist(cx);
                        });
                    }
                })
                .detach();
            }))
            .child(div().text_sm().child(label.to_string()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .size(px(16.))
                            .rounded(px(3.))
                            .bg(rgb(value))
                            .border_1()
                            .border_color(rgb(pal.border)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(pal.muted))
                            .child(format!("#{:06X}", value & 0x00FF_FFFF)),
                    ),
            )
    }

    fn color_of(&self, role: ColorRole) -> u32 {
        match role {
            ColorRole::Text => self.settings.tray_color_text,
            ColorRole::Bg => self.settings.tray_color_bg,
            ColorRole::Warning => self.settings.tray_color_warning,
            ColorRole::Danger => self.settings.tray_color_danger,
        }
    }

    fn set_color(&mut self, role: ColorRole, value: u32) {
        match role {
            ColorRole::Text => self.settings.tray_color_text = value,
            ColorRole::Bg => self.settings.tray_color_bg = value,
            ColorRole::Warning => self.settings.tray_color_warning = value,
            ColorRole::Danger => self.settings.tray_color_danger = value,
        }
    }

    fn render_page_tray(&self, pal: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let strings = self.strings();
        let left = self.settings.tray_action_dc;
        let middle = self.settings.tray_action_mc;
        let balloon = self.settings.balloon_clean_results;
        let sound = self.settings.is_notifications_sound;
        let levels = card(pal)
            .py(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(ROW_H))
                    .child(strings.level_warning)
                    .child(self.stepper(Field::Warning, true, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(ROW_H))
                    .child(strings.level_danger)
                    .child(self.stepper(Field::Danger, true, cx)),
            );

        let mut action_row =
            |label: &'static str, prefix: &'static str, current: u32, is_left: bool| {
                let mut row = div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(4.))
                    .py(px(2.))
                    .child(div().text_sm().text_color(rgb(pal.muted)).child(label));

                let mut chips = Vec::new();
                for (value, text) in [
                    (ACTION_SHOW, strings.action_show),
                    (ACTION_CLEAN, strings.action_clean),
                    (ACTION_TASKMGR, strings.action_taskmgr),
                ] {
                    chips.push(
                        self.chip(
                            SharedString::from(format!("{prefix}-{value}")),
                            text,
                            current == value,
                            true,
                            cx,
                            move |this| {
                                if is_left {
                                    this.settings.tray_action_dc = value;
                                } else {
                                    this.settings.tray_action_mc = value;
                                }
                            },
                        )
                        .into_any_element(),
                    );
                }

                row = row.child(div().flex().gap(px(6.)).children(chips));
                row
            };

        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            // 原版把警告/危险阈值放在「托盘图标」页
            .child(section_title(
                pal,
                strings.local("颜色指示", "Color indicators"),
            ))
            .child(levels)
            .child(section_title(pal, strings.tray_actions))
            .child(
                card(pal)
                    .py(px(6.))
                    .child(action_row(strings.action_left, "act-left", left, true))
                    .child(action_row(strings.action_middle, "act-mid", middle, false)),
            )
            .child(section_title(pal, strings.local("通知", "Notifications")))
            .child(
                card(pal)
                    .py(px(6.))
                    .child(self.check_row(
                        "tray-balloon",
                        strings.show_clean_result.into(),
                        balloon,
                        true,
                        cx,
                        |this| {
                            this.settings.balloon_clean_results =
                                !this.settings.balloon_clean_results;
                        },
                    ))
                    .child(self.check_row(
                        "tray-sound",
                        strings.notification_sound.into(),
                        sound,
                        true,
                        cx,
                        |this| {
                            this.settings.is_notifications_sound =
                                !this.settings.is_notifications_sound;
                        },
                    )),
            )
    }

    fn render_page_advanced(&self, pal: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let strings = self.strings();
        let allow_standby = self.settings.is_allow_standby_list_cleanup;
        let log_results = self.settings.log_clean_results;
        let config = self.config_path.display().to_string();
        let log = self
            .config_path
            .with_file_name("memgo.log")
            .display()
            .to_string();

        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_title(pal, strings.options))
            .child(
                card(pal)
                    .py(px(6.))
                    .child(self.check_row(
                        "adv-standby",
                        strings.allow_standby.into(),
                        allow_standby,
                        true,
                        cx,
                        |this| {
                            this.settings.is_allow_standby_list_cleanup =
                                !this.settings.is_allow_standby_list_cleanup;
                        },
                    ))
                    .child(self.check_row(
                        "adv-log",
                        strings.log_results.into(),
                        log_results,
                        true,
                        cx,
                        |this| {
                            this.settings.log_clean_results = !this.settings.log_clean_results;
                        },
                    )),
            )
            .child(section_title(
                pal,
                strings.local("文件位置", "File locations"),
            ))
            .child(
                card(pal)
                    .py(px(6.))
                    .child(text_row(pal, strings.config_path, config))
                    .child(text_row(pal, strings.local("日志文件", "Log file"), log))
                    .child(
                        div()
                            .id("open-config-dir")
                            .flex()
                            .gap(px(7.))
                            .items_center()
                            .py(px(6.))
                            .text_color(rgb(pal.accent))
                            .cursor_pointer()
                            .child(Icon::Folder.draw(16., pal.accent))
                            .child(strings.open_config)
                            .on_click(cx.listener(|this, _, _, cx| this.open_config(cx))),
                    ),
            )
    }
}

#[derive(Clone, Copy, Debug)]
enum ColorRole {
    Text = 0,
    Bg = 1,
    Warning = 2,
    Danger = 3,
}
