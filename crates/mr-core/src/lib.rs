//! MemGo 的核心逻辑：Windows 内存采样、8 区域清理、特权与提权。
//!
//! 该 crate 不依赖任何 UI，可单独做单元测试或命令行集成。

pub mod clean;
pub mod elevate;
pub mod instance;
pub mod memory;
pub mod nt;
pub mod privilege;
pub mod processes;
pub mod settings;
pub mod volume;

pub use clean::{
    CleanReport, REGION_ALL, REGION_COMBINE_LISTS, REGION_DEFAULT, REGION_FREEZES,
    REGION_MODIFIED_LIST, REGION_REGISTRY_CACHE, REGION_STANDBY, REGION_STANDBY_PRIORITY0,
    REGION_SYSTEM_FILE_CACHE, REGION_VOLUME_CACHE, REGION_WORKING_SET, REGIONS, RegionInfo,
    RegionMask, StepResult, clean,
};
pub use elevate::{is_elevated, relaunch_as_admin};
pub use instance::{acquire_single_instance, acquire_single_instance_timeout};
pub use memory::{MemorySnapshot, format_bytes};
pub use privilege::{PrivilegeStatus, enable_cleanup_privileges};
pub use settings::{Settings, config_path};
