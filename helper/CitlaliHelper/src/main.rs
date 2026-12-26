#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::mem::{size_of, zeroed};
use std::os::windows::io::{AsRawHandle, FromRawHandle, RawHandle};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    PIPE_ACCESS_DUPLEX, FILE_FLAGS_AND_ATTRIBUTES,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, NAMED_PIPE_MODE, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, CreateRemoteThread, GetExitCodeThread, ResumeThread, WaitForSingleObject,
    PROCESS_INFORMATION, STARTUPINFOW,
};

const PIPE_NAME: &str = r"\\.\pipe\CitlaliToolbox.PrivateLauncher";
const PROTOCOL_VERSION: u8 = 1;

const TYPE_REQUEST: u8 = 1;
const TYPE_RESPONSE: u8 = 2;
const TYPE_SESSION_TERMINATION: u8 = 3;

const CMD_CREATE: u8 = 1;
const CMD_START_PROCESS: u8 = 2;
const CMD_LOAD_LIBRARY: u8 = 3;
const CMD_RESUME_MAIN_THREAD: u8 = 4;

const CONTENT_NONE: u8 = 0;
const CONTENT_JSON: u8 = 1;

const MAX_CONTENT_LENGTH: i32 = 64 * 1024 * 1024;
const WAIT_TIMEOUT_MS: u32 = 30_000;

#[derive(Debug, Clone, Copy)]
struct Header {
    version: u8,
    packet_type: u8,
    command: u8,
    content_type: u8,
    content_length: i32,
    checksum: u64,
}

impl Header {
    fn encode(&self) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        bytes[0] = self.version;
        bytes[1] = self.packet_type;
        bytes[2] = self.command;
        bytes[3] = self.content_type;
        bytes[4..8].copy_from_slice(&self.content_length.to_le_bytes());
        bytes[8..16].copy_from_slice(&self.checksum.to_le_bytes());
        bytes
    }

    fn decode(bytes: &[u8; 16]) -> Self {
        Self {
            version: bytes[0],
            packet_type: bytes[1],
            command: bytes[2],
            content_type: bytes[3],
            content_length: i32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            checksum: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct CreateRequest {
    application_name: String,
    command_line: String,
    creation_flags: u32,
    current_directory: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct LoadLibraryRequest {
    library_name: String,
    library_path: String,
    function_name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct BaseResult {
    succeeded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_message: Option<String>,
}

impl BaseResult {
    fn ok() -> Self {
        Self {
            succeeded: true,
            error_message: None,
        }
    }

    fn failed(message: impl Into<String>) -> Self {
        Self {
            succeeded: false,
            error_message: Some(message.into()),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct StartProcessResult {
    succeeded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_message: Option<String>,
    process_id: u32,
}

impl StartProcessResult {
    fn ok(process_id: u32) -> Self {
        Self {
            succeeded: true,
            error_message: None,
            process_id,
        }
    }

    fn failed(message: impl Into<String>) -> Self {
        Self {
            succeeded: false,
            error_message: Some(message.into()),
            process_id: 0,
        }
    }
}

struct SpawnedProcess {
    process: HANDLE,
    thread: HANDLE,
    process_id: u32,
}

impl Drop for SpawnedProcess {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.thread);
            CloseHandle(self.process);
        }
    }
}

#[derive(Default)]
struct Session {
    create_request: Option<CreateRequest>,
    process: Option<SpawnedProcess>,
    create_error: Option<String>,
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn log_line(message: &str) {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let dir = PathBuf::from(local).join("CitlaliToolbox");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("CitlaliHelper.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{message}");
    }
}

fn create_pipe_server() -> Result<File> {
    let name = to_wide(PIPE_NAME);
    let mode: NAMED_PIPE_MODE = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    let open_mode: FILE_FLAGS_AND_ATTRIBUTES = PIPE_ACCESS_DUPLEX;
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            open_mode,
            mode,
            1,
            64 * 1024,
            64 * 1024,
            0,
            null(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        let code = unsafe { GetLastError() };
        bail!("CreateNamedPipeW failed: Win32 error {code}");
    }

    let connected = unsafe { ConnectNamedPipe(handle, null_mut()) };
    if connected == 0 {
        let code = unsafe { GetLastError() };
        if code != ERROR_PIPE_CONNECTED {
            unsafe {
                CloseHandle(handle);
            }
            bail!("ConnectNamedPipe failed: Win32 error {code}");
        }
    }

    Ok(unsafe { File::from_raw_handle(handle as RawHandle) })
}

fn read_header(pipe: &mut File) -> Result<Option<Header>> {
    let mut bytes = [0u8; 16];
    match pipe.read_exact(&mut bytes) {
        Ok(()) => Ok(Some(Header::decode(&bytes))),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn read_content(pipe: &mut File, header: &Header) -> Result<Vec<u8>> {
    if header.content_length <= 0 {
        return Ok(Vec::new());
    }
    if header.content_length > MAX_CONTENT_LENGTH {
        bail!("packet content too large: {}", header.content_length);
    }
    let mut content = vec![0u8; header.content_length as usize];
    pipe.read_exact(&mut content)?;
    if xxhash_rust::xxh64::xxh64(&content, 0) != header.checksum {
        bail!("packet checksum mismatch");
    }
    Ok(content)
}

fn write_packet(
    pipe: &mut File,
    packet_type: u8,
    command: u8,
    content_type: u8,
    content: &[u8],
) -> Result<()> {
    let checksum = xxhash_rust::xxh64::xxh64(content, 0);
    let header = Header {
        version: PROTOCOL_VERSION,
        packet_type,
        command,
        content_type,
        content_length: content.len() as i32,
        checksum,
    };
    pipe.write_all(&header.encode())?;
    if !content.is_empty() {
        pipe.write_all(content)?;
    }
    pipe.flush()?;
    Ok(())
}

fn write_response_header(pipe: &mut File, command: u8) -> Result<()> {
    write_packet(pipe, TYPE_RESPONSE, command, CONTENT_NONE, &[])
}

fn write_response_json<T: Serialize>(pipe: &mut File, command: u8, value: &T) -> Result<()> {
    let content = serde_json::to_vec(value)?;
    write_packet(pipe, TYPE_RESPONSE, command, CONTENT_JSON, &content)
}

fn decode_json<T: for<'de> Deserialize<'de>>(content: &[u8]) -> Result<T> {
    if content.is_empty() {
        return Ok(serde_json::from_slice(b"{}")?);
    }
    Ok(serde_json::from_slice(content)?)
}

fn handle_create(pipe: &mut File, session: &mut Session, header: &Header) -> Result<()> {
    let content = read_content(pipe, header)?;
    match decode_json::<CreateRequest>(&content) {
        Ok(request) if !request.application_name.is_empty() => {
            session.create_request = Some(request);
            session.create_error = None;
        }
        Ok(_) => {
            session.create_error = Some("Create request has empty ApplicationName".to_owned());
        }
        Err(error) => {
            session.create_error = Some(format!("Invalid Create request: {error}"));
        }
    }
    write_response_header(pipe, CMD_CREATE)
}

fn handle_start_process(pipe: &mut File, session: &mut Session) -> Result<()> {
    if let Some(error) = &session.create_error {
        return write_response_json(pipe, CMD_START_PROCESS, &StartProcessResult::failed(error.clone()));
    }
    let Some(request) = session.create_request.clone() else {
        return write_response_json(
            pipe,
            CMD_START_PROCESS,
            &StartProcessResult::failed("Create was not called"),
        );
    };
    if session.process.is_some() {
        return write_response_json(
            pipe,
            CMD_START_PROCESS,
            &StartProcessResult::failed("Process was already started"),
        );
    }

    let application = to_wide(&request.application_name);
    let mut command_line = to_wide(&request.command_line);
    let current_dir = if request.current_directory.is_empty() {
        None
    } else {
        Some(to_wide(&request.current_directory))
    };

    let mut startup: STARTUPINFOW = unsafe { zeroed() };
    startup.cb = size_of::<STARTUPINFOW>() as u32;
    let mut process_info: PROCESS_INFORMATION = unsafe { zeroed() };

    let ok = unsafe {
        CreateProcessW(
            application.as_ptr(),
            if request.command_line.is_empty() {
                null_mut()
            } else {
                command_line.as_mut_ptr()
            },
            null(),
            null(),
            0,
            request.creation_flags,
            null(),
            current_dir.as_ref().map_or(null(), |dir| dir.as_ptr()),
            &startup,
            &mut process_info,
        )
    };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        let message = format!("CreateProcessW failed: Win32 error {code}");
        log_line(&message);
        return write_response_json(pipe, CMD_START_PROCESS, &StartProcessResult::failed(message));
    }

    let process_id = process_info.dwProcessId;
    session.process = Some(SpawnedProcess {
        process: process_info.hProcess,
        thread: process_info.hThread,
        process_id,
    });
    write_response_json(pipe, CMD_START_PROCESS, &StartProcessResult::ok(process_id))
}

fn handle_load_library(pipe: &mut File, session: &mut Session, header: &Header) -> Result<()> {
    let content = read_content(pipe, header)?;
    let request: LoadLibraryRequest = match decode_json(&content) {
        Ok(request) => request,
        Err(error) => {
            return write_response_json(
                pipe,
                CMD_LOAD_LIBRARY,
                &BaseResult::failed(format!("Invalid LoadLibrary request: {error}")),
            );
        }
    };

    let result = inject_library(session, &request);
    match result {
        Ok(()) => write_response_json(pipe, CMD_LOAD_LIBRARY, &BaseResult::ok()),
        Err(error) => {
            log_line(&format!("LoadLibrary failed: {error:#}"));
            write_response_json(pipe, CMD_LOAD_LIBRARY, &BaseResult::failed(format!("{error:#}")))
        }
    }
}

fn inject_library(session: &Session, request: &LoadLibraryRequest) -> Result<()> {
    if request.function_name.is_some() {
        bail!("FunctionName is not supported");
    }
    if request.library_path.is_empty() {
        bail!("LibraryPath is empty");
    }
    let Some(spawned) = &session.process else {
        bail!("Process was not started");
    };

    let path_wide = to_wide(&request.library_path);
    let byte_len = path_wide.len() * size_of::<u16>();
    let remote = unsafe {
        VirtualAllocEx(
            spawned.process,
            null(),
            byte_len,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if remote.is_null() {
        let code = unsafe { GetLastError() };
        bail!("VirtualAllocEx failed: Win32 error {code}");
    }

    let cleanup = |remote: *mut c_void| unsafe {
        VirtualFreeEx(spawned.process, remote, 0, MEM_RELEASE);
    };

    let mut written = 0usize;
    let write_ok = unsafe {
        WriteProcessMemory(
            spawned.process,
            remote,
            path_wide.as_ptr() as *const c_void,
            byte_len,
            &mut written,
        )
    };
    if write_ok == 0 || written != byte_len {
        let code = unsafe { GetLastError() };
        cleanup(remote);
        bail!("WriteProcessMemory failed: Win32 error {code}");
    }

    let kernel32_name = to_wide("kernel32.dll");
    let kernel32 = unsafe { GetModuleHandleW(kernel32_name.as_ptr()) };
    if kernel32.is_null() {
        let code = unsafe { GetLastError() };
        cleanup(remote);
        bail!("GetModuleHandleW(kernel32.dll) failed: Win32 error {code}");
    }
    let load_library = unsafe { GetProcAddress(kernel32, b"LoadLibraryW\0".as_ptr()) };
    let Some(load_library) = load_library else {
        cleanup(remote);
        bail!("GetProcAddress(LoadLibraryW) failed");
    };

    let start_routine: unsafe extern "system" fn(*mut c_void) -> u32 =
        unsafe { std::mem::transmute(load_library) };
    let thread = unsafe {
        CreateRemoteThread(
            spawned.process,
            null(),
            0,
            Some(start_routine),
            remote,
            0,
            null_mut(),
        )
    };
    if thread.is_null() {
        let code = unsafe { GetLastError() };
        cleanup(remote);
        bail!("CreateRemoteThread failed: Win32 error {code}");
    }

    let wait = unsafe { WaitForSingleObject(thread, WAIT_TIMEOUT_MS) };
    let mut exit_code = 0u32;
    let exit_ok = unsafe { GetExitCodeThread(thread, &mut exit_code) };
    unsafe {
        CloseHandle(thread);
    }
    cleanup(remote);

    if wait == WAIT_TIMEOUT {
        bail!("LoadLibraryW timed out in target process");
    }
    if wait != WAIT_OBJECT_0 {
        let code = unsafe { GetLastError() };
        bail!("WaitForSingleObject failed: Win32 error {code}");
    }
    if exit_ok == 0 {
        let code = unsafe { GetLastError() };
        bail!("GetExitCodeThread failed: Win32 error {code}");
    }
    if exit_code == 0 {
        bail!("LoadLibraryW failed in target process (returned null)");
    }

    log_line(&format!(
        "Loaded {} into pid {} as {:#x}",
        request.library_name, spawned.process_id, exit_code
    ));
    Ok(())
}

fn handle_resume_main_thread(pipe: &mut File, session: &Session) -> Result<()> {
    let Some(spawned) = &session.process else {
        return write_response_json(
            pipe,
            CMD_RESUME_MAIN_THREAD,
            &BaseResult::failed("Process was not started"),
        );
    };

    let previous = unsafe { ResumeThread(spawned.thread) };
    if previous == u32::MAX {
        let code = unsafe { GetLastError() };
        let message = format!("ResumeThread failed: Win32 error {code}");
        log_line(&message);
        return write_response_json(pipe, CMD_RESUME_MAIN_THREAD, &BaseResult::failed(message));
    }
    write_response_json(pipe, CMD_RESUME_MAIN_THREAD, &BaseResult::ok())
}

fn run_session(pipe: &mut File) -> Result<()> {
    let mut session = Session::default();
    loop {
        let Some(header) = read_header(pipe)? else {
            break;
        };
        if header.version != PROTOCOL_VERSION {
            bail!("unsupported protocol version: {}", header.version);
        }

        match header.packet_type {
            TYPE_REQUEST => match header.command {
                CMD_CREATE => handle_create(pipe, &mut session, &header)?,
                CMD_START_PROCESS => handle_start_process(pipe, &mut session)?,
                CMD_LOAD_LIBRARY => handle_load_library(pipe, &mut session, &header)?,
                CMD_RESUME_MAIN_THREAD => handle_resume_main_thread(pipe, &session)?,
                other => bail!("unknown command: {other}"),
            },
            TYPE_SESSION_TERMINATION => break,
            other => bail!("unexpected packet type: {other}"),
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let mut pipe = create_pipe_server()?;
    let result = run_session(&mut pipe);
    unsafe {
        DisconnectNamedPipe(pipe.as_raw_handle() as HANDLE);
    }
    // File closes the pipe handle when dropped.
    drop(pipe);
    result
}

fn main() {
    if let Err(error) = run() {
        let message = format!(
            "[{}] CitlaliHelper error: {error:#}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        );
        log_line(&message);
    }
}
