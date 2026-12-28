use std::path::{Path, PathBuf};

pub const TAR_BLOCK_SIZE: usize = 512;
pub const TAR_NAME_RANGE: std::ops::Range<usize> = 0..100;
pub const TAR_SIZE_RANGE: std::ops::Range<usize> = 124..136;
pub const TAR_LINKNAME_RANGE: std::ops::Range<usize> = 157..257;
pub const TAR_PREFIX_RANGE: std::ops::Range<usize> = 345..500;
pub const TAR_TYPEFLAG_OFFSET: usize = 156;

pub const TAR_TYPE_REGULAR: u8 = b'0';
pub const TAR_TYPE_REGULAR_LEGACY: u8 = 0;
pub const TAR_TYPE_HARDLINK: u8 = b'1';
pub const TAR_TYPE_SYMLINK: u8 = b'2';
pub const TAR_TYPE_DIR: u8 = b'5';
pub const TAR_TYPE_PAX: u8 = b'x';
pub const TAR_TYPE_GNU_LONGNAME: u8 = b'L';
pub const TAR_TYPE_GLOBAL_PAX: u8 = b'g';

pub const PAX_PATH_KEY: &str = "path";
pub const TAR_OCTAL_RADIX: u32 = 8;

#[derive(Debug, Clone)]
pub struct TarEntry<'a> {
    pub name: String,
    pub data: &'a [u8],
    pub typeflag: u8,
    pub link_target: Option<String>,
}

impl TarEntry<'_> {
    pub fn is_regular(&self) -> bool {
        matches!(self.typeflag, TAR_TYPE_REGULAR | TAR_TYPE_REGULAR_LEGACY)
    }

    pub fn is_dir(&self) -> bool {
        self.typeflag == TAR_TYPE_DIR
    }

    pub fn is_symlink(&self) -> bool {
        self.typeflag == TAR_TYPE_SYMLINK
    }
}

fn header_field(header: &[u8], range: std::ops::Range<usize>) -> String {
    let slice = &header[range];
    let end = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).to_string()
}

fn parse_octal(field: &str) -> Option<usize> {
    usize::from_str_radix(field.trim(), TAR_OCTAL_RADIX).ok()
}

/// Parse a PAX extended header payload (`<len> <key>=<value>\n`).
fn pax_path(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    let mut rest = text.as_ref();
    while let Some((line, tail)) = rest.split_once('\n') {
        let (_, kv) = line.split_once(' ')?;
        if let Some((key, value)) = kv.split_once('=')
            && key == PAX_PATH_KEY
        {
            return Some(value.to_string());
        }
        rest = tail;
    }
    None
}

/// Parse all entries from a Docker `download_from_container` tar stream,
/// including PAX/GNU long names and symlink metadata.
pub fn parse_tar_entries(bytes: &[u8]) -> Vec<TarEntry<'_>> {
    let mut entries = Vec::new();
    let mut offset = 0usize;
    let mut pending_pax_path: Option<String> = None;
    let mut gnu_long_name: Option<String> = None;

    while offset + TAR_BLOCK_SIZE <= bytes.len() {
        let header = &bytes[offset..offset + TAR_BLOCK_SIZE];
        if header.iter().all(|b| *b == 0) {
            break;
        }
        let field_name = header_field(header, TAR_NAME_RANGE);
        let prefix = header_field(header, TAR_PREFIX_RANGE);
        let header_name = if prefix.is_empty() {
            field_name
        } else {
            format!("{prefix}/{field_name}")
        };
        let size = parse_octal(&header_field(header, TAR_SIZE_RANGE)).unwrap_or(0);
        let typeflag = header[TAR_TYPEFLAG_OFFSET];
        let link_target = if typeflag == TAR_TYPE_SYMLINK || typeflag == TAR_TYPE_HARDLINK {
            let target = header_field(header, TAR_LINKNAME_RANGE);
            (!target.is_empty()).then_some(target)
        } else {
            None
        };

        let data_start = offset + TAR_BLOCK_SIZE;
        let Some(data_end) = data_start.checked_add(size) else {
            break;
        };
        if data_end > bytes.len() {
            break;
        }
        let data = &bytes[data_start..data_end];
        let padded = (size as u64).div_ceil(TAR_BLOCK_SIZE as u64) * TAR_BLOCK_SIZE as u64;
        let Some(next) = data_start.checked_add(padded as usize) else {
            break;
        };

        match typeflag {
            TAR_TYPE_PAX => {
                pending_pax_path = pax_path(data);
                offset = next;
                continue;
            }
            TAR_TYPE_GLOBAL_PAX => {
                offset = next;
                continue;
            }
            TAR_TYPE_GNU_LONGNAME => {
                gnu_long_name = Some(
                    String::from_utf8_lossy(data)
                        .trim_end_matches('\0')
                        .to_string(),
                );
                offset = next;
                continue;
            }
            _ => {}
        }

        let name = gnu_long_name
            .take()
            .or_else(|| pending_pax_path.take())
            .unwrap_or(header_name);
        entries.push(TarEntry {
            name,
            data,
            typeflag,
            link_target,
        });
        offset = next;
    }
    entries
}

/// Convert a tar entry name into a safe relative path, rejecting absolute
/// paths and `..` traversal segments.
pub fn safe_relative_path(name: &str) -> Option<PathBuf> {
    if name.contains('\0') || name.starts_with('/') || name.starts_with('\\') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in name.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        out.push(part);
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Join a safe tar-relative path under `base`, guaranteeing the result cannot
/// escape `base`.
pub fn safe_join(base: &Path, name: &str) -> Option<PathBuf> {
    let rel = safe_relative_path(name)?;
    let dest = base.join(rel);
    dest.starts_with(base).then_some(dest)
}
