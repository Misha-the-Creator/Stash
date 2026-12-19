//! Parsing of dropped content into shelf items.
//!
//! Drag-and-drop sources such as file managers expose dropped files as a
//! `text/uri-list` payload (RFC 2483): one URI per line, `#` starts a comment.
//! This module turns that payload into [`ShelfItem`]s, ignoring anything that
//! is not a local file or directory (see `drop-shelf` spec: "Приём
//! перетаскиваемых элементов").

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use super::model::ShelfItem;

/// Parse a `text/uri-list` payload into shelf items.
///
/// Blank lines and comments are skipped, non-`file://` URIs are ignored, and
/// URIs that do not point to an existing file or directory are dropped.
pub fn items_from_uri_list(text: &str) -> Vec<ShelfItem> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(path_from_uri)
        .filter_map(ShelfItem::from_path)
        .collect()
}

/// Extract a local path from a `file://` URI, percent-decoding it.
///
/// Returns `None` for any other scheme.
fn path_from_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // `file:///path` -> rest = "/path" (empty host).
    // `file://host/path` -> rest = "host/path"; skip the host up to the first '/'.
    let path_part = if rest.starts_with('/') {
        rest
    } else {
        match rest.find('/') {
            Some(idx) => &rest[idx..],
            None => return None,
        }
    };
    Some(percent_decode(path_part))
}

/// Percent-decode a URI path component into an OS path.
fn percent_decode(input: &str) -> PathBuf {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    PathBuf::from(OsString::from_vec(out))
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ItemKind;
    use std::path::Path;

    fn temp_file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, b"x").expect("write temp file");
        path
    }

    fn file_uri(path: &Path) -> String {
        format!("file://{}", path.display())
    }

    #[test]
    fn parses_a_single_file_uri() {
        let file = temp_file("dnd_single.txt");
        let items = items_from_uri_list(&file_uri(&file));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, file);
        assert_eq!(items[0].kind, ItemKind::File);
    }

    #[test]
    fn parses_multiple_uris_and_skips_blanks_and_comments() {
        let a = temp_file("dnd_multi_a.txt");
        let b = temp_file("dnd_multi_b.txt");
        let payload = format!("# a comment\n\n{}\n{}\n", file_uri(&a), file_uri(&b));
        let items = items_from_uri_list(&payload);
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn decodes_percent_encoded_paths() {
        // A file whose name contains a space, dropped from a file manager.
        let dir = std::env::temp_dir().join("dnd encoded dir");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("with space.txt");
        std::fs::write(&file, b"x").unwrap();

        let uri = format!("file://{}", file.display().to_string().replace(' ', "%20"));
        let items = items_from_uri_list(&uri);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, file);
    }

    #[test]
    fn ignores_non_file_content() {
        assert!(items_from_uri_list("").is_empty());
        assert!(items_from_uri_list("https://example.com/").is_empty());
        assert!(items_from_uri_list("just some text, not a uri").is_empty());
    }

    #[test]
    fn ignores_uris_for_missing_paths() {
        assert!(items_from_uri_list("file:///definitely/not/here/zzz").is_empty());
    }
}
