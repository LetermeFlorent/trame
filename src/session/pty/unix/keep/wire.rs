use std::io::{self, ErrorKind, Read, Write};
use std::mem;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::ptr;

pub const CLOSE: u8 = b'Q';
const HELLO: u8 = b'H';
const BUSY: u8 = b'B';
const EXIT: u8 = b'X';
const VERSION: u8 = 1;
const HEADER: usize = 12;
const EXIT_LEN: usize = 8;

pub struct Hello {
    pub pid: u32,
    pub master: OwnedFd,
    pub backlog: Vec<u8>,
}

pub fn send_hello(stream: &UnixStream, pid: u32, master: RawFd, backlog: &[u8]) -> io::Result<()> {
    let length =
        u32::try_from(backlog.len()).map_err(|_| io::Error::from(ErrorKind::InvalidInput))?;
    let mut header = [0; HEADER];
    header[0] = HELLO;
    header[1] = VERSION;
    header[4..8].copy_from_slice(&pid.to_le_bytes());
    header[8..12].copy_from_slice(&length.to_le_bytes());
    let sent = send_with_fd(stream, &header, master)?;
    let mut stream = stream;
    stream.write_all(&header[sent..])?;
    stream.write_all(backlog)
}

pub fn send_busy(mut stream: &UnixStream) {
    let _ = stream.write_all(&[BUSY]);
}

pub fn read_hello(stream: &UnixStream) -> io::Result<Hello> {
    let mut header = [0; HEADER];
    let (count, master) = receive_with_fd(stream, &mut header)?;
    match header[0] {
        _ if count == 0 => return Err(ErrorKind::UnexpectedEof.into()),
        BUSY => return Err(ErrorKind::ResourceBusy.into()),
        HELLO if header[1] == VERSION => {}
        _ => return Err(ErrorKind::InvalidData.into()),
    }
    let master = master.ok_or(ErrorKind::InvalidData)?;
    let mut stream = stream;
    stream.read_exact(&mut header[count..])?;
    let pid = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let length = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
    let mut backlog = vec![0; length as usize];
    stream.read_exact(&mut backlog)?;
    Ok(Hello {
        pid,
        master,
        backlog,
    })
}

pub fn send_exit(mut stream: &UnixStream, code: Option<i32>) -> io::Result<()> {
    let mut message = [0; EXIT_LEN];
    message[0] = EXIT;
    if let Some(code) = code {
        message[1] = 1;
        message[4..8].copy_from_slice(&code.to_le_bytes());
    }
    stream.write_all(&message)
}

pub fn read_exit(mut stream: &UnixStream) -> Option<i32> {
    let mut message = [0; EXIT_LEN];
    loop {
        stream.read_exact(&mut message).ok()?;
        if message[0] == EXIT {
            break;
        }
    }
    (message[1] == 1).then(|| i32::from_le_bytes([message[4], message[5], message[6], message[7]]))
}

fn send_with_fd(stream: &UnixStream, bytes: &[u8], fd: RawFd) -> io::Result<usize> {
    let mut iov = libc::iovec {
        iov_base: bytes.as_ptr() as *mut libc::c_void,
        iov_len: bytes.len(),
    };
    let space = unsafe { libc::CMSG_SPACE(mem::size_of::<RawFd>() as u32) } as usize;
    let mut control = vec![0u8; space];
    let mut message: libc::msghdr = unsafe { mem::zeroed() };
    message.msg_iov = &raw mut iov;
    message.msg_iovlen = 1;
    message.msg_control = control.as_mut_ptr().cast();
    message.msg_controllen = space as _;
    unsafe {
        let header = libc::CMSG_FIRSTHDR(&raw const message);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        (*header).cmsg_len = libc::CMSG_LEN(mem::size_of::<RawFd>() as u32) as _;
        ptr::write_unaligned(libc::CMSG_DATA(header).cast::<RawFd>(), fd);
    }
    loop {
        let sent =
            unsafe { libc::sendmsg(stream.as_raw_fd(), &raw const message, libc::MSG_NOSIGNAL) };
        if sent >= 0 {
            return Ok(sent as usize);
        }
        let error = io::Error::last_os_error();
        if error.kind() != ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

fn receive_with_fd(stream: &UnixStream, bytes: &mut [u8]) -> io::Result<(usize, Option<OwnedFd>)> {
    let mut iov = libc::iovec {
        iov_base: bytes.as_mut_ptr().cast(),
        iov_len: bytes.len(),
    };
    let space = unsafe { libc::CMSG_SPACE(4 * mem::size_of::<RawFd>() as u32) } as usize;
    let mut control = vec![0u8; space];
    let mut message: libc::msghdr = unsafe { mem::zeroed() };
    message.msg_iov = &raw mut iov;
    message.msg_iovlen = 1;
    message.msg_control = control.as_mut_ptr().cast();
    message.msg_controllen = space as _;
    let count = loop {
        let count =
            unsafe { libc::recvmsg(stream.as_raw_fd(), &raw mut message, libc::MSG_CMSG_CLOEXEC) };
        if count >= 0 {
            break count as usize;
        }
        let error = io::Error::last_os_error();
        if error.kind() != ErrorKind::Interrupted {
            return Err(error);
        }
    };
    Ok((count, taken_fd(&message)))
}

fn taken_fd(message: &libc::msghdr) -> Option<OwnedFd> {
    let mut kept = None;
    let mut header = unsafe { libc::CMSG_FIRSTHDR(message) };
    while !header.is_null() {
        let (level, kind, length) = unsafe {
            (
                (*header).cmsg_level,
                (*header).cmsg_type,
                (*header).cmsg_len as usize,
            )
        };
        if level == libc::SOL_SOCKET && kind == libc::SCM_RIGHTS {
            let data = unsafe { libc::CMSG_DATA(header) };
            let base = unsafe { libc::CMSG_LEN(0) } as usize;
            let count = length.saturating_sub(base) / mem::size_of::<RawFd>();
            for index in 0..count {
                let fd = unsafe { ptr::read_unaligned(data.cast::<RawFd>().add(index)) };
                let owned = unsafe { OwnedFd::from_raw_fd(fd) };
                if kept.is_none() {
                    kept = Some(owned);
                }
            }
        }
        header = unsafe { libc::CMSG_NXTHDR(message, header) };
    }
    kept
}
