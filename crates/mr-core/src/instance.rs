//! 单实例：命名互斥体。

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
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
                // 包括拒绝访问、对象类型冲突在内的失败都没有取得锁。
                Err(_) => return false,
            }
        }

        if Instant::now() >= deadline {
            return false;
        }

        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::CreateEventW;
    use windows::core::{GUID, HSTRING, Owned};

    #[test]
    fn name_collision_with_an_event_does_not_grant_ownership() {
        let name = format!(r"Local\MemGo.Test.{}", GUID::new().unwrap().to_u128());
        let _event =
            unsafe { Owned::new(CreateEventW(None, false, false, &HSTRING::from(&name)).unwrap()) };
        assert!(!acquire_single_instance(&name));
    }
}
