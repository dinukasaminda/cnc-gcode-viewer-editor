//! Bounded 3MF package reading. No extraction or network I/O.
//!
//! The ZIP layout (classic or ZIP64, single disk) is validated before the ZIP
//! library indexes it. Only the parts geometry needs are decompressed, each
//! through a bounded reader with CRC verification; thumbnails, pictures and
//! slicer settings are indexed but never expanded.
use super::*;
use roxmltree::{Document, ParsingOptions};
use std::{collections::HashSet, io::Cursor};
use zip::{CompressionMethod, ZipArchive};

pub(super) const CORE: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
pub(super) const MODEL_REL: &str = "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel";
const MODEL_TYPE: &str = "application/vnd.ms-package.3dmanufacturing-3dmodel+xml";
const RELS_TYPE: &str = "application/vnd.openxmlformats-package.relationships+xml";
const MAX_ENTRIES: usize = 1024;
const MAX_XML_NODES: u32 = 4_100_000;
pub(super) const MAX_DEPTH: usize = 32;
const ZIP64_EXTRA: u16 = 0x0001;

pub(super) fn bad(message: impl Into<String>) -> Error {
    Error::Parse(format!("3MF: {}", message.into()))
}
pub(super) fn unsupported(message: impl Into<String>) -> Error {
    Error::Unsupported(format!("3MF: {}", message.into()))
}

/// Package part names are compared literally and never used as file paths.
/// Spaces and non-ASCII letters (common in slicer pictures) are allowed; control
/// characters, separators that alias paths, URI escapes and dot segments are not.
pub(super) fn part_name(name: &str) -> Result<&str> {
    if name.is_empty()
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | ':' | '%' | '?' | '#'))
        || name
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == ".." || s.trim() != s)
    {
        return Err(bad("non-canonical or unsafe package path"));
    }
    Ok(name)
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16> {
    bytes
        .get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or_else(|| bad("truncated ZIP structure"))
}
fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    bytes
        .get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| bad("truncated ZIP structure"))
}
fn u64_at(bytes: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from(u32_at(bytes, at)?) | (u64::from(u32_at(bytes, at + 4)?) << 32))
}

/// Central-directory span and entry count after checking the end records.
/// Single-disk classic and ZIP64 layouts are accepted; split archives,
/// prepended/trailing data and inconsistent ZIP64 records are not.
fn central_directory(bytes: &[u8]) -> Result<(usize, usize, usize)> {
    let start = bytes.len().saturating_sub(22 + u16::MAX as usize);
    let end = bytes
        .len()
        .checked_sub(22)
        .ok_or_else(|| bad("truncated ZIP"))?;
    let pos = (start..=end)
        .rev()
        .find(|&i| {
            bytes[i..i + 4] == *b"PK\x05\x06"
                && i + 22 + u16::from_le_bytes([bytes[i + 20], bytes[i + 21]]) as usize
                    == bytes.len()
        })
        .ok_or_else(|| bad("missing ZIP end record"))?;
    let classic = [
        u16_at(bytes, pos + 4)? as u64,
        u16_at(bytes, pos + 6)? as u64,
        u16_at(bytes, pos + 8)? as u64,
        u16_at(bytes, pos + 10)? as u64,
        u32_at(bytes, pos + 12)? as u64,
        u32_at(bytes, pos + 16)? as u64,
    ];
    let locator = pos
        .checked_sub(20)
        .filter(|&l| bytes[l..l + 4] == *b"PK\x06\x07");
    let (disk, cd_disk, here, total, size, offset, cd_end) = match locator {
        Some(l) => {
            if u32_at(bytes, l + 4)? != 0 || u32_at(bytes, l + 16)? != 1 {
                return Err(unsupported("split ZIP archive"));
            }
            let record = usize::try_from(u64_at(bytes, l + 8)?).map_err(|_| bad("ZIP64 offset"))?;
            if bytes.get(record..record + 4) != Some(b"PK\x06\x06") {
                return Err(bad("missing ZIP64 end record"));
            }
            let length = u64_at(bytes, record + 4)?;
            if length < 44 || record as u64 + 12 + length != l as u64 {
                return Err(bad("inconsistent ZIP64 end record"));
            }
            let values = [
                u32_at(bytes, record + 16)? as u64,
                u32_at(bytes, record + 20)? as u64,
                u64_at(bytes, record + 24)?,
                u64_at(bytes, record + 32)?,
                u64_at(bytes, record + 40)?,
                u64_at(bytes, record + 48)?,
            ];
            // Classic fields must either defer to ZIP64 (all ones) or agree with it.
            let sentinels = [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF_FFFF, 0xFFFF_FFFF];
            for ((classic, zip64), sentinel) in classic.iter().zip(values).zip(sentinels) {
                if *classic != sentinel && *classic != zip64 {
                    return Err(bad("classic and ZIP64 end records disagree"));
                }
            }
            let [a, b, c, d, e, f] = values;
            (a, b, c, d, e, f, record)
        }
        None => {
            let [a, b, c, d, e, f] = classic;
            (a, b, c, d, e, f, pos)
        }
    };
    if disk != 0 || cd_disk != 0 || here != total {
        return Err(unsupported("split ZIP archive"));
    }
    if total == 0 || total > MAX_ENTRIES as u64 {
        return Err(Error::Limit("3MF ZIP entries (1..1024)"));
    }
    if offset.checked_add(size) != Some(cd_end as u64) || !bytes.starts_with(b"PK\x03\x04") {
        return Err(unsupported(
            "non-canonical ZIP archive (prepended or trailing data)",
        ));
    }
    Ok((offset as usize, cd_end, total as usize))
}

/// Checks every central record; ZIP64 sentinels require a matching ZIP64 extra field.
fn entry_count(bytes: &[u8]) -> Result<usize> {
    let (mut cursor, end, count) = central_directory(bytes)?;
    for _ in 0..count {
        if cursor + 46 > end || bytes[cursor..cursor + 4] != *b"PK\x01\x02" {
            return Err(bad("invalid central directory"));
        }
        let name = u16_at(bytes, cursor + 28)? as usize;
        let extra_len = u16_at(bytes, cursor + 30)? as usize;
        let comment = u16_at(bytes, cursor + 32)? as usize;
        let extra_start = cursor + 46 + name;
        let extra = bytes
            .get(extra_start..extra_start + extra_len)
            .ok_or_else(|| bad("invalid central directory"))?;
        // Order defined by the ZIP specification: uncompressed, compressed, offset, disk.
        let wide = [
            u32_at(bytes, cursor + 24)? == u32::MAX,
            u32_at(bytes, cursor + 20)? == u32::MAX,
            u32_at(bytes, cursor + 42)? == u32::MAX,
        ];
        let disk = u16_at(bytes, cursor + 34)?;
        let needed = wide.iter().filter(|w| **w).count() * 8 + usize::from(disk == u16::MAX) * 4;
        if needed > 0 {
            let mut field = None;
            let mut at = 0;
            while at + 4 <= extra.len() {
                let (id, len) = (u16_at(extra, at)?, u16_at(extra, at + 2)? as usize);
                if id == ZIP64_EXTRA {
                    field = extra.get(at + 4..at + 4 + len);
                }
                at += 4 + len;
            }
            let field = field
                .filter(|f| f.len() >= needed)
                .ok_or_else(|| bad("ZIP64 sentinel without ZIP64 extra field"))?;
            if disk == u16::MAX && u32_at(field, needed - 4)? != 0 {
                return Err(unsupported("split ZIP entry"));
            }
        } else if disk != 0 {
            return Err(unsupported("split ZIP entry"));
        }
        cursor = extra_start + extra_len + comment;
    }
    if cursor != end {
        return Err(bad("central directory count/length mismatch"));
    }
    Ok(count)
}

/// Indexed package that decompresses parts only when asked, within one byte budget.
pub(super) struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    index: HashMap<String, usize>,
    remaining: usize,
}

impl<'a> Package<'a> {
    pub(super) fn open(bytes: &'a [u8], limits: ImportLimits) -> Result<Self> {
        if bytes.len() > limits.max_bytes {
            return Err(Error::Limit("file bytes"));
        }
        let count = entry_count(bytes)?;
        let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| bad(e.to_string()))?;
        if archive.len() != count {
            return Err(bad("duplicate ZIP names"));
        }
        let mut index = HashMap::new();
        let mut folded = HashSet::new();
        for i in 0..count {
            let file = archive.by_index_raw(i).map_err(|e| bad(e.to_string()))?;
            let header =
                usize::try_from(file.header_start()).map_err(|_| bad("ZIP header offset"))?;
            let local = bytes
                .get(header..)
                .filter(|b| b.len() >= 30)
                .ok_or_else(|| bad("truncated local header"))?;
            let name_len = u16::from_le_bytes([local[26], local[27]]) as usize;
            if local[..4] != *b"PK\x03\x04" || local.get(30..30 + name_len) != Some(file.name_raw())
            {
                return Err(bad("local and central ZIP names disagree"));
            }
            let raw = std::str::from_utf8(file.name_raw()).map_err(|_| bad("invalid part name"))?;
            let name = part_name(raw.strip_suffix('/').unwrap_or(raw))?.to_owned();
            if !folded.insert(name.to_lowercase()) {
                return Err(bad("duplicate or case-aliased ZIP names"));
            }
            if file.encrypted()
                || file.is_symlink()
                || file
                    .unix_mode()
                    .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000 | 0o040000))
            {
                return Err(unsupported("encrypted or special-file entry"));
            }
            if !file.is_dir() {
                index.insert(name, i);
            }
        }
        Ok(Self {
            archive,
            index,
            remaining: limits.max_bytes,
        })
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    /// Decompresses one part; its expanded size counts against the package budget.
    pub(super) fn read(&mut self, name: &str) -> Result<Vec<u8>> {
        let &i = self
            .index
            .get(name)
            .ok_or_else(|| bad(format!("missing package part {name}")))?;
        let mut file = self.archive.by_index(i).map_err(|e| bad(e.to_string()))?;
        if !matches!(
            file.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        ) {
            return Err(unsupported("unsupported compression for a geometry part"));
        }
        if file.size() > self.remaining as u64 {
            return Err(Error::Limit("3MF expanded package bytes"));
        }
        let expected = file.size();
        let mut content = Vec::new();
        (&mut file)
            .take((self.remaining as u64).saturating_add(1))
            .read_to_end(&mut content)?;
        if content.len() > self.remaining {
            return Err(Error::Limit("3MF expanded package bytes"));
        }
        if content.len() as u64 != expected {
            return Err(bad("ZIP entry size mismatch"));
        }
        self.remaining -= content.len();
        Ok(content)
    }
}

pub(super) fn xml(bytes: &[u8]) -> Result<Document<'_>> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| unsupported("only UTF-8 XML is supported"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Also reject an empty/external DTD, which the XML library can otherwise accept.
    if text.contains("<!DOCTYPE") || text.contains("<!ENTITY") {
        return Err(bad("DTDs and entities are forbidden"));
    }
    let doc = Document::parse_with_options(
        text,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: MAX_XML_NODES,
            ..Default::default()
        },
    )
    .map_err(|e| bad(e.to_string()))?;
    for node in doc.descendants() {
        if node.ancestors().take(MAX_DEPTH + 1).count() > MAX_DEPTH {
            return Err(Error::Limit("3MF XML depth"));
        }
    }
    Ok(doc)
}

/// Internal relationship targets of `Type` in a relationships part.
/// Unknown relationship types (vendor thumbnails, metadata) are ignored.
pub(super) fn relationship_targets(bytes: &[u8], wanted: &str) -> Result<Vec<String>> {
    let doc = xml(bytes)?;
    let root = doc.root_element();
    if !root.has_tag_name((RELS, "Relationships")) {
        return Err(unsupported(format!("element {}", root.tag_name().name())));
    }
    let mut ids = HashSet::new();
    let mut targets = Vec::new();
    for n in root.children().filter(|n| n.is_element()) {
        if !n.has_tag_name((RELS, "Relationship")) {
            return Err(unsupported("relationship element"));
        }
        let attribute = |name| {
            n.attribute(name)
                .ok_or_else(|| bad(format!("missing {name}")))
        };
        if !ids.insert(attribute("Id")?) {
            return Err(bad("duplicate relationship ID"));
        }
        if attribute("Type")? != wanted {
            continue;
        }
        if n.attribute("TargetMode").is_some_and(|m| m != "Internal") {
            return Err(unsupported("external relationships"));
        }
        let target = attribute("Target")?;
        targets.push(part_name(target.strip_prefix('/').unwrap_or(target))?.to_owned());
    }
    Ok(targets)
}

/// Content types by part: explicit overrides first, then extension defaults.
pub(super) struct ContentTypes {
    defaults: HashMap<String, String>,
    overrides: HashMap<String, String>,
}

impl ContentTypes {
    fn parse(bytes: &[u8]) -> Result<Self> {
        let doc = xml(bytes)?;
        let root = doc.root_element();
        if !root.has_tag_name((TYPES, "Types")) {
            return Err(unsupported("content types root"));
        }
        let (mut defaults, mut overrides) = (HashMap::new(), HashMap::new());
        for n in root.children().filter(|n| n.is_element()) {
            let attribute = |name| {
                n.attribute(name)
                    .ok_or_else(|| bad(format!("missing {name}")))
            };
            let duplicate = if n.has_tag_name((TYPES, "Default")) {
                defaults
                    .insert(
                        attribute("Extension")?.to_ascii_lowercase(),
                        attribute("ContentType")?.to_owned(),
                    )
                    .is_some()
            } else if n.has_tag_name((TYPES, "Override")) {
                let path = attribute("PartName")?
                    .strip_prefix('/')
                    .ok_or_else(|| bad("invalid content-type part name"))?;
                overrides
                    .insert(
                        part_name(path)?.to_owned(),
                        attribute("ContentType")?.to_owned(),
                    )
                    .is_some()
            } else {
                return Err(unsupported("content type element"));
            };
            if duplicate {
                return Err(bad("duplicate content type"));
            }
        }
        Ok(Self {
            defaults,
            overrides,
        })
    }

    fn of(&self, part: &str) -> Option<&str> {
        let extension = part.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        self.overrides
            .get(part)
            .or_else(|| self.defaults.get(&extension))
            .map(String::as_str)
    }

    pub(super) fn require_model(&self, part: &str) -> Result<()> {
        if self.of(part) != Some(MODEL_TYPE) {
            return Err(bad(format!(
                "missing or wrong model content type for {part}"
            )));
        }
        Ok(())
    }
}

/// The single root model part and the package content types.
pub(super) fn root_model(package: &mut Package<'_>) -> Result<(String, ContentTypes)> {
    let types = ContentTypes::parse(&package.read("[Content_Types].xml")?)?;
    if types.of("_rels/.rels") != Some(RELS_TYPE) {
        return Err(bad("missing or wrong relationship content type"));
    }
    let targets = relationship_targets(&package.read("_rels/.rels")?, MODEL_REL)?;
    let [model] = targets.as_slice() else {
        return Err(bad(if targets.is_empty() {
            "missing model relationship"
        } else {
            "multiple root models"
        }));
    };
    if !package.contains(model) {
        return Err(bad(format!("missing package part {model}")));
    }
    types.require_model(model)?;
    Ok((model.clone(), types))
}

pub(super) fn parse(bytes: &[u8], limits: ImportLimits) -> Result<(Mesh, LengthUnit)> {
    let mut package = Package::open(bytes, limits)?;
    let (root, types) = root_model(&mut package)?;
    crate::three_mf_model::parse(&mut package, &types, &root, limits)
}
