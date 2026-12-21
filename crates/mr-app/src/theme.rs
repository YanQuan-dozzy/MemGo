//! 主窗口及设置页的主题色。
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub surface: u32,
    pub surface_hover: u32,
    pub surface_active: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub on_accent: u32,
    pub warning: u32,
    pub danger: u32,
    pub metrics: [u32; 3],
}

pub const DARK: Palette = Palette {
    bg: 0x101619,
    surface: 0x1b2429,
    surface_hover: 0x253138,
    surface_active: 0x1c4039,
    border: 0x324046,
    text: 0xeaf2f5,
    muted: 0xa1b5be,
    accent: 0x58dcb4,
    accent_hover: 0x72ebc7,
    on_accent: 0x0c2b25,
    warning: 0xffbf64,
    danger: 0xff8484,
    metrics: [0x58dcb4, 0x75b6ff, 0xb7a1ff],
};

pub const LIGHT: Palette = Palette {
    bg: 0xf3f6f8,
    surface: 0xffffff,
    surface_hover: 0xeff4f6,
    surface_active: 0xdef4ed,
    border: 0xdce5e9,
    text: 0x162932,
    muted: 0x586e7a,
    accent: 0x00795f,
    accent_hover: 0x006650,
    on_accent: 0xffffff,
    warning: 0xa85100,
    danger: 0xc12f38,
    metrics: [0x00876a, 0x3577d3, 0x8060c9],
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

/// INI / ChooseColorW 使用 Win32 COLORREF (0xBBGGRR)，GPUI 使用 0xRRGGBB。
pub fn colorref_rgb(value: u32) -> u32 {
    value.swap_bytes() >> 8
}

#[cfg(test)]
mod tests {
    #[test]
    fn original_warning_is_orange() {
        assert_eq!(
            super::colorref_rgb(mr_core::settings::DEFAULT_TRAY_COLOR_WARNING),
            0xff8040
        );
    }
}
