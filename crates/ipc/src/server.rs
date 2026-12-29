use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

use crate::protocol::{IpcCommand, IpcResponse};

#[derive(Debug, Error)]
pub enum IpcServerError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct LocalIpcServer {
    pub addr: SocketAddr,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl LocalIpcServer {
    pub fn bind_and_spawn<F>(endpoint_file: &Path, handler: F) -> Result<Self, IpcServerError>
    where
        F: Fn(IpcCommand) -> IpcResponse + Send + Sync + 'static,
    {
        if let Some(parent) = endpoint_file.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let listener = TcpListener::bind("127.0.0.1:0")?;

        let addr = listener.local_addr()?;
        std::fs::write(endpoint_file, addr.to_string())?;

        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handler = Arc::new(handler);

        let handle = std::thread::Builder::new()
            .name("velor-ipc-server".to_owned())
            .spawn(move || {
                while !stop_flag.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            if stop_flag.load(Ordering::Acquire) {
                                break;
                            }
                            let timeout = Some(std::time::Duration::from_millis(750));
                            if stream.set_nonblocking(false).is_err()
                                || stream.set_read_timeout(timeout).is_err()
                                || stream.set_write_timeout(timeout).is_err()
                            {
                                continue;
                            }
                            let mut line = String::new();
                            let mut reader = BufReader::new((&stream).take(65536));
                            if reader.read_line(&mut line).is_ok() && line.ends_with('\n') {
                                let resp = match serde_json::from_str::<IpcCommand>(line.trim()) {
                                    Ok(cmd) => handler(cmd),
                                    Err(err) => IpcResponse::Error(err.to_string()),
                                };
                                if let Ok(mut encoded) = serde_json::to_string(&resp) {
                                    encoded.push('\n');
                                    let _ = stream.write_all(encoded.as_bytes());
                                    let _ = stream.flush();
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            })?;

        Ok(Self {
            addr,
            stop,
            handle: Some(handle),
        })
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            // Wake accept even if the worker was between the stop check and accept.
            let wake = std::net::TcpStream::connect_timeout(
                &self.addr,
                std::time::Duration::from_millis(250),
            );
            if wake.is_ok() || h.is_finished() {
                let _ = h.join();
            }
        }
    }
}

impl Drop for LocalIpcServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shutdown_wakes_accept_without_dispatching_a_command() {
        let path =
            std::env::temp_dir().join(format!("velor-idle-test-{}.endpoint", std::process::id()));
        let mut server =
            LocalIpcServer::bind_and_spawn(&path, |_| panic!("unexpected request")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let addr = server.addr;
        server.shutdown();
        server.shutdown();
        assert!(
            std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(100))
                .is_err()
        );
        let _ = std::fs::remove_file(path);
    }
}
