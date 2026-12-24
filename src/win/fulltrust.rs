//! 复用原版 `Snap.Hutao.Remastered.FullTrust.exe` 的命名管道协议。
//!
//! 协议：16 字节头 `[version, type, command, content_type, content_length(i32 LE), checksum(u64 LE)]`，
//! `checksum = xxh64(content, 0)`，正文为 UTF-8 JSON（PascalCase 字段名）。

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use xxhash_rust::xxh64::xxh64;

pub const PIPE_NAME: &str = r"\\.\pipe\Snap.Hutao.Remastered.PrivateFullTrustNamedPipe";
const PROTOCOL_VERSION: u8 = 1;

const TYPE_REQUEST: u8 = 1;
const TYPE_RESPONSE: u8 = 2;
const TYPE_SESSION_TERMINATION: u8 = 3;

const CMD_CREATE: u8 = 1;
const CMD_START_PROCESS: u8 = 2;
const CMD_LOAD_LIBRARY: u8 = 3;
const CMD_RESUME_MAIN_THREAD: u8 = 4;

const CONTENT_JSON: u8 = 1;

#[derive(Debug, Clone, Copy)]
struct Header {
    version: u8,
    packet_type: u8,
    command: u8,
    content_type: u8,
    content_length: i32,
    checksum: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct CreateRequest {
    application_name: String,
    command_line: String,
    creation_flags: u32,
    current_directory: String,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct LoadLibraryRequest {
    library_name: String,
    library_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    function_name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct BaseResult {
    succeeded: bool,
    error_message: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct StartProcessResult {
    succeeded: bool,
    error_message: Option<String>,
    process_id: u32,
}

pub struct FullTrustClient {
    pipe: File,
}

impl FullTrustClient {
    /// 连接 FullTrust 命名管道；最多等待 `timeout`。
    pub fn connect(timeout: Duration) -> Result<Self> {
        let deadline = Instant::now() + timeout;
        loop {
            match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
                Ok(pipe) => return Ok(Self { pipe }),
                Err(error) => {
                    if Instant::now() >= deadline {
                        return Err(anyhow!(
                            "启动增强功能超时，请确认程序已以管理员身份运行后重试（{error}）"
                        ));
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
            // 延迟一点，避免管道尚未创建时空转
        }
    }

    pub fn create(&mut self, application: &str, command_line: &str, current_dir: &str) -> Result<()> {
        let request = CreateRequest {
            application_name: application.to_owned(),
            command_line: command_line.to_owned(),
            // PROCESS_CREATION_FLAGS.CREATE_SUSPENDED
            creation_flags: 4,
            current_directory: current_dir.to_owned(),
        };
        self.send_json(CMD_CREATE, &request)?;
        let header = self.read_header()?;
        if header.packet_type != TYPE_RESPONSE || header.command != CMD_CREATE {
            bail!("准备游戏进程失败，请重试");
        }
        let _ = self.read_content(&header)?;
        Ok(())
    }

    pub fn start_process(&mut self) -> Result<u32> {
        self.send_empty(CMD_START_PROCESS)?;
        let header = self.read_header()?;
        if header.packet_type != TYPE_RESPONSE || header.command != CMD_START_PROCESS {
            bail!("启动游戏进程失败，请重试");
        }
        let result: StartProcessResult = self.read_json(&header)?;
        if !result.succeeded {
            bail!(
                "启动游戏失败: {}",
                result.error_message.unwrap_or_default()
            );
        }
        Ok(result.process_id)
    }

    pub fn load_library(&mut self, name: &str, path: &str) -> Result<()> {
        let request = LoadLibraryRequest {
            library_name: name.to_owned(),
            library_path: path.to_owned(),
            function_name: None,
        };
        self.send_json(CMD_LOAD_LIBRARY, &request)?;
        let header = self.read_header()?;
        if header.packet_type != TYPE_RESPONSE || header.command != CMD_LOAD_LIBRARY {
            bail!("启用增强功能失败，请重试");
        }
        let result: BaseResult = self.read_json(&header)?;
        if !result.succeeded {
            bail!(
                "启用增强功能失败: {}",
                result.error_message.unwrap_or_default()
            );
        }
        Ok(())
    }

    pub fn resume_main_thread(&mut self) -> Result<()> {
        self.send_empty(CMD_RESUME_MAIN_THREAD)?;
        let header = self.read_header()?;
        if header.packet_type != TYPE_RESPONSE || header.command != CMD_RESUME_MAIN_THREAD {
            bail!("启动游戏失败，请重试");
        }
        let result: BaseResult = self.read_json(&header)?;
        if !result.succeeded {
            bail!(
                "启动游戏失败: {}",
                result.error_message.unwrap_or_default()
            );
        }
        // 通知服务端本次会话结束
        self.write_packet(TYPE_SESSION_TERMINATION, 0, 0, &[])?;
        Ok(())
    }

    fn send_json<T: Serialize>(&mut self, command: u8, payload: &T) -> Result<()> {
        let bytes = serde_json::to_vec(payload)?;
        self.write_packet(TYPE_REQUEST, command, CONTENT_JSON, &bytes)
    }

    fn send_empty(&mut self, command: u8) -> Result<()> {
        self.write_packet(TYPE_REQUEST, command, 0, &[])
    }

    fn write_packet(
        &mut self,
        packet_type: u8,
        command: u8,
        content_type: u8,
        content: &[u8],
    ) -> Result<()> {
        let checksum = xxh64(content, 0);
        let mut header = [0u8; 16];
        header[0] = PROTOCOL_VERSION;
        header[1] = packet_type;
        header[2] = command;
        header[3] = content_type;
        header[4..8].copy_from_slice(&(content.len() as i32).to_le_bytes());
        header[8..16].copy_from_slice(&checksum.to_le_bytes());

        self.pipe
            .write_all(&header)
            .context("与增强组件通信失败")?;
        if !content.is_empty() {
            self.pipe
                .write_all(content)
                .context("与增强组件通信失败")?;
        }
        self.pipe.flush()?;
        Ok(())
    }

    fn read_header(&mut self) -> Result<Header> {
        let mut buffer = [0u8; 16];
        self.pipe
            .read_exact(&mut buffer)
            .context("与增强组件通信失败")?;
        Ok(Header {
            version: buffer[0],
            packet_type: buffer[1],
            command: buffer[2],
            content_type: buffer[3],
            content_length: i32::from_le_bytes(buffer[4..8].try_into().unwrap()),
            checksum: u64::from_le_bytes(buffer[8..16].try_into().unwrap()),
        })
    }

    fn read_content(&mut self, header: &Header) -> Result<Vec<u8>> {
        if header.content_length <= 0 {
            return Ok(Vec::new());
        }
        if header.content_length > 64 * 1024 * 1024 {
            bail!("增强组件返回的数据异常");
        }
        let mut content = vec![0u8; header.content_length as usize];
        self.pipe
            .read_exact(&mut content)
            .context("与增强组件通信失败")?;
        let checksum = xxh64(&content, 0);
        if checksum != header.checksum {
            bail!("增强组件返回的数据校验失败");
        }
        Ok(content)
    }

    fn read_json<T: DeserializeOwned>(&mut self, header: &Header) -> Result<T> {
        let content = self.read_content(header)?;
        if content.is_empty() {
            return Ok(serde_json::from_slice(b"{}")?);
        }
        serde_json::from_slice(&content).context("解析增强组件返回数据失败")
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_wire_shape_matches_csharp() {
        let request = CreateRequest {
            application_name: r"C:\Game\YuanShen.exe".to_owned(),
            command_line: "-screen-fullscreen 1".to_owned(),
            creation_flags: 4,
            current_directory: r"C:\Game".to_owned(),
        };
        let value: serde_json::Value = serde_json::to_value(&request).unwrap();
        assert_eq!(value["ApplicationName"], r"C:\Game\YuanShen.exe");
        assert_eq!(value["CreationFlags"], 4);
        assert!(value.get("application_name").is_none());

        let load = LoadLibraryRequest {
            library_name: "Island".to_owned(),
            library_path: r"C:\x.dll".to_owned(),
            function_name: None,
        };
        let value: serde_json::Value = serde_json::to_value(&load).unwrap();
        assert_eq!(value["LibraryName"], "Island");
        assert!(value.get("FunctionName").is_none());
    }
}
