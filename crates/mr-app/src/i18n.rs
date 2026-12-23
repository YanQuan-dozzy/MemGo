//! 界面文案：中文 / 英文两套，对应原版的语言切换。

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    pub fn resolve(language: &str) -> Self {
        if (language.is_empty() && !mr_platform::win::system_is_chinese())
            || language.to_ascii_lowercase().starts_with("en")
        {
            Lang::En
        } else {
            Lang::Zh
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh-CN",
            Lang::En => "en-US",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::Zh => "简体中文",
            Lang::En => "English",
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::Zh => &ZH,
            Lang::En => &EN,
        }
    }
}

pub struct Strings {
    pub is_zh: bool,
    pub app_name: &'static str,

    // 菜单
    pub file: &'static str,
    pub view: &'static str,
    pub trend: &'static str,
    pub history: &'static str,
    pub settings_menu: &'static str,
    pub help: &'static str,
    pub settings_item: &'static str,
    pub exit: &'static str,
    pub always_on_top: &'static str,
    pub dark_theme: &'static str,
    pub confirm_before_clean: &'static str,
    pub language: &'static str,
    pub guide: &'static str,
    pub open_config: &'static str,
    pub about: &'static str,

    // 主界面
    pub clean: &'static str,
    pub group_physical: &'static str,
    pub group_virtual: &'static str,
    pub group_system: &'static str,
    pub used: &'static str,
    pub free: &'static str,
    pub total: &'static str,
    pub administrator: &'static str,
    pub standard_user: &'static str,
    pub regions: &'static str,
    pub show_window: &'static str,
    pub tray_regions: &'static str,
    pub tray_threshold: &'static str,
    pub tray_interval: &'static str,
    pub dont_ask_again: &'static str,

    // 状态
    pub status_ready: &'static str,
    pub status_cleaning: &'static str,
    pub status_auto_cleaning: &'static str,
    pub status_partial: &'static str,
    pub status_elevating: &'static str,
    pub status_saved_error: &'static str,

    // 通用按钮
    pub reset: &'static str,
    pub close: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    pub confirm_title: &'static str,
    pub confirm_text: &'static str,
    pub warning_title: &'static str,
    pub warning_text: &'static str,
    pub reset_confirm: &'static str,

    // 设置页
    pub page_general: &'static str,
    pub page_memory: &'static str,
    pub page_appearance: &'static str,
    pub page_tray: &'static str,
    pub page_advanced: &'static str,
    pub options: &'static str,
    pub start_with_windows: &'static str,
    pub start_minimized: &'static str,
    pub skip_uac: &'static str,
    pub follow_system: &'static str,

    pub autoreduct_enable: &'static str,
    pub autoreduct_interval_enable: &'static str,
    pub hotkey_enable: &'static str,
    pub minutes: &'static str,

    pub tray_options: &'static str,
    pub tray_transparency: &'static str,
    pub tray_border: &'static str,
    pub tray_round: &'static str,
    pub tray_change_bg: &'static str,
    pub tray_antialias: &'static str,
    pub font_hint: &'static str,
    pub color_text: &'static str,
    pub color_bg: &'static str,
    pub color_warning: &'static str,
    pub color_danger: &'static str,
    pub level_warning: &'static str,
    pub level_danger: &'static str,

    pub tray_actions: &'static str,
    pub action_left: &'static str,
    pub action_middle: &'static str,
    pub action_show: &'static str,
    pub action_clean: &'static str,
    pub action_taskmgr: &'static str,
    pub show_clean_result: &'static str,
    pub notification_sound: &'static str,

    pub allow_standby: &'static str,
    pub log_results: &'static str,
    pub config_path: &'static str,
    pub uac_task_hint: &'static str,

    pub about_text: &'static str,
    pub region_names: [&'static str; 8],
}

impl Strings {
    pub fn local(&self, zh: &'static str, en: &'static str) -> &'static str {
        if self.is_zh { zh } else { en }
    }

    pub fn status_cleaned(&self, freed: &str) -> String {
        if self.is_zh {
            format!("清理完成，释放 {freed}")
        } else {
            format!("Cleaned up, freed {freed}")
        }
    }

    pub fn status_failed(&self, detail: &str) -> String {
        format!("{}{}", self.status_partial, detail)
    }
}

pub static ZH: Strings = Strings {
    is_zh: true,
    app_name: crate::WINDOW_TITLE,

    file: "文件",
    view: "视图",
    trend: "内存趋势",
    history: "清理记录",
    settings_menu: "设置",
    help: "帮助",
    settings_item: "设置…",
    exit: "退出",
    always_on_top: "窗口始终置顶",
    dark_theme: "深色模式",
    confirm_before_clean: "在内存清理前手动确认",
    language: "语言",
    guide: "使用指南",
    open_config: "打开配置目录",
    about: "关于",

    clean: "清理内存",
    group_physical: "物理内存",
    group_virtual: "分页文件",
    group_system: "系统工作集",
    used: "已用",
    free: "可用",
    total: "总计",
    administrator: "管理员",
    standard_user: "标准权限",
    regions: "清理区域",
    show_window: "显示 / 隐藏",
    tray_regions: "内存清理区域",
    tray_threshold: "自动清理阈值",
    tray_interval: "自动清理间隔",
    dont_ask_again: "不再提示",
    status_ready: "就绪",
    status_cleaning: "正在清理…",
    status_auto_cleaning: "自动清理中…",
    status_partial: "部分区域未成功：",
    status_elevating: "正在请求管理员权限…",
    status_saved_error: "保存配置失败：",

    reset: "重置",
    close: "关闭",
    yes: "确定",
    no: "取消",
    confirm_title: "确认清理",
    confirm_text: "确定要清理内存吗？",
    warning_title: "警告",
    warning_text: "清理「待机列表」或「已修改页面列表」可能导致系统运行不稳定，确定要启用吗？",
    reset_confirm: "确定将全部设置恢复为默认值吗？",

    page_general: "常规",
    page_memory: "内存清理",
    page_appearance: "外观",
    page_tray: "托盘图标",
    page_advanced: "高级",
    options: "选项",
    start_with_windows: "开机自启",
    start_minimized: "最小化启动（不显示 / 隐藏）",
    skip_uac: "跳过“用户账户控制（UAC）”提示",
    follow_system: "跟随系统",

    autoreduct_enable: "物理内存占用达到",
    autoreduct_interval_enable: "每隔",
    hotkey_enable: "启用全局热键",
    minutes: "分钟",

    tray_options: "托盘图标选项",
    tray_transparency: "透明背景",
    tray_border: "显示边框",
    tray_round: "圆角",
    tray_change_bg: "超阈值时改变背景色",
    tray_antialias: "文字抗锯齿",
    font_hint: "字体",
    color_text: "文字颜色",
    color_bg: "背景颜色",
    color_warning: "警告颜色",
    color_danger: "危险颜色",
    level_warning: "警告阈值",
    level_danger: "危险阈值",

    tray_actions: "鼠标动作",
    action_left: "左键单击",
    action_middle: "中键单击",
    action_show: "显示 / 隐藏",
    action_clean: "清理内存",
    action_taskmgr: "任务管理器",
    show_clean_result: "清理后显示气泡通知",
    notification_sound: "播放提示音",

    allow_standby: "自动清理时包含待机/已修改页面列表",
    log_results: "把清理结果写入日志",
    config_path: "配置文件",
    uac_task_hint: "跳过 UAC 需要管理员权限，将创建登录时运行的计划任务",

    about_text: "Windows 内存监控与清理工具，支持按占用率或时间间隔自动清理。",
    region_names: [
        "工作集",
        "系统文件缓存",
        "已修改文件缓存",
        "已修改页面列表",
        "待机列表",
        "待机列表（优先级 0）",
        "注册表缓存",
        "合并内存列表",
    ],
};

pub static EN: Strings = Strings {
    is_zh: false,
    app_name: crate::WINDOW_TITLE,

    file: "File",
    view: "View",
    trend: "Memory trend",
    history: "Cleanup history",
    settings_menu: "Settings",
    help: "Help",
    settings_item: "Settings…",
    exit: "Exit",
    always_on_top: "Always on top",
    dark_theme: "Dark theme",
    confirm_before_clean: "Confirm before cleaning",
    language: "Language",
    guide: "User guide",
    open_config: "Open config folder",
    about: "About",

    clean: "Clean memory",
    group_physical: "Physical memory",
    group_virtual: "Pagefile",
    group_system: "System working set",
    used: "Used",
    free: "Available",
    total: "Total",
    administrator: "Administrator",
    standard_user: "Standard user",
    regions: "Regions",
    show_window: "Show / Hide",
    tray_regions: "Memory regions",
    tray_threshold: "Auto cleanup threshold",
    tray_interval: "Auto cleanup interval",
    dont_ask_again: "Do not ask again",
    status_ready: "Ready",
    status_cleaning: "Cleaning...",
    status_auto_cleaning: "Auto cleaning...",
    status_partial: "Some regions failed: ",
    status_elevating: "Requesting administrator rights…",
    status_saved_error: "Failed to save settings: ",

    reset: "Reset",
    close: "Close",
    yes: "Yes",
    no: "No",
    confirm_title: "Confirm cleaning",
    confirm_text: "Clean memory now?",
    warning_title: "Warning",
    warning_text: "Cleaning the standby list or modified page list may make the system unstable. Enable it anyway?",
    reset_confirm: "Reset all settings to their defaults?",

    page_general: "General",
    page_memory: "Memory",
    page_appearance: "Appearance",
    page_tray: "Tray icon",
    page_advanced: "Advanced",
    options: "Options",
    start_with_windows: "Start with Windows",
    start_minimized: "Start minimized",
    skip_uac: "Skip User Account Control (UAC) warning",
    follow_system: "System",

    autoreduct_enable: "When usage reaches",
    autoreduct_interval_enable: "Clean every",
    hotkey_enable: "Enable global hotkey",
    minutes: "min",

    tray_options: "Tray icon options",
    tray_transparency: "Transparent background",
    tray_border: "Show border",
    tray_round: "Rounded corners",
    tray_change_bg: "Change background above threshold",
    tray_antialias: "Antialias text",
    font_hint: "Font",
    color_text: "Text color",
    color_bg: "Background color",
    color_warning: "Warning color",
    color_danger: "Danger color",
    level_warning: "Warning level",
    level_danger: "Danger level",

    tray_actions: "Mouse actions",
    action_left: "Left click",
    action_middle: "Middle click",
    action_show: "Show / Hide",
    action_clean: "Clean memory",
    action_taskmgr: "Task manager",
    show_clean_result: "Show balloon after cleaning",
    notification_sound: "Play notification sound",

    allow_standby: "Include standby & modified lists in auto cleanup",
    log_results: "Write clean results to log",
    config_path: "Config file",
    uac_task_hint: "Skipping UAC needs administrator rights (creates a logon task)",

    about_text: "Monitor Windows memory and clean it on demand, at a usage threshold or on a schedule.",
    region_names: [
        "Working set",
        "System file cache",
        "Modified file cache",
        "Modified page list",
        "Standby list",
        "Standby list (priority 0)",
        "Registry cache",
        "Combine memory lists",
    ],
};

/// 托盘的鼠标动作取值（与原版一致）
pub const ACTION_SHOW: u32 = 0;
pub const ACTION_CLEAN: u32 = 1;
pub const ACTION_TASKMGR: u32 = 2;
