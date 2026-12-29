use std::io::{Read, Write};

use axum::extract::ws::{Message, WebSocket};
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use serde::Deserialize;
use tokio::sync::mpsc;
use tracing::debug;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum TerminalClientFrame {
    Input { data: String },
    Resize { cols: u16, rows: u16 },
}

/// Bridges a real Linux PTY (`portable-pty`) asynchronously to an Axum WebSocket.
pub async fn handle_terminal_socket(mut socket: WebSocket) {
    let pty_system = native_pty_system();
    let pair = match pty_system.openpty(PtySize {
        rows: 28,
        cols: 100,
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(pair) => pair,
        Err(err) => {
            let _ = socket
                .send(Message::Text(format!("\r\n[vPanel PTY Error] {err}\r\n").into()))
                .await;
            return;
        }
    };

    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "/bin/sh".to_string());

    let mut cmd = CommandBuilder::new(&shell);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    if let Ok(home) = std::env::var("HOME") {
        cmd.cwd(home);
    }

    let mut child = match pair.slave.spawn_command(cmd) {
        Ok(child) => child,
        Err(err) => {
            let _ = socket
                .send(Message::Text(
                    format!("\r\n[vPanel PTY Error] Failed to spawn {shell}: {err}\r\n").into(),
                ))
                .await;
            return;
        }
    };

    // Drop slave handle in parent so EOF propagates cleanly when child exits
    drop(pair.slave);

    let mut reader = match pair.master.try_clone_reader() {
        Ok(r) => r,
        Err(err) => {
            let _ = socket
                .send(Message::Text(format!("\r\n[vPanel PTY Error] {err}\r\n").into()))
                .await;
            let _ = child.kill();
            return;
        }
    };
    let mut writer = match pair.master.take_writer() {
        Ok(w) => w,
        Err(err) => {
            let _ = socket
                .send(Message::Text(format!("\r\n[vPanel PTY Error] {err}\r\n").into()))
                .await;
            let _ = child.kill();
            return;
        }
    };

    let (out_tx, mut out_rx) = mpsc::channel::<String>(128);

    // Blocking PTY stdout reader thread
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let text = String::from_utf8_lossy(&buf[..n]).into_owned();
                    if out_tx.blocking_send(text).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    // Main WebSocket <-> PTY event loop
    loop {
        tokio::select! {
            chunk = out_rx.recv() => {
                match chunk {
                    Some(text) => {
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    None => {
                        let _ = socket.send(Message::Text("\r\n[session exited]\r\n".into())).await;
                        break;
                    }
                }
            }
            ws_msg = socket.recv() => {
                match ws_msg {
                    Some(Ok(Message::Text(text))) => {
                        let s = text.as_str();
                        if let Ok(frame) = serde_json::from_str::<TerminalClientFrame>(s) {
                            match frame {
                                TerminalClientFrame::Input { data } => {
                                    if writer.write_all(data.as_bytes()).is_err() || writer.flush().is_err() {
                                        break;
                                    }
                                }
                                TerminalClientFrame::Resize { cols, rows } => {
                                    let _ = pair.master.resize(PtySize {
                                        rows: rows.clamp(5, 300),
                                        cols: cols.clamp(20, 500),
                                        pixel_width: 0,
                                        pixel_height: 0,
                                    });
                                }
                            }
                        } else if writer.write_all(s.as_bytes()).is_err() || writer.flush().is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Binary(bin))) => {
                        if writer.write_all(&bin).is_err() || writer.flush().is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(p))) => {
                        if socket.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    let _ = child.kill();
    debug!("PTY terminal websocket closed and child terminated");
}
