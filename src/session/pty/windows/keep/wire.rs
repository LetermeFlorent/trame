use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::thread;
use std::time::{Duration, Instant};

use super::super::pipes::peek;
use crate::session::pty::PtySize;

const HELLO: u8 = b'H';
const VERSION: u8 = 1;
const RESIZE: u8 = b'R';
const CLOSE: u8 = b'Q';
const HELLO_LEN: usize = 16 + 8 * HANDLES;
const WORD_LEN: usize = 8;
const STEP: Duration = Duration::from_millis(1);

pub(super) const HANDLES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Hello {
    pub keeper: u32,
    pub shell: u32,
    pub size: PtySize,
    pub handles: [u64; HANDLES],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Word {
    Resize(PtySize),
    Close,
    Unknown,
}

impl Hello {
    pub(super) fn send(&self, mut pipe: &File) -> io::Result<()> {
        pipe.write_all(&self.bytes())
    }

    pub(super) fn receive(mut pipe: &File, limit: Duration) -> io::Result<Self> {
        let deadline = Instant::now() + limit;
        while peek(pipe)? < HELLO_LEN {
            if Instant::now() >= deadline {
                return Err(ErrorKind::TimedOut.into());
            }
            thread::sleep(STEP);
        }
        let mut bytes = [0; HELLO_LEN];
        pipe.read_exact(&mut bytes)?;
        Self::parse(&bytes).ok_or_else(|| ErrorKind::InvalidData.into())
    }

    fn bytes(&self) -> [u8; HELLO_LEN] {
        let mut bytes = [0; HELLO_LEN];
        bytes[0] = HELLO;
        bytes[1] = VERSION;
        bytes[4..8].copy_from_slice(&self.keeper.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.shell.to_le_bytes());
        bytes[12..16].copy_from_slice(&size_bytes(self.size));
        let places = bytes[16..].as_chunks_mut::<8>().0;
        for (place, handle) in places.iter_mut().zip(self.handles) {
            *place = handle.to_le_bytes();
        }
        bytes
    }

    fn parse(bytes: &[u8; HELLO_LEN]) -> Option<Self> {
        if bytes[..2] != [HELLO, VERSION] {
            return None;
        }
        let half = |from: usize| {
            u32::from_le_bytes([
                bytes[from],
                bytes[from + 1],
                bytes[from + 2],
                bytes[from + 3],
            ])
        };
        let mut handles = [0; HANDLES];
        for (index, handle) in handles.iter_mut().enumerate() {
            let from = 16 + index * 8;
            *handle = u64::from(half(from + 4)) << 32 | u64::from(half(from));
        }
        Some(Self {
            keeper: half(4),
            shell: half(8),
            size: size_of([bytes[12], bytes[13], bytes[14], bytes[15]]),
            handles,
        })
    }
}

impl Word {
    pub(super) fn send(self, mut pipe: &File) -> io::Result<()> {
        pipe.write_all(&self.bytes())
    }

    pub(super) fn receive(mut pipe: &File) -> io::Result<Self> {
        let mut bytes = [0; WORD_LEN];
        pipe.read_exact(&mut bytes)?;
        Ok(Self::parse(bytes))
    }

    fn bytes(self) -> [u8; WORD_LEN] {
        let mut bytes = [0; WORD_LEN];
        match self {
            Self::Resize(size) => {
                bytes[0] = RESIZE;
                bytes[4..].copy_from_slice(&size_bytes(size));
            }
            Self::Close => bytes[0] = CLOSE,
            Self::Unknown => {}
        }
        bytes
    }

    fn parse(bytes: [u8; WORD_LEN]) -> Self {
        match bytes[0] {
            RESIZE => Self::Resize(size_of([bytes[4], bytes[5], bytes[6], bytes[7]])),
            CLOSE => Self::Close,
            _ => Self::Unknown,
        }
    }
}

fn size_bytes(size: PtySize) -> [u8; 4] {
    let ([a, b], [c, d]) = (size.rows.to_le_bytes(), size.cols.to_le_bytes());
    [a, b, c, d]
}

fn size_of([a, b, c, d]: [u8; 4]) -> PtySize {
    PtySize::new(
        usize::from(u16::from_le_bytes([a, b])),
        usize::from(u16::from_le_bytes([c, d])),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hello_and_its_words_survive_the_pipe() {
        let hello = Hello {
            keeper: 4_100_200_300,
            shell: 7,
            size: PtySize::new(50, 32_000),
            handles: [1, u64::MAX, 0, 1 << 40, 0x1234_5678_9abc_def0],
        };
        assert_eq!(Hello::parse(&hello.bytes()), Some(hello));
        for word in [Word::Resize(PtySize::new(1, 999)), Word::Close] {
            assert_eq!(Word::parse(word.bytes()), word);
        }
    }

    #[test]
    fn other_versions_and_other_words_are_not_guessed() {
        let mut bytes = [0; HELLO_LEN];
        assert_eq!(Hello::parse(&bytes), None);
        bytes[..2].copy_from_slice(&[HELLO, VERSION + 1]);
        assert_eq!(Hello::parse(&bytes), None);
        assert_eq!(Word::parse([b'Z', 0, 0, 0, 9, 0, 9, 0]), Word::Unknown);
        let none = Word::parse([RESIZE, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(none, Word::Resize(PtySize::new(1, 1)));
    }
}
