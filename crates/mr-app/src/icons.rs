//! 内嵌单色矢量图标。使用显式颜色，避免依赖系统图标字体或私用区字符。
use gpui::{Styled, Svg, px, rgb, svg};

#[derive(Clone, Copy)]
pub enum Icon {
    Memory,
    File,
    Chip,
    Broom,
    Lock,
    Shield,
    Up,
    Down,
    Arrow,
    Settings,
    Reset,
    Pin,
    Moon,
    Check,
    Power,
    Minimize,
    Globe,
    Exit,
    Folder,
    Book,
    Info,
    Keyboard,
    Tray,
    Brush,
    Sliders,
    Warn,
    Layers,
    Clock,
    Trend,
}

macro_rules! path {
    ($d:literal) => {
        concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d=""#, $d, r#""/></svg>"#)
    };
}

impl Icon {
    pub fn draw(self, size: f32, color: u32) -> Svg {
        let data = match self {
            Self::Memory => {
                path!("M2 5h20v12H2z M5 9v4m4-4v4m6-4v4m4-4v4 M5 17v3m4-3v3m6-3v3m4-3v3")
            }
            Self::File => path!("M5 2.5h9L20 9v12.5H5z M14 3v6h6 M9 13h7m-7 4h5"),
            Self::Chip => path!(
                "M5 5h14v14H5z M9 9h6v6H9z M9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3M19 9h3m-3 6h3"
            ),
            Self::Broom => path!("M14 10l7-7M10 8l6 6-5 7H2l3-8z M5 13l6 6M7 21l2-3"),
            Self::Lock => path!(
                "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2z M7.5 10V7a4.5 4.5 0 0 1 9 0v3M12 14v3"
            ),
            Self::Shield => path!("M12 2l8 3v6q0 7-8 11-8-4-8-11V5z M8.5 12l2.5 2.5 5-5"),
            Self::Up => path!("M5 15l7-7 7 7"),
            Self::Down => path!("M5 9l7 7 7-7"),
            Self::Arrow => path!("M4 12h16m-6-6 6 6-6 6"),
            Self::Settings => path!(
                "M10 2h4l.7 2.6 2 .9 2.5-1.2 2 3.4-1.9 2 .3 2.3-.3 2.3 1.9 2-2 3.4-2.5-1.2-2 .9L14 22h-4l-.7-2.6-2-.9-2.5 1.2-2-3.4 1.9-2-.3-2.3.3-2.3-1.9-2 2-3.4 2.5 1.2 2-.9z M15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0"
            ),
            Self::Reset => path!("M3 5v6h6M3 11a9 9 0 1 1 2 7"),
            Self::Pin => path!("M14 3l7 7-3 1-4 4-1 5-9-9 5-1 4-4zM3 21l6-6"),
            Self::Moon => path!("M20 15A9 9 0 0 1 9 4a9 9 0 1 0 11 11z"),
            Self::Check => path!("M4 12l5 5L20 6"),
            Self::Power => path!("M12 2v10M6 5a9 9 0 1 0 12 0"),
            Self::Minimize => path!("M4 19h16M12 3v11m-5-5 5 5 5-5"),
            Self::Globe => {
                path!("M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12h18M12 3q-8 9 0 18 8-9 0-18")
            }
            Self::Exit => path!("M10 3H4v18h6M9 12h12m-5-5 5 5-5 5"),
            Self::Folder => path!("M2 6q0-2 2-2h5l3 3h8q2 0 2 2v9q0 2-2 2H4q-2 0-2-2zM2 10h20"),
            Self::Book => path!("M12 6Q8 3 2 5v14q5-2 10 1 5-3 10-1V5q-6-2-10 1v14"),
            Self::Info => path!("M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 11v6m0-10v.5"),
            Self::Keyboard => path!(
                "M2 5h20v14H2zM6 9h.1m4 0h.1m4 0h.1m4 0h.1M6 12h.1m4 0h.1m4 0h.1m4 0h.1M8 15h8"
            ),
            Self::Tray => path!("M2 14l4-10h12l4 10v6H2zM2 14h6l2 3h4l2-3h6"),
            Self::Brush => path!("M9 14 18 3q4-3 3 2L11 16M11 16q0 6-9 5c3-2 1-7 7-7z"),
            Self::Sliders => path!("M4 7h4m4 0h8M4 17h9m4 0h3M8 5h4v4H8zM13 15h4v4h-4z"),
            Self::Warn => path!("M12 3 1.5 21h21zM12 10v4m0 3v.5"),
            Self::Layers => path!("M12 3 2 8l10 5 10-5zM2 12l10 5 10-5M2 16l10 5 10-5"),
            Self::Clock => path!("M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 6v6l4 2"),
            Self::Trend => path!("M3 4v16h18M6 14l5-5 4 3 6-7"),
        };
        svg()
            .data(data.as_bytes())
            .size(px(size))
            .flex_shrink_0()
            .text_color(rgb(color))
    }
}
