//! 内存采样，算法与原版 routine 库的 `_r_sys_getmemoryinfo` 一致。
//!
//! 三组指标（对应主界面 3 个分组）：
//! - 物理内存：`GlobalMemoryStatusEx`（原版用 SystemBasicInformation + SystemPerformanceInformation）
//! - 分页文件：使用 `EnumPageFilesW`，按分页文件实际大小累加
//! - 系统缓存/工作集：`SystemFileCacheInformation`，total=PeakSize、used=CurrentSize

use windows::Win32::System::ProcessStatus::{ENUM_PAGE_FILE_INFORMATION, EnumPageFilesW};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::core::{BOOL, PCWSTR};

use crate::nt::{
    NtQuerySystemInformation, SYSTEM_FILE_CACHE_INFORMATION, SYSTEM_MEMORY_LIST_INFORMATION,
    SystemFileCacheInformation, SystemMemoryListInformation, nt_success,
};

/// 单个内存对象的 总量/空闲/已用
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryObject {
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
}

impl MemoryObject {
    pub fn percent(&self) -> f64 {
        if self.total_bytes == 0 {
            0.0
        } else {
            self.used_bytes as f64 * 100.0 / self.total_bytes as f64
        }
    }

    /// 托盘用的整型百分比
    pub fn percent_u32(&self) -> u32 {
        self.percent().min(100.0) as u32
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MemorySnapshot {
    pub physical: MemoryObject,
    /// 原版的 page_file（界面上的「分页文件」）
    pub page_file: MemoryObject,
    /// 原版的 system_cache（界面上的「系统工作集」）
    pub system_cache: MemoryObject,

    pub page_size: u64,
    /// 查询失败时区分「无数据」和实际的零页。
    pub memory_lists_available: bool,
    pub standby_bytes: u64,
    pub modified_bytes: u64,
    pub process_count: u32,
    pub handle_count: u32,
    pub thread_count: u32,
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
}

impl MemorySnapshot {
    pub fn sample() -> Self {
        let mut snapshot = Self::default();

        // 页大小 / 进程数 / 提交量
        let mut perf = PERFORMANCE_INFORMATION {
            cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
            ..Default::default()
        };
        if unsafe { GetPerformanceInfo(&mut perf, perf.cb) }.is_ok() {
            snapshot.page_size = perf.PageSize as u64;
            snapshot.process_count = perf.ProcessCount;
            snapshot.handle_count = perf.HandleCount;
            snapshot.thread_count = perf.ThreadCount;
            snapshot.commit_total_bytes = perf.CommitTotal as u64 * snapshot.page_size;
            snapshot.commit_limit_bytes = perf.CommitLimit as u64 * snapshot.page_size;
        }

        // 物理内存
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut status) }.is_ok() {
            snapshot.physical = MemoryObject {
                total_bytes: status.ullTotalPhys,
                free_bytes: status.ullAvailPhys,
                used_bytes: status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
            };
        }

        snapshot.page_file = sample_page_file(snapshot.page_size);
        snapshot.system_cache = sample_system_cache();

        // 待机/已修改页（清理效果与后续统计用）
        let mut list = SystemMemoryListInformation::default();
        let mut returned = 0u32;
        let result = unsafe {
            NtQuerySystemInformation(
                SYSTEM_MEMORY_LIST_INFORMATION,
                (&raw mut list).cast(),
                size_of::<SystemMemoryListInformation>() as u32,
                &mut returned,
            )
        };
        if nt_success(result) {
            snapshot.memory_lists_available = snapshot.page_size != 0;
            snapshot.standby_bytes = list.standby_pages() as u64 * snapshot.page_size;
            snapshot.modified_bytes = list.modified_page_count as u64 * snapshot.page_size;
        }

        snapshot
    }

    /// 主界面列表用的整型百分比
    pub fn physical_percent(&self) -> u32 {
        self.physical.percent_u32()
    }
}

/// 系统将每个分页文件的大小和当前用量以页为单位返回。
fn sample_page_file(page_size: u64) -> MemoryObject {
    unsafe extern "system" fn add_file(
        context: *mut core::ffi::c_void,
        info: *mut ENUM_PAGE_FILE_INFORMATION,
        _name: PCWSTR,
    ) -> BOOL {
        // EnumPageFilesW 在本次调用内同步枚举，context 指向下方栈上的计数器。
        let (counts, file) = unsafe { (&mut *context.cast::<PageCounts>(), &*info) };
        counts.add(file.TotalSize as u64, file.TotalInUse as u64);
        BOOL(1)
    }
    let mut counts = PageCounts::default();
    if unsafe { EnumPageFilesW(Some(add_file), (&raw mut counts).cast()) }.is_err() {
        return MemoryObject::default();
    }
    counts.bytes(page_size)
}

#[derive(Default)]
struct PageCounts {
    total: u64,
    used: u64,
}

impl PageCounts {
    fn add(&mut self, total: u64, used: u64) {
        self.total += total;
        self.used += used.min(total);
    }

    fn bytes(self, page_size: u64) -> MemoryObject {
        MemoryObject {
            total_bytes: self.total * page_size,
            used_bytes: self.used * page_size,
            free_bytes: (self.total - self.used) * page_size,
        }
    }
}

/// 系统文件缓存：total 取历史峰值，used 取当前值（与原版展示一致）
fn sample_system_cache() -> MemoryObject {
    let mut info = SystemFileCacheInformation::default();
    let mut returned = 0u32;

    let status = unsafe {
        NtQuerySystemInformation(
            SYSTEM_FILE_CACHE_INFORMATION,
            (&raw mut info).cast(),
            size_of::<SystemFileCacheInformation>() as u32,
            &mut returned,
        )
    };

    if !nt_success(status) {
        return MemoryObject::default();
    }

    MemoryObject {
        total_bytes: info.peak_size as u64,
        used_bytes: info.current_size as u64,
        free_bytes: (info.peak_size.saturating_sub(info.current_size)) as u64,
    }
}

/// 把字节数格式化成易读文本，例如 `1.20 GB`、`314 MB`
pub fn format_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else {
        format!("{:.0} MB", value / MB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_page_files_in_bytes() {
        let mut counts = PageCounts::default();
        counts.add(1024, 512);
        counts.add(3072, 512);
        let memory = counts.bytes(4096);
        assert_eq!(memory.total_bytes, 16 * 1024 * 1024);
        assert_eq!(memory.used_bytes, 4 * 1024 * 1024);
        assert_eq!(memory.free_bytes, 12 * 1024 * 1024);
        assert_eq!(memory.percent(), 25.);
    }

    #[test]
    fn handles_disabled_page_file() {
        assert_eq!(PageCounts::default().bytes(4096).percent(), 0.);
    }
}
