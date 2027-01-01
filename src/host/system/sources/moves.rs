use std::fs::File;
use std::path::Path;

#[derive(Default)]
pub struct Moves {
    mounts: Option<File>,
    blocks: usize,
}

impl Moves {
    pub fn mounted(&mut self, root: &Path) -> bool {
        let before = self.mounts.is_some();
        if !before {
            self.mounts = File::open(root.join("proc/self/mountinfo")).ok();
        }
        let moved = self.mounts.as_ref().is_some_and(changed);
        before && moved
    }

    pub fn plugged(&mut self, blocks: usize) -> bool {
        std::mem::replace(&mut self.blocks, blocks) != blocks
    }
}

#[cfg(target_os = "linux")]
fn changed(mounts: &File) -> bool {
    use std::os::fd::AsRawFd;

    let mut wait = libc::pollfd {
        fd: mounts.as_raw_fd(),
        events: libc::POLLPRI,
        revents: 0,
    };
    let count = unsafe { libc::poll(&mut wait, 1, 0) };
    count > 0 && wait.revents & libc::POLLPRI != 0
}

#[cfg(not(target_os = "linux"))]
fn changed(_: &File) -> bool {
    false
}
