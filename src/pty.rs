use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::thread;

use anyhow::{Context, Result};
use portable_pty::{Child, MasterPty, PtySize, native_pty_system};
use winit::event_loop::EventLoopProxy;

use crate::shell::Profile;

/// Events the PTY threads send back into the winit loop.
#[derive(Debug, Clone, Copy)]
pub enum UserEvent {
    Wake,
    Exited(u64),
    Exit,
}

pub struct Pty {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
}

impl Pty {
    pub fn spawn(
        tab_id: u64,
        profile: &Profile,
        cols: u16,
        rows: u16,
        cwd: Option<PathBuf>,
        tx: Sender<Vec<u8>>,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<(Self, Box<dyn Write + Send>)> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(2),
                cols: cols.max(2),
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("openpty failed")?;

        let mut cmd = profile.command_builder();
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "ETerminal");
        if let Some(cwd) = cwd.filter(|path| path.is_dir()) {
            cmd.cwd(cwd);
        } else if let Some(home) = dirs::home_dir() {
            cmd.cwd(home);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .with_context(|| format!("failed to spawn {}", profile.program.display()))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .context("failed to clone pty reader")?;
        let writer = pair
            .master
            .take_writer()
            .context("failed to take pty writer")?;

        thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                        let _ = proxy.send_event(UserEvent::Wake);
                    }
                    Err(_) => break,
                }
            }
            let _ = proxy.send_event(UserEvent::Exited(tab_id));
        });

        Ok((
            Self {
                master: pair.master,
                child,
            },
            writer,
        ))
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        self.master
            .resize(PtySize {
                rows: rows.max(2),
                cols: cols.max(2),
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("pty resize failed")
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
