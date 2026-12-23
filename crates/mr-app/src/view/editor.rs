//! 数值和全局热键在确认后统一保存，输入中间值不触发自动清理。
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Field {
    Threshold,
    Duration,
    Interval,
    Warning,
    Danger,
}

impl Field {
    fn bounds(self) -> (u32, u32) {
        if self == Self::Duration {
            (1, 300)
        } else if self == Self::Interval {
            (1, 1440)
        } else {
            (0, 100)
        }
    }

    fn get(self, settings: &Settings) -> u32 {
        match self {
            Self::Threshold => settings.autoreduct_value,
            Self::Duration => settings.smart_seconds,
            Self::Interval => settings.autoreduct_interval_value,
            Self::Warning => settings.tray_level_warning,
            Self::Danger => settings.tray_level_danger,
        }
    }

    fn set(self, settings: &mut Settings, value: u32) {
        let (min, max) = self.bounds();
        let value = value.clamp(min, max);
        match self {
            Self::Threshold => settings.autoreduct_value = value,
            Self::Duration => settings.smart_seconds = value,
            Self::Interval => settings.autoreduct_interval_value = value,
            Self::Warning => settings.tray_level_warning = value,
            Self::Danger => settings.tray_level_danger = value,
        }
    }

    fn unit(self, s: &Strings) -> &str {
        if self == Self::Duration {
            s.local("秒", "s")
        } else if self == Self::Interval {
            s.minutes
        } else {
            "%"
        }
    }

    fn label(self, s: &Strings) -> &'static str {
        match self {
            Self::Threshold => s.tray_threshold,
            Self::Duration => s.local("持续高占用时间", "Time above threshold"),
            Self::Interval => s.tray_interval,
            Self::Warning => s.level_warning,
            Self::Danger => s.level_danger,
        }
    }
}

pub(super) enum Edit {
    Number(Field, String),
    Hotkey(Option<u32>),
}

impl Edit {
    fn value(&self) -> Option<u32> {
        match self {
            Self::Hotkey(key) => *key,
            Self::Number(field, text) => {
                let (min, max) = field.bounds();
                text.parse().ok().filter(|v| (min..=max).contains(v))
            }
        }
    }
}

fn key_code(key: &Keystroke) -> Option<u32> {
    let name = key.key.as_str();
    let m = key.modifiers;
    let vk = if let Some(n) = name
        .strip_prefix('f')
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        0x70 + n - 1
    } else if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() && (m.control || m.alt)
    {
        name.as_bytes()[0].to_ascii_uppercase() as u32
    } else {
        return None;
    };
    Some(vk | (u32::from(m.shift) << 8) | (u32::from(m.control) << 9) | (u32::from(m.alt) << 10))
}

pub(super) fn hotkey_label(value: u32) -> String {
    let mut parts = Vec::new();
    for (mask, name) in [(0x200, "Ctrl"), (0x100, "Shift"), (0x400, "Alt")] {
        if value & mask != 0 {
            parts.push(name.to_string());
        }
    }
    parts.push(match (value & 0xff) as u8 {
        vk @ 0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        vk if vk.is_ascii_alphanumeric() => (vk as char).to_string(),
        vk => format!("VK {vk:02X}"),
    });
    parts.join(" + ")
}

impl State {
    pub(super) fn stepper(
        &self,
        field: Field,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pal = self.palette();
        let current = field.get(&self.settings);
        let button = |label: String, change: i32| {
            div()
                .id(SharedString::from(format!("{field:?}-{change}")))
                .flex()
                .items_center()
                .justify_center()
                .h(px(28.))
                .w(px(if change == 0 { 82. } else { 28. }))
                .rounded(px(5.))
                .bg(rgb(pal.surface_hover))
                .text_sm()
                .child(label)
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .hover(|style| style.bg(rgb(pal.surface_active)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if change == 0 {
                                this.ui.edit = Some(Edit::Number(field, String::new()));
                                cx.notify();
                            } else {
                                field
                                    .set(&mut this.settings, current.saturating_add_signed(change));
                                this.persist(cx);
                            }
                        }))
                })
        };
        div()
            .flex()
            .flex_shrink_0()
            .gap(px(3.))
            .when(!enabled, |d| d.opacity(0.55))
            .child(button("−".into(), -1))
            .child(button(
                format!("{current} {}", field.unit(self.strings())),
                0,
            ))
            .child(button("+".into(), 1))
    }

    fn commit_edit(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = &self.ui.edit else { return };
        let Some(value) = edit.value() else { return };
        match edit {
            Edit::Number(field, _) => field.set(&mut self.settings, value),
            Edit::Hotkey(_) => self.settings.hotkey_clean = value,
        }
        self.ui.edit = None;
        self.persist(cx);
    }

    pub(super) fn edit_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        let name = key.key.as_str();
        if name == "escape" {
            self.ui.edit = None;
            return;
        }
        if name == "enter" {
            self.commit_edit(cx);
            return;
        }
        match &mut self.ui.edit {
            Some(Edit::Number(field, text)) => {
                let (min, max) = field.bounds();
                match name {
                    "backspace" => {
                        text.pop();
                    }
                    "up" | "down" => {
                        let old = text
                            .parse::<u32>()
                            .unwrap_or_else(|_| field.get(&self.settings));
                        *text = old
                            .saturating_add_signed(if name == "up" { 1 } else { -1 })
                            .clamp(min, max)
                            .to_string();
                    }
                    _ => {
                        let digit = name.strip_prefix("numpad").unwrap_or(name);
                        if digit.len() == 1
                            && digit.as_bytes()[0].is_ascii_digit()
                            && text.len() < 4
                        {
                            text.push_str(digit);
                        }
                    }
                }
            }
            Some(Edit::Hotkey(value)) => *value = key_code(key),
            None => {}
        }
    }

    pub(super) fn render_editor(
        &self,
        edit: &Edit,
        pal: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let s = self.strings();
        let (title, hint, display) = match edit {
            Edit::Number(field, text) => {
                let (min, max) = field.bounds();
                (
                    field.label(s),
                    format!(
                        "{}  {min}–{max} {}",
                        s.local("请输入数值", "Enter a value"),
                        field.unit(s)
                    ),
                    if text.is_empty() {
                        field.get(&self.settings).to_string()
                    } else {
                        text.clone()
                    },
                )
            }
            Edit::Hotkey(key) => (
                s.hotkey_enable,
                s.local(
                    "按下功能键，或用 Ctrl / Alt 搭配字母或数字。",
                    "Press a function key or Ctrl / Alt with a letter or digit.",
                )
                .to_string(),
                key.map(hotkey_label)
                    .unwrap_or_else(|| s.local("等待按键…", "Press shortcut…").into()),
            ),
        };
        let valid = edit.value().is_some();
        div()
            .w(px(360.))
            .max_w(relative(0.91))
            .p(px(18.))
            .rounded(px(12.))
            .bg(rgb(pal.surface))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().text_sm().text_color(rgb(pal.muted)).child(hint))
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(pal.accent))
                    .text_color(rgb(if valid { pal.text } else { pal.muted }))
                    .child(display),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("cancel-edit")
                            .px(px(16.))
                            .py(px(6.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .bg(rgb(pal.surface_hover))
                            .child(s.no)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ui.edit = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("save-edit")
                            .px(px(16.))
                            .py(px(6.))
                            .rounded(px(6.))
                            .bg(rgb(pal.accent))
                            .text_color(rgb(pal.on_accent))
                            .child(s.yes)
                            .when(!valid, |d| d.opacity(0.45))
                            .when(valid, |d| {
                                d.cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| this.commit_edit(cx)))
                            }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_limits_match_ini() {
        for field in [
            Field::Threshold,
            Field::Duration,
            Field::Warning,
            Field::Danger,
            Field::Interval,
        ] {
            let (min, max) = field.bounds();
            let mut settings = Settings::default();
            field.set(&mut settings, 0);
            assert_eq!(field.get(&settings), min);
            field.set(&mut settings, u32::MAX);
            assert_eq!(field.get(&settings), max);
            assert!(Edit::Number(field, (max + 1).to_string()).value().is_none());
            assert_eq!(Edit::Number(field, max.to_string()).value(), Some(max));
        }
    }

    #[test]
    fn capture_uses_windows_hotkey_format() {
        let mut key = Keystroke {
            key: "f1".into(),
            ..Default::default()
        };
        key.modifiers.control = true;
        assert_eq!(key_code(&key), Some(624));
        key.key = "m".into();
        key.modifiers.shift = true;
        assert_eq!(hotkey_label(key_code(&key).unwrap()), "Ctrl + Shift + M");
        key.modifiers.control = false;
        assert_eq!(key_code(&key), None);
    }
}
