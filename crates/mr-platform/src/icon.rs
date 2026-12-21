//! 用 GDI 把百分比文字画进 32×32 图标。
//!
//! 关键点：GDI 不写 32bpp DIB 的 alpha 通道，必须手动补齐，否则部分场景下
//! 托盘图标会整块透明。

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateBitmap,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteDC,
    DeleteObject, DrawTextW, FF_DONTCARE, FillRect, GdiFlush, GetStockObject, HGDIOBJ,
    HOLLOW_BRUSH, NONANTIALIASED_QUALITY, NULL_PEN, OUT_DEFAULT_PRECIS, PS_SOLID, RoundRect,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};
use windows::core::PCWSTR;

use crate::tray::{TrayStyle, color_ref};

/// 图标边长。系统会自动缩放到托盘的 16/20/24 px。
const SIZE: i32 = 32;
/// 圆角半径
const CORNER: i32 = 8;

pub fn render(text: &str, style: &TrayStyle, text_color: u32, bg_color: u32) -> Option<HICON> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
        else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old_bitmap = SelectObject(dc, HGDIOBJ(bitmap.0));

        // 背景
        let rect = RECT {
            left: 0,
            top: 0,
            right: SIZE,
            bottom: SIZE,
        };
        let brush = CreateSolidBrush(color_ref(bg_color));
        let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
        let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));

        // 以不透明度标记未绘制的圆角，避免 DIB 的黑色底角被当作实色。
        if style.round_corners && !bits.is_null() {
            std::slice::from_raw_parts_mut(bits.cast::<u32>(), (SIZE * SIZE) as usize)
                .fill(0xff00_0000);
        }
        if style.round_corners {
            let _ = RoundRect(dc, 0, 0, SIZE, SIZE, CORNER, CORNER);
        } else {
            FillRect(dc, &rect, brush);
        }

        // 文字
        let face: Vec<u16> = style.font_family.encode_utf16().chain(Some(0)).collect();
        let font = CreateFontW(
            style.font_height,
            0,
            0,
            0,
            style.font_weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            if style.use_antialiasing {
                CLEARTYPE_QUALITY
            } else {
                NONANTIALIASED_QUALITY
            },
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = SelectObject(dc, HGDIOBJ(font.0));

        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color_ref(text_color));

        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut text_rect = rect;
        DrawTextW(
            dc,
            &mut wide,
            &mut text_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // 边框（可选）
        if style.show_border {
            let pen = CreatePen(PS_SOLID, 1, color_ref(text_color));
            let old_border_pen = SelectObject(dc, HGDIOBJ(pen.0));
            let old_brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
            let radius = if style.round_corners { CORNER } else { 0 };
            let _ = RoundRect(dc, 0, 0, SIZE, SIZE, radius, radius);
            let _ = SelectObject(dc, old_brush);
            let _ = SelectObject(dc, old_border_pen);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }

        // GDI 写入的像素高字节为 0，未绘制的圆角及透明背景保持全透明。
        if !bits.is_null() {
            let _ = GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (SIZE * SIZE) as usize);
            let bg_rgb =
                ((bg_color & 0xFF) << 16) | (bg_color & 0xFF00) | ((bg_color >> 16) & 0xFF);

            for pixel in pixels.iter_mut() {
                let rgb = *pixel & 0x00FF_FFFF;
                let corner = style.round_corners && *pixel == 0xff00_0000;
                *pixel = if corner || (style.use_transparency && rgb == bg_rgb) {
                    0
                } else {
                    rgb | 0xff00_0000
                };
            }
        }

        let mask = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let icon_info = ICONINFO {
            fIcon: windows::core::BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: bitmap,
        };
        let icon = CreateIconIndirect(&icon_info).ok();

        // 清理
        let _ = SelectObject(dc, old_font);
        let _ = SelectObject(dc, old_pen);
        let _ = SelectObject(dc, old_brush);
        let _ = SelectObject(dc, old_bitmap);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = DeleteObject(HGDIOBJ(brush.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(dc);

        icon
    }
}

/// 供调用方构造 `COLORREF`
pub fn rgb(value: u32) -> COLORREF {
    color_ref(value)
}
