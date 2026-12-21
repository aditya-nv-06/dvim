use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal as RatatuiTerminal;
use std::fs::{File, OpenOptions};
use std::io;
use std::process::Command;

pub(crate) struct Terminal {
    saved_settings: String,
    pub(crate) io: File,
    pub(crate) ui: RatatuiTerminal<CrosstermBackend<File>>,
}

impl Terminal {
    pub(crate) fn enter() -> io::Result<Self> {
        let mut tty = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/tty")
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::NotConnected,
                    "Dvim needs a controlling terminal; launch it from an interactive terminal",
                )
            })?;
        let output = Command::new("stty")
            .arg("-g")
            .stdin(tty.try_clone()?)
            .output()?;
        let saved_settings = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if !output.status.success() || saved_settings.is_empty() {
            return Err(io::Error::other(
                "could not read terminal settings from /dev/tty",
            ));
        }
        let status = Command::new("stty")
            .args(["raw", "-echo", "min", "0", "time", "1"])
            .stdin(tty.try_clone()?)
            .status()?;
        if !status.success() {
            return Err(io::Error::other("could not enable terminal raw mode"));
        }
        execute!(tty, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(tty.try_clone()?);
        let mut ui = RatatuiTerminal::new(backend)?;
        ui.clear()?;
        Ok(Self {
            saved_settings,
            io: tty,
            ui,
        })
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.ui.show_cursor();
        let _ = execute!(self.io, LeaveAlternateScreen);
        if let Ok(tty) = self.io.try_clone() {
            let _ = Command::new("stty")
                .arg(&self.saved_settings)
                .stdin(tty)
                .status();
        }
    }
}
