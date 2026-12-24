//! 少量 Win32 封装：ShellExecute、进程句柄与共享内存。

use std::ptr::{null, null_mut};

use anyhow::{anyhow, bail, Context, Result};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_CANCELLED, HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_READ, FILE_MAP_WRITE,
    MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, TerminateProcess, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNORMAL,
};

pub fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 调用 ShellExecuteExW。`run_as = true` 时通过 `runas` 动词请求提权。
pub fn shell_execute_ex(
    file: &str,
    params: &str,
    dir: &str,
    run_as: bool,
) -> Result<Option<HANDLE>> {
    let verb = to_wide(if run_as { "runas" } else { "open" });
    let file_w = to_wide(file);
    let params_w = to_wide(params);
    let dir_w = if dir.is_empty() {
        Vec::new()
    } else {
        to_wide(dir)
    };

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file_w.as_ptr();
    info.lpParameters = if params.is_empty() {
        null()
    } else {
        params_w.as_ptr()
    };
    info.lpDirectory = if dir_w.is_empty() {
        null()
    } else {
        dir_w.as_ptr()
    };
    info.nShow = SW_SHOWNORMAL;

    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        if code == ERROR_CANCELLED {
            bail!("操作已取消或未获得管理员权限");
        }
        bail!("ShellExecuteExW 失败: Win32 错误 {code}");
    }

    if info.hProcess.is_null() {
        Ok(None)
    } else {
        Ok(Some(info.hProcess))
    }
}

pub fn shell_open(file: &str, params: &str, dir: &str) -> Result<()> {
    shell_execute_ex(file, params, dir, false).map(|_| ())
}

/// 当前进程是否以管理员身份运行。
pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION {
            TokenIsElevated: 0,
        };
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut TOKEN_ELEVATION as *mut core::ffi::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// 以管理员身份重新启动当前程序（保留命令行参数）。
pub fn restart_as_admin() -> Result<()> {
    let exe = std::env::current_exe().context("获取程序路径失败")?;
    let exe_text = exe.to_string_lossy().into_owned();
    let dir = exe
        .parent()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    let params = std::env::args_os()
        .skip(1)
        .map(|arg| quote_arg(&arg.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ");
    if let Some(handle) = shell_execute_ex(&exe_text, &params, &dir, true)? {
        close_handle(handle);
    }
    Ok(())
}

/// 程序启动时若未提权，自动通过 UAC 以管理员身份重新启动自身。
pub fn elevate_self() -> Result<()> {
    restart_as_admin()
}

/// 按 Windows 命令行规则转义单个参数。
fn quote_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".to_owned();
    }
    if !arg.chars().any(|ch| matches!(ch, ' ' | '\t' | '"')) {
        return arg.to_owned();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => {
                backslashes += 1;
            }
            '"' => {
                out.extend(std::iter::repeat('\\').take(backslashes + 1));
                out.push('"');
                backslashes = 0;
            }
            other => {
                out.extend(std::iter::repeat('\\').take(backslashes));
                backslashes = 0;
                out.push(other);
            }
        }
    }
    out.extend(std::iter::repeat('\\').take(backslashes));
    out.push('"');
    out
}

pub fn open_process(pid: u32) -> Result<HANDLE> {
    let handle = unsafe {
        OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | 0x0010_0000, // SYNCHRONIZE
            0,
            pid,
        )
    };
    if handle.is_null() {
        let code = unsafe { GetLastError() };
        return Err(anyhow!("OpenProcess({pid}) 失败: Win32 错误 {code}"));
    }
    Ok(handle)
}

pub fn process_alive(handle: HANDLE) -> bool {
    if handle.is_null() {
        return false;
    }
    unsafe { WaitForSingleObject(handle, 0) == WAIT_TIMEOUT }
}

pub fn terminate_process(handle: HANDLE) {
    if !handle.is_null() {
        unsafe {
            TerminateProcess(handle, 0);
        }
    }
}

pub fn close_handle(handle: HANDLE) {
    if !handle.is_null() {
        unsafe {
            CloseHandle(handle);
        }
    }
}

pub fn foreground_process_id() -> u32 {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return 0;
        }
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, &mut pid);
        pid
    }
}

/// 共享内存映射，对应 C# 版 `MemoryMappedFile.CreateOrOpen(name, 1024)`。
pub struct SharedMapping {
    handle: HANDLE,
    ptr: *mut u8,
    len: usize,
}

unsafe impl Send for SharedMapping {}

impl SharedMapping {
    pub fn create(name: &str, len: usize) -> Result<Self> {
        let name_w = to_wide(name);
        let handle = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                null(),
                PAGE_READWRITE,
                0,
                len as u32,
                name_w.as_ptr(),
            )
        };
        if handle.is_null() {
            let code = unsafe { GetLastError() };
            return Err(anyhow!("CreateFileMappingW 失败: Win32 错误 {code}"));
        }

        let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, len) };
        if view.Value.is_null() {
            let code = unsafe { GetLastError() };
            close_handle(handle);
            return Err(anyhow!("MapViewOfFile 失败: Win32 错误 {code}"));
        }

        let ptr = view.Value as *mut u8;
        unsafe {
            std::ptr::write_bytes(ptr, 0, len);
        }

        Ok(Self { handle, ptr, len })
    }

    pub fn as_mut_ptr<T>(&self) -> *mut T {
        self.ptr as *mut T
    }

    pub fn len(&self) -> usize {
        self.len
    }
}

impl Drop for SharedMapping {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.ptr as *mut core::ffi::c_void,
            });
            CloseHandle(self.handle);
        }
    }
}

/// 避免 unused 警告（调试输出用）。
pub fn handle_debug(handle: HANDLE) -> usize {
    handle as usize
}

pub fn null_handle() -> HANDLE {
    null_mut()
}

/// 把 `HANDLE`（`*mut c_void`）安全地跨线程传递（仅用于移交句柄所有权）。
pub struct SendHandle(pub HANDLE);

unsafe impl Send for SendHandle {}

impl SendHandle {
    pub fn get(&self) -> HANDLE {
        self.0
    }
}
