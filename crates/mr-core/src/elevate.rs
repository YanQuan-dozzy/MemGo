//! UAC 按需提权。
//!
//! 程序清单保持 `asInvoker`，只有需要管理员能力时才用 `runas` 重新拉起自己，
//! 避免整个进程常驻高完整性级别（与原版 Mem Reduct 的做法一致）。

use std::os::windows::ffi::OsStrExt;

use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, OpenMutexW,
    SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, HSTRING, Owned, PCWSTR, w};

/// 当前进程是否已提权（管理员）
pub fn is_elevated() -> bool {
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

fn launch_as_admin(arguments: &str) -> Result<Owned<HANDLE>, String> {
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;

    let file: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    let params: Vec<u16> = arguments.encode_utf16().chain(Some(0)).collect();

    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };

    unsafe {
        ShellExecuteExW(&mut info).map_err(|err| {
            // 用户在 UAC 对话框点「否」时是 ERROR_CANCELLED(1223)
            format!("提权失败：{}（code {}）", err, err.code().0)
        })?;

        if info.hProcess.is_invalid() {
            return Err("提权进程已启动但未拿到进程句柄".into());
        }
        Ok(Owned::new(info.hProcess))
    }
}

/// 启动管理员进程，可选择等待一次性任务结束。
pub fn relaunch_as_admin(arguments: &str, wait: bool) -> Result<(), String> {
    let process = launch_as_admin(arguments)?;
    if wait && unsafe { WaitForSingleObject(*process, INFINITE) } != WAIT_OBJECT_0 {
        return Err("等待提权进程失败".into());
    }
    Ok(())
}

fn ready_name(id: u128) -> HSTRING {
    format!(r"Local\MemGo.Ready.{id}").into()
}

fn create_ready_event(id: u128) -> windows::core::Result<Owned<HANDLE>> {
    unsafe {
        Ok(Owned::new(CreateEventW(
            None,
            false,
            false,
            &ready_name(id),
        )?))
    }
}

/// 在独立线程调用，避免 Shell 在 GPUI 更新期间分派嵌套窗口消息。
/// 只有子进程已经打开单实例互斥体，原进程才可以退出。
pub fn restart_as_admin(arguments: &str) -> Result<(), String> {
    let id = GUID::new().map_err(|err| err.to_string())?.to_u128();
    let ready = create_ready_event(id).map_err(|err| err.to_string())?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|err| err.to_string())?;
    }
    let process = launch_as_admin(&format!("--elevated --handoff={id} {arguments}"));
    unsafe { CoUninitialize() };
    let process = process?;
    wait_for_restart(*process, *ready)
}

fn wait_for_restart(process: HANDLE, ready: HANDLE) -> Result<(), String> {
    match unsafe { WaitForMultipleObjects(&[process, ready], false, 15_000) } {
        WAIT_OBJECT_0 => Err("管理员进程在接管前已退出".into()),
        status if status.0 == WAIT_OBJECT_0.0 + 1 => Ok(()),
        WAIT_TIMEOUT => Err("等待管理员进程启动超时".into()),
        _ => Err("等待管理员进程启动失败".into()),
    }
}

/// 持有互斥体句柄再通知父进程，交接期间第三个实例仍会被拦截。
pub fn take_over_instance(name: &str, id: u128) -> windows::core::Result<()> {
    unsafe {
        let mutex = Owned::new(OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE,
            false,
            &HSTRING::from(name),
        )?);
        let ready = Owned::new(OpenEventW(EVENT_MODIFY_STATE, false, &ready_name(id))?);
        SetEvent(*ready)?;
        // 原进程退出时由系统释放所有权，WAIT_ABANDONED 同样表示已取得锁。
        match WaitForSingleObject(*mutex, 60_000) {
            WAIT_OBJECT_0 | WAIT_ABANDONED => {
                std::mem::forget(mutex);
                Ok(())
            }
            WAIT_TIMEOUT => Err(windows::Win32::Foundation::ERROR_TIMEOUT.into()),
            _ => Err(windows::core::Error::from_thread()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acquire_single_instance;
    use std::os::windows::io::AsRawHandle;
    use std::process::Command;

    #[test]
    fn restart_hands_off_mutex_after_owner_exits() {
        // 复用测试程序作为子进程，用独立名称避免影响正在运行的 MemGo。
        const HANDOFF: &str = "MEMGO_TEST_HANDOFF";
        if let Ok(id) = std::env::var(HANDOFF) {
            let name = format!(r"Local\MemGo.Test.{id}");
            take_over_instance(&name, id.parse().unwrap()).unwrap();
            assert!(!acquire_single_instance(&name));
            return;
        }

        let mut child = std::thread::spawn(|| {
            let id = GUID::new().unwrap().to_u128();
            let name = format!(r"Local\MemGo.Test.{id}");
            assert!(acquire_single_instance(&name));
            let ready = create_ready_event(id).unwrap();
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "elevate::tests::restart_hands_off_mutex_after_owner_exits",
                ])
                .env(HANDOFF, id.to_string())
                .spawn()
                .unwrap();
            wait_for_restart(HANDLE(child.as_raw_handle()), *ready).unwrap();
            assert!(!acquire_single_instance(&name));
            assert!(child.try_wait().unwrap().is_none());
            // 退出持锁线程，模拟原进程退出时系统放弃互斥体。
            child
        })
        .join()
        .unwrap();
        assert_eq!(
            unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), 5000) },
            WAIT_OBJECT_0
        );
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn early_child_exit_does_not_confirm_restart() {
        let ready = create_ready_event(GUID::new().unwrap().to_u128()).unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "no_matching_test"])
            .spawn()
            .unwrap();
        assert!(wait_for_restart(HANDLE(child.as_raw_handle()), *ready).is_err());
        assert!(child.wait().unwrap().success());
    }
}
