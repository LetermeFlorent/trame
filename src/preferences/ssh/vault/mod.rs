#[cfg(all(unix, not(target_vendor = "apple")))]
mod secret_service;
#[cfg(all(test, unix, not(target_vendor = "apple")))]
mod tests;
#[cfg(windows)]
mod windows;

use std::io;

use super::SshHost;
use crate::log_error;

const SSH_PREFIX: &str = "trame/ssh/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vault {
    prefix: &'static str,
}

pub const SSH: Vault = Vault { prefix: SSH_PREFIX };

impl Vault {
    pub const fn with_prefix(prefix: &'static str) -> Self {
        Self { prefix }
    }

    pub fn key(self, host: &SshHost) -> String {
        format!("{}{}", self.prefix, host.label())
    }

    pub fn store(self, host: &SshHost, secret: &str) -> io::Result<()> {
        backend::store(&self.key(host), &host.target, secret)
    }

    pub fn load(self, host: &SshHost) -> Option<String> {
        backend::load(&self.key(host))
    }

    pub fn forget(self, host: &SshHost) {
        let key = self.key(host);
        if let Err(error) = backend::forget(&key) {
            log_error!("the password of {key} could not be removed: {error}");
        }
    }
}

#[cfg(windows)]
use windows as backend;

#[cfg(all(unix, not(target_vendor = "apple")))]
use secret_service as backend;

#[cfg(not(any(windows, all(unix, not(target_vendor = "apple")))))]
mod backend {
    use std::io;

    pub(super) fn store(_key: &str, _user: &str, _secret: &str) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "no credential store on this system",
        ))
    }

    pub(super) fn load(_key: &str) -> Option<String> {
        None
    }

    pub(super) fn forget(_key: &str) -> io::Result<()> {
        Ok(())
    }
}
