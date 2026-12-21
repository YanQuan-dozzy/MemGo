//! 单实例：命名互斥体。

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::PCWSTR;

/// 尝试成为唯一实例（不等待）。
pub fn acquire_single_instance(name: &str) -> bool {
    acquire_single_instance_timeout(name, Duration::ZERO)
}

/// 在 `timeout` 内重试获取互斥体。
///
/// 管理员重启通过 `elevate::take_over_instance` 直接接管原互斥体。
pub fn acquire_single_instance_timeout(name: &str, timeout: Duration) -> bool {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let deadline = Instant::now() + timeout;

    loop {
        unsafe {
            match CreateMutexW(None, true, PCWSTR(wide.as_ptr())) {
                Ok(handle) => {
                    let already_exists = GetLastError() == ERROR_ALREADY_EXISTS;

                    if !already_exists {
                        // 句柄没有 Drop：进程存活期间一直持有这把锁
                        let _ = handle;
                        return true;
                    }

                    // 已有实例持有：关掉这次多拿到的引用，稍后重试
                    let _ = CloseHandle(handle);
                }
                // 普通进程可能没有权限以完全访问模式打开管理员实例的互斥体。
                Err(err) => return err.code() != ERROR_ACCESS_DENIED.to_hresult(),
            }
        }

        if Instant::now() >= deadline {
            return false;
        }

        std::thread::sleep(Duration::from_millis(100));
    }
}
