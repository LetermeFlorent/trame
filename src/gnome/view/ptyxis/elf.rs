use std::ops::Range;

type Field = (usize, usize);

const MAGIC: &[u8] = b"\x7fELF\x02\x01";
const TABLE_OFFSET: Field = (0x28, 8);
const ENTRY_SIZE: Field = (0x3a, 2);
const ENTRY_COUNT: Field = (0x3c, 2);
const NAMES_INDEX: Field = (0x3e, 2);
const SECTION_NAME: Field = (0, 4);
const SECTION_OFFSET: Field = (0x18, 8);
const SECTION_SIZE: Field = (0x20, 8);

pub fn elf_section(elf: &[u8], prefix: &[u8]) -> Option<Range<usize>> {
    let bytes = |at: usize, len: usize| elf.get(at..at.checked_add(len)?);
    let word = |base: usize, (at, len): Field| {
        let mut value = 0u64;
        for (shift, byte) in bytes(base.checked_add(at)?, len)?.iter().enumerate() {
            value |= u64::from(*byte) << (u8::BITS as usize * shift);
        }
        usize::try_from(value).ok()
    };
    (bytes(0, MAGIC.len())? == MAGIC).then_some(())?;
    let (table, size) = (word(0, TABLE_OFFSET)?, word(0, ENTRY_SIZE)?);
    let header = |index: usize| table.checked_add(index.checked_mul(size)?);
    let names = word(header(word(0, NAMES_INDEX)?)?, SECTION_OFFSET)?;
    (0..word(0, ENTRY_COUNT)?).find_map(|index| {
        let at = header(index)?;
        let name = names.checked_add(word(at, SECTION_NAME)?)?;
        let start = word(at, SECTION_OFFSET)?;
        let range = start..start.checked_add(word(at, SECTION_SIZE)?)?;
        let named = bytes(name, prefix.len())? == prefix;
        (named && elf.get(range.clone()).is_some()).then_some(range)
    })
}
