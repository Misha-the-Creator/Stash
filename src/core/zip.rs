//! Minimal ZIP writer (stored, no compression) used to wrap folders when they
//! are dragged into a browser.

use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;

const LOCAL_SIG: u32 = 0x0403_4b50;
const DATA_DESC_SIG: u32 = 0x0807_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const END_SIG: u32 = 0x0605_4b50;

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

struct Entry {
    name: String,
    crc: u32,
    size: u32,
    flags: u16,
    external: u32,
    offset: u32,
}

/// Write `src` (a directory) into a new zip file at `dest`.
pub fn create_zip_from_dir(src: &Path, dest: &Path) -> io::Result<()> {
    let base = src
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "folder".to_string());

    let mut writer = BufWriter::new(File::create(dest)?);
    let mut entries: Vec<Entry> = Vec::new();
    let mut offset: u32 = 0;

    add_dir(&mut writer, &mut entries, &mut offset, &format!("{base}/"))?;
    add_dir_contents(&mut writer, &mut entries, &mut offset, src, &base)?;

    let central_start = offset;
    let central_size = write_central_directory(&mut writer, &entries)?;
    write_end_record(&mut writer, entries.len() as u16, central_size, central_start)?;
    writer.flush()?;
    Ok(())
}

fn add_dir<W: Write>(
    writer: &mut W,
    entries: &mut Vec<Entry>,
    offset: &mut u32,
    name: &str,
) -> io::Result<()> {
    let name_bytes = name.as_bytes();
    let mut header = Vec::new();
    push_u32(&mut header, LOCAL_SIG);
    push_u16(&mut header, 20);
    push_u16(&mut header, 0);
    push_u16(&mut header, 0);
    push_u16(&mut header, 0);
    push_u16(&mut header, 0);
    push_u32(&mut header, 0);
    push_u32(&mut header, 0);
    push_u32(&mut header, 0);
    push_u16(&mut header, name_bytes.len() as u16);
    push_u16(&mut header, 0);
    writer.write_all(&header)?;
    writer.write_all(name_bytes)?;

    entries.push(Entry {
        name: name.to_string(),
        crc: 0,
        size: 0,
        flags: 0,
        external: 0x10,
        offset: *offset,
    });
    *offset += 30 + name_bytes.len() as u32;
    Ok(())
}

fn add_file<W: Write>(
    writer: &mut W,
    entries: &mut Vec<Entry>,
    offset: &mut u32,
    name: &str,
    path: &Path,
) -> io::Result<()> {
    let name_bytes = name.as_bytes();
    let local_offset = *offset;

    let mut header = Vec::new();
    push_u32(&mut header, LOCAL_SIG);
    push_u16(&mut header, 20);
    push_u16(&mut header, 8); // bit 3: sizes/crc in the data descriptor
    push_u16(&mut header, 0);
    push_u16(&mut header, 0);
    push_u16(&mut header, 0);
    push_u32(&mut header, 0);
    push_u32(&mut header, 0);
    push_u32(&mut header, 0);
    push_u16(&mut header, name_bytes.len() as u16);
    push_u16(&mut header, 0);
    writer.write_all(&header)?;
    writer.write_all(name_bytes)?;

    let mut file = File::open(path)?;
    let mut crc = 0xFFFF_FFFFu32;
    let mut size: u32 = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        crc = crc32_update(crc, &buffer[..read]);
        size = size.wrapping_add(read as u32);
        writer.write_all(&buffer[..read])?;
    }
    let crc = !crc;

    let mut descriptor = Vec::new();
    push_u32(&mut descriptor, DATA_DESC_SIG);
    push_u32(&mut descriptor, crc);
    push_u32(&mut descriptor, size);
    push_u32(&mut descriptor, size);
    writer.write_all(&descriptor)?;

    entries.push(Entry {
        name: name.to_string(),
        crc,
        size,
        flags: 8,
        external: 0,
        offset: local_offset,
    });
    *offset = local_offset + 30 + name_bytes.len() as u32 + size + 16;
    Ok(())
}

fn add_dir_contents<W: Write>(
    writer: &mut W,
    entries: &mut Vec<Entry>,
    offset: &mut u32,
    dir: &Path,
    prefix: &str,
) -> io::Result<()> {
    let mut children: Vec<_> = fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    children.sort_by_key(|e| e.file_name());

    for child in children {
        let path = child.path();
        let metadata = child.metadata()?;
        let name = child.file_name().to_string_lossy().into_owned();
        let entry_name = format!("{prefix}/{name}");

        if metadata.is_dir() {
            add_dir(writer, entries, offset, &format!("{entry_name}/"))?;
            add_dir_contents(writer, entries, offset, &path, &entry_name)?;
        } else if metadata.is_file() {
            add_file(writer, entries, offset, &entry_name, &path)?;
        }
        // Symlinks and special files are skipped.
    }
    Ok(())
}

fn write_central_directory<W: Write>(writer: &mut W, entries: &[Entry]) -> io::Result<u32> {
    let mut written: u32 = 0;
    for entry in entries {
        let name_bytes = entry.name.as_bytes();
        let mut record = Vec::new();
        push_u32(&mut record, CENTRAL_SIG);
        push_u16(&mut record, 0x031E); // made by: unix, 3.0
        push_u16(&mut record, 20);
        push_u16(&mut record, entry.flags);
        push_u16(&mut record, 0);
        push_u16(&mut record, 0);
        push_u16(&mut record, 0);
        push_u32(&mut record, entry.crc);
        push_u32(&mut record, entry.size);
        push_u32(&mut record, entry.size);
        push_u16(&mut record, name_bytes.len() as u16);
        push_u16(&mut record, 0);
        push_u16(&mut record, 0);
        push_u16(&mut record, 0);
        push_u16(&mut record, 0);
        push_u32(&mut record, entry.external);
        push_u32(&mut record, entry.offset);
        writer.write_all(&record)?;
        writer.write_all(name_bytes)?;
        written += record.len() as u32 + name_bytes.len() as u32;
    }
    Ok(written)
}

fn write_end_record<W: Write>(
    writer: &mut W,
    count: u16,
    central_size: u32,
    central_start: u32,
) -> io::Result<()> {
    let mut record = Vec::new();
    push_u32(&mut record, END_SIG);
    push_u16(&mut record, 0);
    push_u16(&mut record, 0);
    push_u16(&mut record, count);
    push_u16(&mut record, count);
    push_u32(&mut record, central_size);
    push_u32(&mut record, central_start);
    push_u16(&mut record, 0);
    writer.write_all(&record)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_known_value() {
        // CRC-32 of "123456789" is 0xCBF43926.
        assert_eq!(!crc32_update(0xFFFF_FFFF, b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn creates_a_zip_with_a_local_header() {
        let dir = std::env::temp_dir().join("stash_zip_test_dir");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("hello.txt"), b"hi").unwrap();

        let zip = std::env::temp_dir().join("stash_zip_test.zip");
        let _ = fs::remove_file(&zip);
        create_zip_from_dir(&dir, &zip).unwrap();

        let bytes = fs::read(&zip).unwrap();
        assert_eq!(&bytes[0..4], &LOCAL_SIG.to_le_bytes());
        assert!(bytes.windows(4).any(|w| w == END_SIG.to_le_bytes()));
        // The file name should appear in the archive.
        assert!(bytes
            .windows(b"hello.txt".len())
            .any(|w| w == b"hello.txt"));

        let _ = fs::remove_file(&zip);
        let _ = fs::remove_dir_all(&dir);
    }
}
