use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use super::super::attach_controlling_terminal;
use super::super::open::open_pty;
use super::wire;
use crate::session::pty::PtySize;

const BACKLOG: usize = 4 << 20;
const READ_BUFFER: usize = 64 * 1024;
const SEND_WAIT: Duration = Duration::from_secs(10);
const SEPARATOR: &str = "--";

pub struct Order {
    pub socket: PathBuf,
    pub size: PtySize,
    pub program: OsString,
    pub args: Vec<OsString>,
}

impl Order {
    pub fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Self> {
        let socket = PathBuf::from(args.next()?);
        let rows = args.next()?.to_str()?.parse().ok()?;
        let cols = args.next()?.to_str()?.parse().ok()?;
        if args.next()? != SEPARATOR {
            return None;
        }
        Some(Self {
            socket,
            size: PtySize::new(rows, cols),
            program: args.next()?,
            args: args.collect(),
        })
    }

    pub fn into_args(self) -> Vec<OsString> {
        let mut args = vec![
            self.socket.into_os_string(),
            self.size.rows.to_string().into(),
            self.size.cols.to_string().into(),
            SEPARATOR.into(),
            self.program,
        ];
        args.extend(self.args);
        args
    }
}

pub fn run(args: impl Iterator<Item = OsString>) -> i32 {
    let Some(order) = Order::parse(args) else {
        return 2;
    };
    let first = unsafe { UnixStream::from_raw_fd(libc::STDIN_FILENO) };
    match serve(order, first) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

pub fn serve(order: Order, first: UnixStream) -> io::Result<()> {
    let _ = fs::remove_file(&order.socket);
    let listener = UnixListener::bind(&order.socket)?;
    let socket = Socket(order.socket);
    let (master, slave) = open_pty(order.size)?;
    let mut command = Command::new(&order.program);
    command
        .args(&order.args)
        .stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave));
    unsafe { command.pre_exec(attach_controlling_terminal) };
    let mut child = command.spawn()?;
    drop(command);
    let pid = child.id();
    let (ended, ending) = UnixStream::pair()?;
    thread::Builder::new()
        .name("trame-keep-wait".into())
        .spawn(move || {
            let code = child.wait().ok().and_then(|status| status.code());
            let _ = wire::send_exit(&ending, code);
        })?;
    let mut keeper = Keeper {
        listener,
        master: File::from(master),
        pid,
        client: None,
        backlog: VecDeque::new(),
        draining: true,
    };
    keeper.greet(first);
    if keeper.watch(&ended)? {
        drop(socket);
        drop(keeper);
        wire::read_exit(&ended);
    }
    Ok(())
}

struct Socket(PathBuf);

impl Drop for Socket {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct Keeper {
    listener: UnixListener,
    master: File,
    pid: u32,
    client: Option<UnixStream>,
    backlog: VecDeque<u8>,
    draining: bool,
}

impl Keeper {
    fn greet(&mut self, stream: UnixStream) {
        let backlog: Vec<u8> = self.backlog.drain(..).collect();
        let _ = stream.set_write_timeout(Some(SEND_WAIT));
        if wire::send_hello(&stream, self.pid, self.master.as_raw_fd(), &backlog).is_ok() {
            let _ = stream.set_write_timeout(None);
            self.client = Some(stream);
        }
    }

    fn watch(&mut self, ended: &UnixStream) -> io::Result<bool> {
        let mut buffer = vec![0; READ_BUFFER];
        loop {
            let client = self.client.as_ref().map(AsRawFd::as_raw_fd);
            let master = (client.is_none() && self.draining).then(|| self.master.as_raw_fd());
            let mut fds = vec![
                watched(self.listener.as_raw_fd()),
                watched(ended.as_raw_fd()),
            ];
            fds.extend(client.map(watched));
            fds.extend(master.map(watched));
            wait(&mut fds)?;
            if fds[1].revents != 0 {
                let code = wire::read_exit(ended);
                if let Some(client) = &self.client {
                    let _ = wire::send_exit(client, code);
                }
                return Ok(false);
            }
            if client.is_some() && fds[2].revents != 0 && self.heard() {
                unsafe { libc::kill(self.pid as libc::pid_t, libc::SIGHUP) };
                return Ok(true);
            }
            if master.is_some() && fds[fds.len() - 1].revents != 0 {
                self.drain(&mut buffer);
            }
            if fds[0].revents != 0 {
                self.accept();
            }
        }
    }

    fn heard(&mut self) -> bool {
        let mut byte = [0];
        let read = self
            .client
            .as_ref()
            .map(|mut client| client.read(&mut byte));
        match read {
            Some(Ok(1)) => byte[0] == wire::CLOSE,
            Some(Err(error)) if error.kind() == ErrorKind::Interrupted => false,
            _ => {
                self.client = None;
                false
            }
        }
    }

    fn drain(&mut self, buffer: &mut [u8]) {
        match (&self.master).read(buffer) {
            Ok(0) => self.draining = false,
            Ok(count) => {
                self.backlog.extend(&buffer[..count]);
                let extra = self.backlog.len().saturating_sub(BACKLOG);
                self.backlog.drain(..extra);
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => self.draining = false,
        }
    }

    fn accept(&mut self) {
        let Ok((stream, _)) = self.listener.accept() else {
            return;
        };
        if self.client.is_some() {
            wire::send_busy(&stream);
            return;
        }
        self.greet(stream);
    }
}

fn watched(fd: RawFd) -> libc::pollfd {
    libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    }
}

fn wait(fds: &mut [libc::pollfd]) -> io::Result<()> {
    loop {
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) } >= 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if error.kind() != ErrorKind::Interrupted {
            return Err(error);
        }
    }
}
