//! 黄金比例仅用于首次打开，窗口边框和后续缩放完全交由 Windows 管理。
use std::f32::consts::GOLDEN_RATIO as PHI;
pub const MIN_WIDTH: f32 = 360.;

pub fn initial_size(work_height: f32) -> (f32, f32) {
    // GPUI 接收的是客户区大小。为标准标题栏和边框预留空间。
    let width = (((work_height - 16.) / PHI).floor() - 2.).clamp(MIN_WIDTH, 418.);
    let height = ((width + 2.) * PHI).round() - 31.;
    (width, height.min((work_height - 47.).max(360.)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_frame_fits_work_area() {
        for height in [608., 720., 1080.] {
            let (w, h) = initial_size(height);
            assert!((h + 31. - (w + 2.) * PHI).abs() < 0.51);
            assert!(h + 31. <= height);
        }
    }

    #[test]
    fn short_work_area_uses_compact_height() {
        let (width, height) = initial_size(480.);
        assert_eq!(width, MIN_WIDTH);
        assert!((360.0..=449.0).contains(&height));
    }
}
