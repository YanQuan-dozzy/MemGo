//! 内存清理：8 个区域，掩码与原版 Mem Reduct 的 `REDUCT_*` 完全一致。

use core::ffi::c_void;

use crate::memory::MemorySnapshot;
use crate::nt::{
    MemoryCombineInformationEx, MemoryListCommand, NtSetSystemInformation,
    SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION, SYSTEM_FILE_CACHE_INFORMATION_EX,
    SYSTEM_MEMORY_LIST_INFORMATION, SYSTEM_REGISTRY_RECONCILIATION_INFORMATION,
    SystemFileCacheInformation, nt_success,
};
use crate::volume;

pub type RegionMask = u32;

pub const REGION_WORKING_SET: RegionMask = 0x01;
pub const REGION_SYSTEM_FILE_CACHE: RegionMask = 0x02;
pub const REGION_STANDBY_PRIORITY0: RegionMask = 0x04;
pub const REGION_STANDBY: RegionMask = 0x08;
pub const REGION_MODIFIED_LIST: RegionMask = 0x10;
pub const REGION_COMBINE_LISTS: RegionMask = 0x20;
pub const REGION_REGISTRY_CACHE: RegionMask = 0x40;
pub const REGION_VOLUME_CACHE: RegionMask = 0x80;

pub const REGION_ALL: RegionMask = 0xFF;

/// 与原版 `REDUCT_MASK_DEFAULT` 一致
pub const REGION_DEFAULT: RegionMask = REGION_WORKING_SET
    | REGION_SYSTEM_FILE_CACHE
    | REGION_STANDBY_PRIORITY0
    | REGION_COMBINE_LISTS
    | REGION_REGISTRY_CACHE
    | REGION_VOLUME_CACHE;

/// 清理后会短暂影响前台程序的区域（原版 `REDUCT_MASK_FREEZES`）
pub const REGION_FREEZES: RegionMask = REGION_STANDBY | REGION_MODIFIED_LIST;

#[derive(Clone, Copy, Debug)]
pub struct RegionInfo {
    pub mask: RegionMask,
    pub name: &'static str,
    pub hint: &'static str,
}

/// 界面展示顺序，与原版菜单/设置页一致
pub const REGIONS: [RegionInfo; 8] = [
    RegionInfo {
        mask: REGION_WORKING_SET,
        name: "工作集",
        hint: "清空所有进程（含系统）的工作集",
    },
    RegionInfo {
        mask: REGION_SYSTEM_FILE_CACHE,
        name: "系统文件缓存",
        hint: "收缩系统文件缓存工作集",
    },
    RegionInfo {
        mask: REGION_VOLUME_CACHE,
        name: "已修改文件缓存",
        hint: "刷新各卷的文件写入缓存",
    },
    RegionInfo {
        mask: REGION_MODIFIED_LIST,
        name: "已修改页面列表",
        hint: "回写已修改页，可能让前台程序短暂卡顿",
    },
    RegionInfo {
        mask: REGION_STANDBY,
        name: "待机列表",
        hint: "清空全部待机页，可能让前台程序短暂卡顿",
    },
    RegionInfo {
        mask: REGION_STANDBY_PRIORITY0,
        name: "待机列表（无优先级）",
        hint: "清空最低优先级的待机页",
    },
    RegionInfo {
        mask: REGION_REGISTRY_CACHE,
        name: "注册表缓存",
        hint: "触发注册表 hive 回写，Windows 8.1+",
    },
    RegionInfo {
        mask: REGION_COMBINE_LISTS,
        name: "合并内存列表",
        hint: "Windows 10+ 的合并物理内存列表",
    },
];

/// 单项清理结果
#[derive(Clone, Copy, Debug)]
pub struct StepResult {
    pub label: &'static str,
    pub ok: bool,
    /// NTSTATUS 或 Win32 错误码，0 表示成功
    pub code: u32,
}

#[derive(Clone, Debug)]
pub struct CleanReport {
    pub before: MemorySnapshot,
    pub after: MemorySnapshot,
    pub steps: Vec<StepResult>,
}

impl CleanReport {
    /// 物理内存释放量（负值表示反而涨了）
    pub fn freed_bytes(&self) -> i64 {
        self.before.physical.used_bytes as i64 - self.after.physical.used_bytes as i64
    }

    pub fn all_ok(&self) -> bool {
        self.steps.iter().all(|step| step.ok)
    }

    pub fn failed(&self) -> impl Iterator<Item = &StepResult> {
        self.steps.iter().filter(|step| !step.ok)
    }
}

fn set_memory_list(label: &'static str, command: MemoryListCommand) -> StepResult {
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            (&command as *const MemoryListCommand).cast::<c_void>(),
            size_of::<MemoryListCommand>() as u32,
        )
    };

    StepResult {
        label,
        ok: nt_success(status),
        code: status.0 as u32,
    }
}

fn purge_system_file_cache() -> StepResult {
    let info = SystemFileCacheInformation {
        minimum_working_set: usize::MAX,
        maximum_working_set: usize::MAX,
        ..Default::default()
    };

    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_FILE_CACHE_INFORMATION_EX,
            (&info as *const SystemFileCacheInformation).cast::<c_void>(),
            size_of::<SystemFileCacheInformation>() as u32,
        )
    };

    StepResult {
        label: "系统文件缓存",
        ok: nt_success(status),
        code: status.0 as u32,
    }
}

fn flush_registry_cache() -> StepResult {
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_REGISTRY_RECONCILIATION_INFORMATION,
            core::ptr::null(),
            0,
        )
    };

    StepResult {
        label: "注册表缓存",
        ok: nt_success(status),
        code: status.0 as u32,
    }
}

fn combine_memory_lists() -> StepResult {
    // 系统会将合并的页数写回 pages_combined。
    let mut info = MemoryCombineInformationEx::default();

    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_COMBINE_PHYSICAL_MEMORY_INFORMATION,
            (&raw mut info).cast::<c_void>(),
            size_of::<MemoryCombineInformationEx>() as u32,
        )
    };

    StepResult {
        label: "合并内存列表",
        ok: nt_success(status),
        code: status.0 as u32,
    }
}

fn volume_cache_result(results: windows::core::Result<Vec<volume::VolumeResult>>) -> StepResult {
    let code = match results {
        Err(err) => err.code().0 as u32,
        Ok(results) => results
            .iter()
            .find(|v| !v.ok())
            .map_or(0, |v| v.last_code()),
    };

    StepResult {
        label: "卷缓存",
        ok: code == 0,
        code,
    }
}

/// 执行一次清理，返回清理前后的内存快照与逐项结果
pub fn clean(mask: RegionMask) -> CleanReport {
    let before = MemorySnapshot::sample();
    let mut steps = Vec::with_capacity(REGIONS.len());

    // 顺序与原版 `_app_memoryclean` 保持一致
    if mask & REGION_WORKING_SET != 0 {
        steps.push(set_memory_list(
            "工作集",
            MemoryListCommand::MemoryEmptyWorkingSets,
        ));
    }
    if mask & REGION_SYSTEM_FILE_CACHE != 0 {
        steps.push(purge_system_file_cache());
    }
    if mask & REGION_VOLUME_CACHE != 0 {
        steps.push(volume_cache_result(volume::flush_all_volumes()));
    }
    if mask & REGION_MODIFIED_LIST != 0 {
        steps.push(set_memory_list(
            "已修改页面列表",
            MemoryListCommand::MemoryFlushModifiedList,
        ));
    }
    if mask & REGION_STANDBY != 0 {
        steps.push(set_memory_list(
            "待机列表",
            MemoryListCommand::MemoryPurgeStandbyList,
        ));
    }
    if mask & REGION_STANDBY_PRIORITY0 != 0 {
        steps.push(set_memory_list(
            "待机列表（优先级 0）",
            MemoryListCommand::MemoryPurgeLowPriorityStandbyList,
        ));
    }
    if mask & REGION_REGISTRY_CACHE != 0 {
        steps.push(flush_registry_cache());
    }
    if mask & REGION_COMBINE_LISTS != 0 {
        steps.push(combine_memory_lists());
    }

    let after = MemorySnapshot::sample();

    CleanReport {
        before,
        after,
        steps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;

    #[test]
    fn volume_errors_are_not_reported_as_success() {
        let result = volume_cache_result(Err(ERROR_ACCESS_DENIED.into()));
        assert!(!result.ok);
        assert_eq!(result.code, ERROR_ACCESS_DENIED.to_hresult().0 as u32);
        let mut volume = volume::VolumeResult {
            name: "test".into(),
            attempts: vec![("first", 5)],
        };
        volume.attempts.push(("retry", 0));
        assert!(volume_cache_result(Ok(vec![volume])).ok);
    }
}
