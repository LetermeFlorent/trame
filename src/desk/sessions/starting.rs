use std::io;
use std::path::Path;

use super::Sessions;
use crate::session::{Session, SessionId, SessionOptions};
use crate::term::ReportedColors;

pub struct ShellStart<'a> {
    pub cwd: Option<&'a Path>,
    pub size: (usize, usize),
    pub colors: ReportedColors,
    pub transcript: &'a [u8],
}

impl Sessions {
    pub fn spawn(&mut self, id: SessionId, start: &ShellStart) -> io::Result<()> {
        let cwd = start.cwd.filter(|path| path.is_dir());
        let options = SessionOptions {
            shell: &self.shell,
            cwd,
            rows: start.size.0,
            cols: start.size.1,
            history: self.history,
            colors: start.colors,
            transcript: start.transcript,
        };
        let session = Session::spawn(id, &options, self.notify.clone())?;
        self.remotes.remove(&id);
        self.prepare(&session);
        self.map.insert(id, session);
        if let Some(path) = cwd {
            self.origins.insert(id, path.to_path_buf());
        }
        Ok(())
    }

    pub fn attach(&mut self, id: SessionId, name: &str, start: &ShellStart) -> io::Result<()> {
        let options = SessionOptions {
            shell: &self.shell,
            cwd: None,
            rows: start.size.0,
            cols: start.size.1,
            history: self.history,
            colors: start.colors,
            transcript: start.transcript,
        };
        let session = Session::attach(id, name, &options, self.notify.clone())?;
        self.remotes.remove(&id);
        self.prepare(&session);
        self.map.insert(id, session);
        Ok(())
    }
}
