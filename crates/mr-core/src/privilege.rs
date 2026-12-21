//! 清理所需特权：`SeProfileSingleProcessPrivilege` + `SeIncreaseQuotaPrivilege`
//! （与原版 `_app_initialize` 一致；两者都要求进程已经提权）

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, GetLastError, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

pub struct PrivilegeStatus {
    pub name: &'static str,
    pub enabled: bool,
}

const REQUIRED: [(&str, &str); 2] = [
    (
        "SeProfileSingleProcessPrivilege",
        "SeProfileSingleProcessPrivilege",
    ),
    ("SeIncreaseQuotaPrivilege", "SeIncreaseQuotaPrivilege"),
];

fn enable_one(token: windows::Win32::Foundation::HANDLE, name: &str) -> bool {
    unsafe {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let mut luid = LUID::default();

        if LookupPrivilegeValueW(PCWSTR::null(), PCWSTR(wide.as_ptr()), &mut luid).is_err() {
            return false;
        }

        let privileges = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [windows::Win32::Security::LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };

        if AdjustTokenPrivileges(
            token,
            false,
            Some(&privileges),
            size_of::<TOKEN_PRIVILEGES>() as u32,
            None,
            None,
        )
        .is_err()
        {
            return false;
        }

        // AdjustTokenPrivileges 在「部分特权未持有」时仍返回成功，需要看 GetLastError
        GetLastError() == ERROR_SUCCESS
    }
}

/// 打开当前进程令牌并启用清理所需特权
pub fn enable_cleanup_privileges() -> Vec<PrivilegeStatus> {
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .is_err()
        {
            return REQUIRED
                .iter()
                .map(|(display, _)| PrivilegeStatus {
                    name: display,
                    enabled: false,
                })
                .collect();
        }

        let statuses = REQUIRED
            .iter()
            .map(|(display, system_name)| PrivilegeStatus {
                name: display,
                enabled: enable_one(token, system_name),
            })
            .collect();

        let _ = CloseHandle(token);
        statuses
    }
}
