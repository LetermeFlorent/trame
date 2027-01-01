use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

use super::PtySize;
use crate::log_error;

const SEPARATOR: &str = "--";

pub(super) struct Keeping {
    pub program: PathBuf,
    pub folder: PathBuf,
    pub since: Instant,
}

static KEEPING: OnceLock<Keeping> = OnceLock::new();

pub(super) fn enable(program: PathBuf, folder: PathBuf) {
    if !program.is_file() {
        return;
    }
    if let Err(error) = crate::files::private_folder(&folder) {
        log_error!("the live session folder could not be made: {error}");
        return;
    }
    let _ = KEEPING.set(Keeping {
        program,
        folder,
        since: Instant::now(),
    });
}

pub(super) fn keeping() -> Option<&'static Keeping> {
    KEEPING.get()
}

pub(super) struct Order {
    pub address: PathBuf,
    pub size: PtySize,
    pub program: OsString,
    pub args: Vec<OsString>,
}

impl Order {
    pub fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Self> {
        let address = PathBuf::from(args.next()?);
        let rows = args.next()?.to_str()?.parse().ok()?;
        let cols = args.next()?.to_str()?.parse().ok()?;
        if args.next()? != SEPARATOR {
            return None;
        }
        Some(Self {
            address,
            size: PtySize::new(rows, cols),
            program: args.next()?,
            args: args.collect(),
        })
    }

    pub fn into_args(self) -> Vec<OsString> {
        let mut args = vec![
            self.address.into_os_string(),
            self.size.rows.to_string().into(),
            self.size.cols.to_string().into(),
            SEPARATOR.into(),
            self.program,
        ];
        args.extend(self.args);
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_survives_its_own_arguments() {
        let order = Order {
            address: "/run/x.sock".into(),
            size: PtySize::new(30, 120),
            program: "/bin/bash".into(),
            args: vec!["-l".into(), "--".into()],
        };
        let parsed = Order::parse(order.into_args().into_iter()).expect("parsed");
        assert_eq!(parsed.address, PathBuf::from("/run/x.sock"));
        assert_eq!(parsed.size, PtySize::new(30, 120));
        assert_eq!(parsed.program, "/bin/bash");
        assert_eq!(parsed.args, vec!["-l", "--"]);
    }
}
