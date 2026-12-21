//! 未文档化的 NT 接口声明。
//!
//! `windows` crate 导出了 `NtQuerySystemInformation`（在 `Wdk` 命名空间），
//! 但 **没有** 导出 `NtSetSystemInformation`，因此这里自行声明。
//! 常量取值与结构布局参照 phnt（winsiderss/phnt）与 Mem Reduct 的原实现。

use core::ffi::c_void;

use windows::Wdk::System::SystemInformation::SYSTEM_INFORMATION_CLASS;
use windows::Win32::Foundation::{HANDLE, NTSTATUS};

#[link(name = "ntdll")]
unsafe extern "system" {
    pub fn NtSetSystemInformation(
        system_information_class: SYSTEM_INFORMATION_CLASS,
        system_information: *const c_void,
        system_information_length: u32,
    ) -> NTSTATUS;

    pub fn NtQuerySystemInformation(
        system_information_class: SYSTEM_INFORMATION_CLASS,
        system_information: *mut c_void,
        system_information_length: u32,
        return_length: *mut u32,
    ) -> NTSTATUS;
}

/// 内存列表信息（查询：内存列表页数；设置：内存清理命令），Windows Vista+
pub const SYSTEM_MEMORY_LIST_INFORMATION: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(80);
/// 系统文件缓存信息（查询）
pub const SYSTEM_FILE_CACHE_INFORMATION: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(21);
/// 系统文件缓存信息，设置时需要 SeIncreaseQuotaPrivilege
pub const SYSTEM_FILE_CACHE_INFORMATION_EX: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(81);
/// 合并物理内存列表，Windows 10+
pub const SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION: SYSTEM_INFORMATION_CLASS =
    SYSTEM_INFORMATION_CLASS(130);
/// 触发注册表 hive 回写，Windows 8.1+
pub const SYSTEM_REGISTRY_RECONCILIATION_INFORMATION: SYSTEM_INFORMATION_CLASS =
    SYSTEM_INFORMATION_CLASS(155);

/// `NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, ...)` 的命令码
#[repr(u32)]
#[derive(Clone, Copy, Debug)]
pub enum MemoryListCommand {
    MemoryEmptyWorkingSets = 2,
    MemoryFlushModifiedList = 3,
    MemoryPurgeStandbyList = 4,
    MemoryPurgeLowPriorityStandbyList = 5,
}

/// `SYSTEM_MEMORY_LIST_INFORMATION`：22 个 SIZE_T，共 176 字节（x64）
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct SystemMemoryListInformation {
    pub zero_page_count: usize,
    pub free_page_count: usize,
    pub modified_page_count: usize,
    pub modified_no_write_page_count: usize,
    pub bad_page_count: usize,
    /// 各优先级（0-7）的待机页
    pub page_count_by_priority: [usize; 8],
    pub repurposed_pages_by_priority: [usize; 8],
    pub modified_page_count_page_file: usize,
}

impl SystemMemoryListInformation {
    /// 待机列表总页数（所有优先级之和）
    pub fn standby_pages(&self) -> usize {
        self.page_count_by_priority.iter().sum()
    }
}

/// `SYSTEM_FILECACHE_INFORMATION`：64 字节，仅 `minimum/maximum_working_set` 用于设置
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct SystemFileCacheInformation {
    pub current_size: usize,
    pub peak_size: usize,
    pub page_fault_count: u32,
    pub padding: u32,
    pub minimum_working_set: usize,
    pub maximum_working_set: usize,
    pub current_size_including_transition_pages: usize,
    pub peak_size_including_transition_pages: usize,
    pub transition_repurpose_count: u32,
    pub flags: u32,
}

/// `MEMORY_COMBINE_INFORMATION_EX`：24 字节（x64）
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct MemoryCombineInformationEx {
    pub handle: HANDLE,
    pub pages_combined: usize,
    pub flags: u32,
}

/// NTSTATUS 是否表示成功（`>= 0`）
pub fn nt_success(status: NTSTATUS) -> bool {
    status.0 >= 0
}
