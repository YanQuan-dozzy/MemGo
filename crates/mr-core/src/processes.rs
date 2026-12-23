//! 只读取有查询权限的进程工作集。进程退出或受保护时跳过该条。
use windows::Win32::{
    Foundation::CloseHandle,
    System::{
        ProcessStatus::{EnumProcesses, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    },
};
use windows::core::PWSTR;

#[derive(Debug)]
pub struct ProcessUsage {
    pub pid: u32,
    pub name: String,
    pub bytes: u64,
}

pub fn top_processes() -> windows::core::Result<Vec<ProcessUsage>> {
    let mut ids = vec![0u32; 1024];
    loop {
        let mut bytes = 0;
        let capacity = size_of_val(ids.as_slice()) as u32;
        unsafe { EnumProcesses(ids.as_mut_ptr(), capacity, &mut bytes)? };
        if bytes < capacity {
            ids.truncate(bytes as usize / size_of::<u32>());
            break;
        }
        ids.resize(ids.len() * 2, 0);
    }
    let mut top = Vec::with_capacity(11);
    let mut path = vec![0u16; 32768];
    for pid in ids {
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
        else {
            continue;
        };
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let mut len = path.len() as u32;
        let readable = unsafe {
            let ok = GetProcessMemoryInfo(handle, &mut counters, size).is_ok()
                && (top.len() < 10
                    || top
                        .last()
                        .is_some_and(|p: &ProcessUsage| p.bytes < counters.WorkingSetSize as u64))
                && QueryFullProcessImageNameW(
                    handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(path.as_mut_ptr()),
                    &mut len,
                )
                .is_ok();
            let _ = CloseHandle(handle);
            ok
        };
        if readable {
            let name = path[..len as usize]
                .rsplit(|&ch| ch == b'\\' as u16)
                .next()
                .unwrap_or_default();
            top.push(ProcessUsage {
                pid,
                name: String::from_utf16_lossy(name),
                bytes: counters.WorkingSetSize as u64,
            });
            top.sort_unstable_by_key(|p| (std::cmp::Reverse(p.bytes), p.pid));
            top.truncate(10);
        }
    }
    Ok(top)
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_largest_accessible_working_sets_in_order() {
        let rows = super::top_processes().unwrap();
        assert!((1..=10).contains(&rows.len()));
        assert!(rows.windows(2).all(|pair| pair[0].bytes >= pair[1].bytes));
        assert!(
            rows.iter()
                .all(|row| !row.name.is_empty() && !row.name.contains('\\'))
        );
    }
}
