use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum IpcCommand {
    ToggleLauncher,
    CloseOverlays,
    OpenOverview,
    ToggleControlCenter,
    ToggleOverview,
    VolumeDelta(i32),
    MuteToggle,
    BrightnessDelta(i32),
    ReloadTheme,
    ReloadConfig,
    Quit,
    ToggleNightLight,
    SetNightLight(bool),
}

pub fn socket_path() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    runtime.join("penguimde-shell.sock")
}

/// Encodes an [`IpcCommand`] into a compact 1- or 5-byte binary frame on the stack.
#[inline]
pub fn encode_command<'a>(cmd: &IpcCommand, buf: &'a mut [u8; 5]) -> &'a [u8] {
    match *cmd {
        IpcCommand::ToggleLauncher => {
            buf[0] = 0;
            &buf[..1]
        }
        IpcCommand::CloseOverlays => {
            buf[0] = 1;
            &buf[..1]
        }
        IpcCommand::OpenOverview => {
            buf[0] = 2;
            &buf[..1]
        }
        IpcCommand::ToggleControlCenter => {
            buf[0] = 3;
            &buf[..1]
        }
        IpcCommand::ToggleOverview => {
            buf[0] = 4;
            &buf[..1]
        }
        IpcCommand::VolumeDelta(d) => {
            buf[0] = 5;
            buf[1..5].copy_from_slice(&d.to_le_bytes());
            &buf[..5]
        }
        IpcCommand::MuteToggle => {
            buf[0] = 6;
            &buf[..1]
        }
        IpcCommand::BrightnessDelta(d) => {
            buf[0] = 7;
            buf[1..5].copy_from_slice(&d.to_le_bytes());
            &buf[..5]
        }
        IpcCommand::ReloadTheme => {
            buf[0] = 8;
            &buf[..1]
        }
        IpcCommand::ReloadConfig => {
            buf[0] = 9;
            &buf[..1]
        }
        IpcCommand::Quit => {
            buf[0] = 10;
            &buf[..1]
        }
        IpcCommand::ToggleNightLight => {
            buf[0] = 11;
            &buf[..1]
        }
        IpcCommand::SetNightLight(enabled) => {
            buf[0] = 12;
            buf[1] = if enabled { 1 } else { 0 };
            &buf[..2]
        }
    }
}

/// Decodes a binary IPC frame produced by [`encode_command`].
#[inline]
pub fn decode_command_bytes(bytes: &[u8]) -> Option<IpcCommand> {
    let &tag = bytes.first()?;
    match tag {
        0 if bytes.len() == 1 => Some(IpcCommand::ToggleLauncher),
        1 if bytes.len() == 1 => Some(IpcCommand::CloseOverlays),
        2 if bytes.len() == 1 => Some(IpcCommand::OpenOverview),
        3 if bytes.len() == 1 => Some(IpcCommand::ToggleControlCenter),
        4 if bytes.len() == 1 => Some(IpcCommand::ToggleOverview),
        5 if bytes.len() == 5 => {
            let val = i32::from_le_bytes(bytes[1..5].try_into().ok()?);
            Some(IpcCommand::VolumeDelta(val))
        }
        6 if bytes.len() == 1 => Some(IpcCommand::MuteToggle),
        7 if bytes.len() == 5 => {
            let val = i32::from_le_bytes(bytes[1..5].try_into().ok()?);
            Some(IpcCommand::BrightnessDelta(val))
        }
        8 if bytes.len() == 1 => Some(IpcCommand::ReloadTheme),
        9 if bytes.len() == 1 => Some(IpcCommand::ReloadConfig),
        10 if bytes.len() == 1 => Some(IpcCommand::Quit),
        11 if bytes.len() == 1 => Some(IpcCommand::ToggleNightLight),
        12 if bytes.len() == 2 => Some(IpcCommand::SetNightLight(bytes[1] != 0)),
        _ => None,
    }
}

pub fn send_command(cmd: &IpcCommand) -> Result<bool, String> {
    let path = socket_path();
    let Ok(mut stream) = UnixStream::connect(&path) else {
        return Ok(false);
    };
    let mut stack_buf = [0u8; 5];
    let frame = encode_command(cmd, &mut stack_buf);
    stream.write_all(frame).map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn decode_command(mut stream: UnixStream) -> Option<IpcCommand> {
    let mut stack_buf = [0u8; 16];
    let mut len = 0usize;
    loop {
        match stream.read(&mut stack_buf[len..]) {
            Ok(0) => return decode_command_bytes(&stack_buf[..len]),
            Ok(n) => {
                len += n;
                if len == stack_buf.len() {
                    return None;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
}
