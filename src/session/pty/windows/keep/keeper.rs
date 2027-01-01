use std::convert::Infallible;
use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::process;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_INPUT_HANDLE};
use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};

use super::super::{Seat, start};
use super::door;
use super::drain::Drain;
use super::wire::{Hello, Word};
use crate::session::journal::Journal;
use crate::session::lock;
use crate::session::pty::keeping::Order;
use crate::session::pty::{PtySize, ShellCommand};

const HANDOVER: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_millis(200);
const LAST_READS: Duration = Duration::from_secs(1);
const LAST_WORDS: Duration = Duration::from_secs(4);
const ROOT_VARIABLE: &str = "SystemRoot";

pub fn run(args: impl Iterator<Item = OsString>) -> i32 {
    let door = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    if door.is_null() || door == INVALID_HANDLE_VALUE {
        return 2;
    }
    let Some(order) = Order::parse(args) else {
        return 2;
    };
    unsafe { SetHandleInformation(door, HANDLE_FLAG_INHERIT, 0) };
    match serve(order, unsafe { File::from_raw_handle(door) }) {
        Ok(never) => match never {},
        Err(_) => 1,
    }
}

fn serve(order: Order, door: File) -> io::Result<Infallible> {
    let journal = Journal::create()?;
    let memory = journal.share()?;
    let shell = ShellCommand {
        program: order.program.into(),
        args: order.args,
        env: Vec::new(),
    };
    let started = start(&shell, order.size, &[], None)?;
    if let Some(root) = env::var_os(ROOT_VARIABLE) {
        let _ = env::set_current_dir(root);
    }
    let handles = [
        started.process.handle.as_raw_handle(),
        started.input.as_raw_handle(),
        started.output.as_raw_handle(),
        memory[0].as_raw_handle(),
        memory[1].as_raw_handle(),
    ];
    let hello = Hello {
        keeper: process::id(),
        shell: started.process.id,
        size: order.size,
        handles: handles.map(|handle| handle.expose_provenance() as u64),
    };
    let keeper = Arc::new(Keeper {
        seat: Mutex::new(Some(started.seat)),
        drain: Drain::new(started.output.try_clone()?, journal)?,
    });
    let ending = Arc::clone(&keeper);
    let shell = started.process.handle.try_clone()?;
    thread::Builder::new()
        .name("trame-keep-wait".into())
        .spawn(move || {
            unsafe { WaitForSingleObject(shell.as_raw_handle(), INFINITE) };
            ending.finish()
        })?;
    keeper.receive(&door, hello)
}

struct Keeper {
    seat: Mutex<Option<Seat>>,
    drain: Drain,
}

impl Keeper {
    fn receive(&self, door: &File, mut hello: Hello) -> ! {
        loop {
            if self.drain.stop(HANDOVER) && hello.send(door).is_ok() {
                self.listen(door, &mut hello.size);
            }
            door::turn_away(door);
            self.drain.start();
            while door::next_visitor(door).is_err() {
                thread::sleep(RETRY);
            }
        }
    }

    fn listen(&self, door: &File, size: &mut PtySize) {
        while let Ok(word) = Word::receive(door) {
            match word {
                Word::Close => self.finish(),
                Word::Resize(wanted) => {
                    if let Some(seat) = &*lock(&self.seat)
                        && seat.resize(wanted).is_ok()
                    {
                        *size = wanted;
                    }
                }
                Word::Unknown => {}
            }
        }
    }

    fn finish(&self) -> ! {
        let Some(seat) = lock(&self.seat).take() else {
            loop {
                thread::park();
            }
        };
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(LAST_READS);
                self.drain.start();
                thread::sleep(LAST_WORDS);
                process::exit(0)
            });
            drop(seat);
            process::exit(0)
        })
    }
}
