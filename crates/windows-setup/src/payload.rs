//! The release zip the setup program carries: appended to the program's own file, after its last section, as
//! `SIDSETUP`, the zip's length (8 bytes, little endian) and the zip. A code signature goes after it and is not read.
//! packaging/setup_payload.py writes it.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

pub(crate) const MAGIC: &[u8; 8] = b"SIDSETUP";
/// The headers and the section table of this program fit well inside this.
const HEAD: u64 = 64 * 1024;

/// Where the zip is in the program's file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) start: u64,
    pub(crate) length: u64,
}

fn number(bytes: &[u8], at: usize, width: usize) -> Option<u64> {
    let field = bytes.get(at..at + width)?;
    Some(
        field
            .iter()
            .rev()
            .fold(0, |value, byte| value << 8 | u64::from(*byte)),
    )
}

/// Where the PE header starts, once it is one.
fn pe_header(head: &[u8]) -> Option<usize> {
    let pe = usize::try_from(number(head, 0x3c, 4)?).ok()?;
    (head.get(..2)? == b"MZ" && head.get(pe..pe + 4)? == b"PE\0\0").then_some(pe)
}

/// Where the program's last section ends: what follows it is not part of the program.
fn program_end(head: &[u8]) -> Option<u64> {
    let pe = pe_header(head)?;
    let sections = usize::try_from(number(head, pe + 6, 2)?).ok()?;
    let optional = usize::try_from(number(head, pe + 20, 2)?).ok()?;
    let table = pe + 24 + optional;
    (0..sections).try_fold(0, |end: u64, index| {
        let section = table + index * 40;
        Some(end.max(number(head, section + 16, 4)? + number(head, section + 20, 4)?))
    })
}

fn broken() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the setup file is damaged: it does not hold Sid",
    )
}

fn head_of(file: &mut File) -> io::Result<Vec<u8>> {
    let mut head = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.take(HEAD).read_to_end(&mut head)?;
    Ok(head)
}

/// The zip inside `program`, once all of it is there.
pub(crate) fn find(program: &Path) -> io::Result<Span> {
    let mut file = File::open(program)?;
    let end = program_end(&head_of(&mut file)?).ok_or_else(broken)?;
    let mut mark = [0; 16];
    file.seek(SeekFrom::Start(end))?;
    file.read_exact(&mut mark).map_err(|_| broken())?;
    if &mark[..8] != MAGIC {
        return Err(broken());
    }
    let length = number(&mark, 8, 8).ok_or_else(broken)?;
    let start = end + 16;
    if start
        .checked_add(length)
        .is_none_or(|last| last > file.metadata().map_or(0, |m| m.len()))
    {
        return Err(broken());
    }
    Ok(Span { start, length })
}

/// How many bytes the zip's files take once unpacked, from its central directory; none when that cannot be read
/// (a zip beyond 4 GiB keeps its numbers elsewhere), and then a bar cannot follow the unpacking.
pub(crate) fn unpacked_size(program: &Path) -> Option<u64> {
    let span = find(program).ok()?;
    let mut file = File::open(program).ok()?;
    // The end record is at the very end, after at most a 64 KiB comment.
    let tail = span.length.min(64 * 1024 + 22);
    file.seek(SeekFrom::Start(span.start + span.length - tail)).ok()?;
    let mut end = vec![0; usize::try_from(tail).ok()?];
    file.read_exact(&mut end).ok()?;
    let at = end.windows(4).rposition(|four| four == b"PK\x05\x06")?;
    let size = number(&end, at + 12, 4)?;
    let offset = number(&end, at + 16, 4)?;
    if size == u64::from(u32::MAX) || offset == u64::from(u32::MAX) {
        return None;
    }
    file.seek(SeekFrom::Start(span.start + offset)).ok()?;
    let mut directory = vec![0; usize::try_from(size).ok()?];
    file.read_exact(&mut directory).ok()?;
    let (mut at, mut total) = (0, 0_u64);
    while directory.get(at..at + 4) == Some(b"PK\x01\x02".as_slice()) {
        let held = number(&directory, at + 24, 4)?;
        if held != u64::from(u32::MAX) {
            total += held;
        }
        let lengths = [28, 30, 32].map(|field| number(&directory, at + field, 2));
        let [name, extra, comment] = lengths;
        at += 46 + usize::try_from(name? + extra? + comment?).ok()?;
    }
    (total > 0).then_some(total)
}

/// Writes the zip to `destination`.
pub(crate) fn copy_to(program: &Path, destination: &Path) -> io::Result<()> {
    let span = find(program)?;
    let mut file = File::open(program)?;
    file.seek(SeekFrom::Start(span.start))?;
    let copied = io::copy(&mut file.take(span.length), &mut File::create(destination)?)?;
    if copied == span.length {
        Ok(())
    } else {
        Err(broken())
    }
}

/// Writes the program without the zip, which is what stays behind to uninstall. A signature's table entry would point
/// past the end of the shorter file, so it is cleared.
pub(crate) fn program_only(program: &Path, destination: &Path) -> io::Result<()> {
    let mut file = File::open(program)?;
    let head = head_of(&mut file)?;
    let end = program_end(&head).ok_or_else(broken)?;
    let pe = pe_header(&head).ok_or_else(broken)?;
    let optional = pe + 24;
    // The data directories follow a header whose length depends on the program being 32 or 64 bit; the signature's
    // entry is the fifth of them.
    let directories = optional
        + if number(&head, optional, 2) == Some(0x20b) {
            112
        } else {
            96
        };
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.take(end).read_to_end(&mut bytes)?;
    if let Some(entry) = bytes.get_mut(directories + 32..directories + 40) {
        entry.fill(0);
    }
    fs::write(destination, bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A program with one section that ends at byte 1024, its signature entry set, then the payload and a signature.
    pub(crate) fn fake_setup(zip: &[u8]) -> Vec<u8> {
        let mut program = vec![0_u8; 1024];
        let put = |program: &mut Vec<u8>, at: usize, bytes: &[u8]| {
            program[at..at + bytes.len()].copy_from_slice(bytes)
        };
        put(&mut program, 0, b"MZ");
        put(&mut program, 0x3c, &0x40_u32.to_le_bytes());
        put(&mut program, 0x40, b"PE\0\0");
        put(&mut program, 0x46, &1_u16.to_le_bytes());
        put(&mut program, 0x54, &240_u16.to_le_bytes());
        put(&mut program, 0x58, &0x20b_u16.to_le_bytes());
        put(&mut program, 0x58 + 112 + 32, &[0xaa; 8]);
        let section = 0x58 + 240;
        put(&mut program, section + 16, &512_u32.to_le_bytes());
        put(&mut program, section + 20, &512_u32.to_le_bytes());
        program.extend_from_slice(MAGIC);
        program.extend_from_slice(&(zip.len() as u64).to_le_bytes());
        program.extend_from_slice(zip);
        program.extend_from_slice(b"a signature, after it all");
        program
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sid-setup-payload-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_zip_is_found_after_the_program_and_copied_alone() {
        let folder = scratch("copy");
        let program = folder.join("setup.exe");
        fs::write(&program, fake_setup(b"the zip")).unwrap();
        assert_eq!(
            find(&program).unwrap(),
            Span {
                start: 1040,
                length: 7
            }
        );
        copy_to(&program, &folder.join("out.zip")).unwrap();
        assert_eq!(fs::read(folder.join("out.zip")).unwrap(), b"the zip");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_uninstaller_is_the_program_without_the_zip_or_the_signature_entry() {
        let folder = scratch("only");
        let program = folder.join("setup.exe");
        fs::write(&program, fake_setup(b"the zip")).unwrap();
        program_only(&program, &folder.join("uninstall.exe")).unwrap();
        let left = fs::read(folder.join("uninstall.exe")).unwrap();
        assert_eq!(left.len(), 1024);
        assert_eq!(left[0x58 + 144..0x58 + 152], [0; 8]);
        assert!(find(&folder.join("uninstall.exe")).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_without_a_whole_zip_is_refused() {
        let folder = scratch("broken");
        let program = folder.join("setup.exe");
        let mut cut = fake_setup(&[7; 100]);
        cut.truncate(1024 + 16 + 40);
        fs::write(&program, cut).unwrap();
        assert!(find(&program).is_err());
        fs::write(&program, b"not a program").unwrap();
        assert!(find(&program).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
