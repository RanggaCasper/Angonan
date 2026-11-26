//! Reads the few facts needed from the binary `AndroidManifest.xml` of an APK.
//! Input is untrusted: every access is bounds-checked.

const STRING_POOL: u16 = 0x0001;
const RESOURCE_MAP: u16 = 0x0180;
const START_ELEMENT: u16 = 0x0102;
const UTF8: u32 = 1 << 8;
const MIN_SDK_VERSION: u32 = 0x0101_020c;
const TYPE_STRING: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    pub package: String,
    /// `None` for the base APK.
    pub split: Option<String>,
    pub min_sdk: u32,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

pub fn parse(b: &[u8]) -> Option<Manifest> {
    if u16_at(b, 0)? != 0x0003 {
        return None;
    }
    let mut at = u16_at(b, 2)? as usize;
    let mut strings: &[u8] = &[];
    let mut resources: &[u8] = &[];
    let mut found: Option<Manifest> = None;
    while let (Some(kind), Some(size)) = (u16_at(b, at), u32_at(b, at + 4)) {
        let size = size as usize;
        if size < 8 {
            return None;
        }
        let chunk = b.get(at..at.checked_add(size)?)?;
        match kind {
            STRING_POOL if strings.is_empty() => strings = chunk,
            RESOURCE_MAP => resources = chunk.get(8..)?,
            START_ELEMENT => {
                let e = Element { chunk, strings, resources };
                match (e.name().as_deref(), &mut found) {
                    (Some("manifest"), None) => {
                        found = Some(Manifest {
                            package: e.text("package")?,
                            split: e.text("split").filter(|s| !s.is_empty()),
                            min_sdk: 0,
                        });
                    }
                    (Some("uses-sdk"), Some(m)) => m.min_sdk = e.min_sdk().unwrap_or(0),
                    _ => {}
                }
            }
            _ => {}
        }
        at += size;
    }
    found
}

struct Element<'a> {
    chunk: &'a [u8],
    strings: &'a [u8],
    resources: &'a [u8],
}

impl Element<'_> {
    /// Offset of the part behind the node header (line number and comment).
    fn body(&self) -> Option<usize> {
        Some(u16_at(self.chunk, 2)? as usize)
    }

    fn name(&self) -> Option<String> {
        string(self.strings, u32_at(self.chunk, self.body()? + 4)?)
    }

    fn attributes(&self) -> impl Iterator<Item = usize> + use<> {
        let layout = || {
            let body = self.body()?;
            let start = body + u16_at(self.chunk, body + 8)? as usize;
            let size = u16_at(self.chunk, body + 10)? as usize;
            Some((start, size, u16_at(self.chunk, body + 12)? as usize))
        };
        let (start, size, count) = layout().unwrap_or((0, 0, 0));
        (0..count).map(move |i| start + i * size)
    }

    fn text(&self, name: &str) -> Option<String> {
        self.attributes().find_map(|at| {
            // The wanted attributes have no namespace.
            let plain = u32_at(self.chunk, at)? == u32::MAX;
            if !plain || string(self.strings, u32_at(self.chunk, at + 4)?)? != name {
                return None;
            }
            let typed = self.chunk.get(at + 15) == Some(&TYPE_STRING);
            string(self.strings, u32_at(self.chunk, at + if typed { 16 } else { 8 })?)
        })
    }

    fn min_sdk(&self) -> Option<u32> {
        self.attributes().find_map(|at| {
            let name = u32_at(self.chunk, at + 4)?;
            let id = u32_at(self.resources, name as usize * 4);
            // 0x10 and 0x11: decimal and hexadecimal numbers.
            let number = matches!(self.chunk.get(at + 15), Some(0x10 | 0x11));
            (id == Some(MIN_SDK_VERSION) && number).then(|| u32_at(self.chunk, at + 16)).flatten()
        })
    }
}

fn string(pool: &[u8], index: u32) -> Option<String> {
    if index >= u32_at(pool, 8)? {
        return None;
    }
    let utf8 = u32_at(pool, 16)? & UTF8 != 0;
    let offset = u32_at(pool, u16_at(pool, 2)? as usize + index as usize * 4)?;
    let mut at = (u32_at(pool, 20)? as usize).checked_add(offset as usize)?;
    if utf8 {
        // Length in characters, then in bytes; one or two bytes each.
        at += if pool.get(at)? & 0x80 != 0 { 2 } else { 1 };
        let mut len = *pool.get(at)? as usize;
        at += 1;
        if len & 0x80 != 0 {
            len = (len & 0x7f) << 8 | *pool.get(at)? as usize;
            at += 1;
        }
        return String::from_utf8(pool.get(at..at + len)?.to_vec()).ok();
    }
    let mut len = u16_at(pool, at)? as usize;
    at += 2;
    if len & 0x8000 != 0 {
        len = (len & 0x7fff) << 16 | u16_at(pool, at)? as usize;
        at += 2;
    }
    let units: Vec<u16> = (0..len).map(|i| u16_at(pool, at + i * 2)).collect::<Option<_>>()?;
    String::from_utf16(&units).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    fn entry(archive: &[u8], name: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
        zip.by_name(name).unwrap().read_to_end(&mut out).unwrap();
        out
    }

    fn split(name: &str) -> Vec<u8> {
        let apk = entry(include_bytes!("../../testkit/fixtures/testsplit.xapk"), name);
        entry(&apk, "AndroidManifest.xml")
    }

    #[test]
    fn reads_base_and_split() {
        let base = parse(&split("id.angonan.testsplit.apk")).unwrap();
        assert_eq!(base, Manifest { package: "id.angonan.testsplit".into(), split: None, min_sdk: 23 });
        let abi = parse(&split("config.x86_64.apk")).unwrap();
        assert_eq!(abi.split.as_deref(), Some("config.x86_64"));
        let other = entry(include_bytes!("../../testkit/fixtures/testapp.apk"), "AndroidManifest.xml");
        assert_eq!(parse(&other).unwrap().package, "id.angonan.testapp");
    }

    #[test]
    fn survives_damaged_files() {
        let good = split("config.x86_64.apk");
        for len in 0..good.len() {
            let _ = parse(&good[..len]);
        }
        for at in 0..good.len() {
            for value in [0, 0x7f, 0xff] {
                let mut bad = good.clone();
                bad[at] = value;
                let _ = parse(&bad);
            }
        }
        assert_eq!(parse(b"<manifest/>"), None);
    }
}
