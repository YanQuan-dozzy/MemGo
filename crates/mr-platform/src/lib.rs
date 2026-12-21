//! GPUI 不提供系统托盘，这里用原生 Win32 实现。
//!
//! 设计约束（已实测）：GPUI 的 `AsyncApp` 不是 `Send`，所以托盘线程只负责
//! Win32 消息泵，所有事件经由 channel 交回 UI 线程，绝不直接触碰 GPUI 状态。

pub mod frame;
pub mod icon;
pub mod tray;
pub mod win;

pub use tray::{
    Hotkey, Tray, TrayActions, TrayEvent, TrayMenuState, TrayStrings, TrayStyle, parse_logfont,
};
pub use win::{
    activate_window_by_title, choose_color, choose_font, find_window, find_window_by_title,
    install_uac_task, is_autostart_enabled, is_uac_task_installed, open_config_dir, os_version,
    remove_uac_task, set_always_on_top, set_autostart, set_window_icon,
    supports_combine_memory_lists, supports_registry_cache, toggle_window_by_title,
};
