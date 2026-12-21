//! 卷缓存刷新（对应 `REGION_VOLUME_CACHE`）。
//!
//! 原版走 `\Device\MountPointManager` 枚举挂载点再 `NtCreateFile`；
//! 这里用文档化的 `FindFirstVolumeW`/`FindNextVolumeW` 枚举卷 GUID，
//! 再逐个 `FlushFileBuffers`，效果等价且更易维护。

use windows::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, FindFirstVolumeW,
    FindNextVolumeW, FindVolumeClose, FlushFileBuffers, OPEN_EXISTING,
};
use windows::core::PCWSTR;

const GENERIC_READ_MASK: u32 = 0x8000_0000;
const GENERIC_WRITE_MASK: u32 = 0x4000_0000;
const SYNCHRONIZE_MASK: u32 = 0x0010_0000;
const FILE_WRITE_DATA_MASK: u32 = 0x0002;

/// 依次尝试的访问掩码：`FlushFileBuffers` 需要可写句柄
const ACCESS_PLANS: [(&str, u32); 2] = [
    (
        "GENERIC_READ|GENERIC_WRITE",
        GENERIC_READ_MASK | GENERIC_WRITE_MASK | SYNCHRONIZE_MASK,
    ),
    ("FILE_WRITE_DATA", FILE_WRITE_DATA_MASK | SYNCHRONIZE_MASK),
];

pub struct VolumeResult {
    pub name: String,
    /// (访问掩码说明, Win32 错误码)，错误码 0 表示成功
    pub attempts: Vec<(&'static str, u32)>,
}

impl VolumeResult {
    pub fn ok(&self) -> bool {
        self.attempts.iter().any(|(_, code)| *code == 0)
    }

    pub fn last_code(&self) -> u32 {
        self.attempts.last().map(|(_, code)| *code).unwrap_or(0)
    }
}

fn to_utf16z(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn flush_one(path: &str) -> Vec<(&'static str, u32)> {
    let mut attempts = Vec::with_capacity(ACCESS_PLANS.len());
    let wide = to_utf16z(path);

    unsafe {
        for (label, access) in ACCESS_PLANS {
            let handle: HANDLE = match CreateFileW(
                PCWSTR(wide.as_ptr()),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            ) {
                Ok(handle) => handle,
                Err(err) => {
                    attempts.push((label, err.code().0 as u32));
                    continue;
                }
            };

            let code = match FlushFileBuffers(handle) {
                Ok(()) => 0,
                Err(err) => err.code().0 as u32,
            };
            let _ = CloseHandle(handle);
            attempts.push((label, code));

            if code == 0 {
                break;
            }
        }
    }

    attempts
}

/// 刷新所有卷的写入缓存
pub fn flush_all_volumes() -> windows::core::Result<Vec<VolumeResult>> {
    let mut results = Vec::new();
    let mut buffer = [0u16; 1024];

    unsafe {
        let find = FindFirstVolumeW(&mut buffer)?;

        loop {
            let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
            // \\?\Volume{...}\ -> \\?\Volume{...}
            let name = String::from_utf16_lossy(&buffer[..end])
                .trim_end_matches('\\')
                .to_string();

            let attempts = flush_one(&name);
            results.push(VolumeResult { name, attempts });

            if let Err(err) = FindNextVolumeW(find, &mut buffer) {
                let _ = FindVolumeClose(find);
                return if err.code() == ERROR_NO_MORE_FILES.to_hresult() {
                    Ok(results)
                } else {
                    Err(err)
                };
            }
        }
    }
}
