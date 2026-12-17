use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;
use thiserror::Error;

use crate::protocol::{IpcCommand, IpcResponse};

#[derive(Debug, Error)]
pub enum IpcClientError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid endpoint address")]
    InvalidEndpoint,
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn send_command_via_file(
    endpoint_file: &Path,
    cmd: &IpcCommand,
) -> Result<IpcResponse, IpcClientError> {
    let raw = std::fs::read_to_string(endpoint_file)?;
    let addr: SocketAddr = raw
        .trim()
        .parse()
        .map_err(|_| IpcClientError::InvalidEndpoint)?;
    send_command(addr, cmd)
}

pub fn send_command(addr: SocketAddr, cmd: &IpcCommand) -> Result<IpcResponse, IpcClientError> {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(400))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut payload = serde_json::to_string(cmd)?;
    payload.push('\n');
    stream.write_all(payload.as_bytes())?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(serde_json::from_str(line.trim())?)
}
