use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

const PIPE_NAME: &str = r"\\.\pipe\CitlaliToolbox.PrivateLauncher";

struct Header {
    packet_type: u8,
    command: u8,
    content_type: u8,
    content_length: i32,
    checksum: u64,
}

fn write_packet(pipe: &mut File, packet_type: u8, command: u8, content_type: u8, content: &[u8]) {
    let mut header = [0u8; 16];
    header[0] = 1;
    header[1] = packet_type;
    header[2] = command;
    header[3] = content_type;
    header[4..8].copy_from_slice(&(content.len() as i32).to_le_bytes());
    header[8..16].copy_from_slice(&xxhash_rust::xxh64::xxh64(content, 0).to_le_bytes());
    pipe.write_all(&header).unwrap();
    if !content.is_empty() {
        pipe.write_all(content).unwrap();
    }
    pipe.flush().unwrap();
}

fn write_json(pipe: &mut File, command: u8, value: &serde_json::Value) {
    let content = serde_json::to_vec(value).unwrap();
    write_packet(pipe, 1, command, 1, &content);
}

fn read_packet(pipe: &mut File) -> (Header, Vec<u8>) {
    let mut header_bytes = [0u8; 16];
    pipe.read_exact(&mut header_bytes).unwrap();
    let header = Header {
        packet_type: header_bytes[1],
        command: header_bytes[2],
        content_type: header_bytes[3],
        content_length: i32::from_le_bytes(header_bytes[4..8].try_into().unwrap()),
        checksum: u64::from_le_bytes(header_bytes[8..16].try_into().unwrap()),
    };
    let mut content = vec![0u8; header.content_length.max(0) as usize];
    if !content.is_empty() {
        pipe.read_exact(&mut content).unwrap();
        assert_eq!(xxhash_rust::xxh64::xxh64(&content, 0), header.checksum);
    }
    (header, content)
}

#[test]
fn helper_creates_injects_and_resumes_process() {
    let helper = env!("CARGO_BIN_EXE_CitlaliHelper");
    let mut child = Command::new(helper).spawn().expect("spawn helper");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut pipe = loop {
        match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
            Ok(file) => break file,
            Err(error) if Instant::now() < deadline => {
                let _ = error;
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => panic!("connect helper pipe failed: {error}"),
        }
    };

    write_json(
        &mut pipe,
        1,
        &json!({
            "ApplicationName": r"C:\Windows\System32\cmd.exe",
            "CommandLine": "/c exit 0",
            "CreationFlags": 4,
            "CurrentDirectory": r"C:\Windows\System32"
        }),
    );
    let (header, _) = read_packet(&mut pipe);
    assert_eq!(header.packet_type, 2);
    assert_eq!(header.command, 1);
    assert_eq!(header.content_length, 0);

    write_packet(&mut pipe, 1, 2, 0, &[]);
    let (header, content) = read_packet(&mut pipe);
    assert_eq!(header.packet_type, 2);
    assert_eq!(header.command, 2);
    assert_eq!(header.content_type, 1);
    let started: serde_json::Value = serde_json::from_slice(&content).unwrap();
    assert_eq!(started["Succeeded"], true);
    assert!(started["ProcessId"].as_u64().unwrap() > 0);

    write_json(
        &mut pipe,
        3,
        &json!({
            "LibraryName": "VersionDll",
            "LibraryPath": r"C:\Windows\System32\version.dll"
        }),
    );
    let (header, content) = read_packet(&mut pipe);
    assert_eq!(header.packet_type, 2);
    assert_eq!(header.command, 3);
    let loaded: serde_json::Value = serde_json::from_slice(&content).unwrap();
    assert_eq!(loaded["Succeeded"], true, "LoadLibrary result: {loaded}");

    write_packet(&mut pipe, 1, 4, 0, &[]);
    let (header, content) = read_packet(&mut pipe);
    assert_eq!(header.packet_type, 2);
    assert_eq!(header.command, 4);
    let resumed: serde_json::Value = serde_json::from_slice(&content).unwrap();
    assert_eq!(resumed["Succeeded"], true);

    write_packet(&mut pipe, 3, 0, 0, &[]);
    drop(pipe);

    let status = child.wait().expect("wait helper");
    assert!(status.success(), "helper status: {status}");
}
