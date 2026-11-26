//! Archives of split APKs, and which of their APKs a phone needs.

use crate::axml::{self, Manifest};
use angonan_core::{AppError, AppResult};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::TempDir;
use tokio::sync::OnceCell;
use zip::ZipArchive;

const ARCHIVES: [&str; 4] = ["apks", "xapk", "apkm", "zip"];
const MANIFEST: &str = "AndroidManifest.xml";
const MANIFEST_MAX: u64 = 16 << 20;
const ABIS: [&str; 8] = ["armeabi", "armeabi_v7a", "arm64_v8a", "x86", "x86_64", "mips", "mips64", "riscv64"];
const DENSITIES: [(&str, u32); 7] = [
    ("ldpi", 120),
    ("mdpi", 160),
    ("tvdpi", 213),
    ("hdpi", 240),
    ("xhdpi", 320),
    ("xxhdpi", 480),
    ("xxxhdpi", 640),
];

fn has_extension(p: &Path, any: &[&str]) -> bool {
    p.extension().is_some_and(|e| any.iter().any(|a| e.eq_ignore_ascii_case(a)))
}

pub fn is_apk(p: &Path) -> bool {
    has_extension(p, &["apk"])
}

pub fn is_archive(p: &Path) -> bool {
    has_extension(p, &ARCHIVES)
}

/// Shared by the devices of one job, so the archive is unpacked only once.
#[derive(Default)]
pub struct Opened(OnceCell<AppResult<Bundle>>);

impl Opened {
    pub async fn get(&self, archive: &Path) -> AppResult<&Bundle> {
        let open = || async {
            let archive = archive.to_owned();
            let opened = tokio::task::spawn_blocking(move || Bundle::open(&archive)).await;
            opened.unwrap_or_else(|e| Err(AppError::internal(e)))
        };
        self.0.get_or_init(open).await.as_ref().map_err(Clone::clone)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apk {
    /// Name in the archive, to show.
    pub name: String,
    pub path: PathBuf,
    pub manifest: Manifest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obb {
    /// Plain file name, safe for the device shell.
    pub name: String,
    pub path: PathBuf,
}

pub struct Bundle {
    pub package: String,
    pub apks: Vec<Apk>,
    pub obbs: Vec<Obb>,
    unpacked: Option<TempDir>,
}

impl Drop for Bundle {
    fn drop(&mut self) {
        let Some(dir) = self.unpacked.take().map(TempDir::keep) else { return };
        // A cancelled transfer may hold its file open a moment longer.
        std::thread::spawn(move || {
            for _ in 0..50 {
                if std::fs::remove_dir_all(&dir).is_ok() || !dir.exists() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            tracing::warn!("cannot remove {}", dir.display());
        });
    }
}

impl Bundle {
    pub fn open(archive: &Path) -> AppResult<Self> {
        let broken = |e| AppError::internal(format!("not a readable archive: {e}"));
        let mut zip = ZipArchive::new(File::open(archive).map_err(AppError::internal)?).map_err(broken)?;
        if zip.index_for_name(MANIFEST).is_some() {
            // An APK under another name.
            let manifest = manifest_of(&mut zip).ok_or_else(|| AppError::internal("unreadable manifest"))?;
            let name = archive.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let apk = Apk { name, path: archive.to_owned(), manifest };
            return Self::new(vec![apk], vec![], None);
        }
        let dir = tempfile::Builder::new().prefix("angonan-").tempdir().map_err(AppError::internal)?;
        let (mut apks, mut obbs) = (Vec::new(), Vec::new());
        let names: Vec<(usize, String)> =
            (0..zip.len()).filter_map(|i| Some((i, zip.name_for_index(i)?.ok()?.into_owned()))).collect();
        let wanted = wanted(names.iter().map(|(_, n)| n.as_str()));
        for (i, entry) in names.iter().filter(|(_, n)| wanted.contains(&n.as_str())) {
            let path = dir.path().join(i.to_string());
            let mut from = zip.by_index(*i).map_err(broken)?;
            let unpack = |e| AppError::internal(format!("{entry}: {e}"));
            let mut to = File::create(&path).map_err(unpack)?;
            std::io::copy(&mut from, &mut to).map_err(unpack)?;
            let name = file_name(entry).to_owned();
            if is_apk(Path::new(entry)) {
                let manifest = File::open(&path)
                    .ok()
                    .and_then(|f| manifest_of(&mut ZipArchive::new(f).ok()?))
                    .ok_or_else(|| AppError::internal(format!("{entry}: not a readable APK")))?;
                apks.push(Apk { name, path, manifest });
            } else {
                if !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
                    return Err(AppError::internal(format!("{entry}: unexpected OBB name")));
                }
                obbs.push(Obb { name, path });
            }
        }
        Self::new(apks, obbs, Some(dir))
    }

    fn new(apks: Vec<Apk>, obbs: Vec<Obb>, unpacked: Option<TempDir>) -> AppResult<Self> {
        let Some(first) = apks.first() else {
            return Err(AppError::internal("no APK in the archive"));
        };
        let package = first.manifest.package.clone();
        angonan_core::apps::check_package(&package)?;
        if let Some(other) = apks.iter().find(|a| a.manifest.package != package) {
            let other = &other.manifest.package;
            return Err(AppError::internal(format!("more than one app: {package}, {other}")));
        }
        if apks.iter().all(|a| a.manifest.split.is_some()) {
            return Err(AppError::internal("the archive has no base APK"));
        }
        Ok(Self { package, apks, obbs, unpacked })
    }
}

fn file_name(entry: &str) -> &str {
    entry.rsplit(['/', '\\']).next().unwrap_or(entry)
}

/// APKs and OBBs among the entries of an archive.
fn wanted<'a>(entries: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let inside = |e: &str, dir: &str| e.split('/').rev().skip(1).any(|d| d == dir);
    let all: Vec<_> = entries
        .filter(|e| has_extension(Path::new(e), &["apk", "obb"]))
        .filter(|e| !file_name(e).starts_with('.') && !inside(e, "instant"))
        .collect();
    // bundletool adds complete APKs for Android 4, next to the splits.
    let splits = all.iter().any(|e| is_apk(Path::new(e)) && !inside(e, "standalones"));
    all.into_iter().filter(|e| !splits || !inside(e, "standalones")).collect()
}

fn manifest_of<R: Read + Seek>(zip: &mut ZipArchive<R>) -> Option<Manifest> {
    let mut out = Vec::new();
    zip.by_name(MANIFEST).ok()?.take(MANIFEST_MAX).read_to_end(&mut out).ok()?;
    axml::parse(&out)
}

/// What decides which splits fit. Unknown facts exclude nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Profile {
    pub api: Option<u32>,
    /// Best first.
    pub abis: Vec<String>,
    pub density: Option<u32>,
}

pub const PROFILE_COMMAND: &str = "getprop ro.product.cpu.abilist; getprop ro.build.version.sdk; wm density";

impl Profile {
    pub fn parse(out: &str) -> Self {
        let mut lines = out.lines().map(str::trim);
        let abis = lines.next().unwrap_or_default();
        let api = lines.next().and_then(|l| l.parse().ok());
        // An override is printed after the physical density.
        let density = lines.filter_map(|l| l.split_once("density:")?.1.trim().parse().ok()).next_back();
        let abis = abis.split(',').filter(|a| !a.is_empty()).map(|a| a.replace('-', "_")).collect();
        Self { api, abis, density }
    }
}

enum Config<'a> {
    Abi(&'a str),
    /// Of which module, and dots per inch.
    Density(&'a str, u32),
    /// Base, features, languages, textures.
    Other,
}

fn config(split: Option<&str>) -> Config<'_> {
    let Some(split) = split else { return Config::Other };
    let (module, qualifier) = match split.strip_prefix("config.") {
        Some(q) => ("", q),
        None => match split.rsplit_once(".config.") {
            Some(parts) => parts,
            None => return Config::Other,
        },
    };
    if ABIS.contains(&qualifier) {
        return Config::Abi(qualifier);
    }
    match DENSITIES.iter().find(|d| d.0 == qualifier) {
        Some((_, dpi)) => Config::Density(module, *dpi),
        None => Config::Other,
    }
}

/// All languages are kept: they are small, and the phone's language may change.
pub fn select<'a>(apks: &'a [Apk], phone: &Profile) -> AppResult<Vec<&'a Apk>> {
    // bundletool makes variants of the same split for newer Android versions.
    let mut best: BTreeMap<Option<&str>, &Apk> = BTreeMap::new();
    for a in apks.iter().filter(|a| phone.api.is_none_or(|api| a.manifest.min_sdk <= api)) {
        let split = a.manifest.split.as_deref();
        match best.get(&split) {
            Some(b) if b.manifest.min_sdk > a.manifest.min_sdk => {}
            Some(b) if b.manifest.min_sdk == a.manifest.min_sdk => {
                return Err(AppError::internal(format!("same split twice: {}, {}", b.name, a.name)));
            }
            _ => {
                best.insert(split, a);
            }
        }
    }
    if !best.contains_key(&None) {
        let bases = apks.iter().filter(|a| a.manifest.split.is_none());
        let min_api = bases.map(|a| a.manifest.min_sdk).min().unwrap_or(0);
        return Err(AppError::Unsupported { feature: "install".into(), min_api });
    }
    let offered: Vec<&str> = best
        .keys()
        .filter_map(|s| match config(*s) {
            Config::Abi(a) => Some(a),
            _ => None,
        })
        .collect();
    let abi = phone.abis.iter().map(String::as_str).find(|a| offered.contains(a));
    if abi.is_none() && !offered.is_empty() && !phone.abis.is_empty() {
        return Err(AppError::internal(format!(
            "no code for this phone: it runs {}, the app has {}",
            phone.abis.join(", "),
            offered.join(", ")
        )));
    }
    let mut densities: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for s in best.keys() {
        if let Config::Density(module, dpi) = config(*s) {
            densities.entry(module).or_default().push(dpi);
        }
    }
    // The next sharper one, otherwise the sharpest.
    let nearest =
        |all: &[u32], dpi: u32| all.iter().copied().filter(|d| *d >= dpi).min().or(all.iter().copied().max());
    Ok(best
        .into_iter()
        .filter(|(split, _)| match config(*split) {
            Config::Abi(a) => abi.is_none_or(|abi| abi == a),
            Config::Density(module, dpi) => {
                phone.density.is_none_or(|want| nearest(&densities[module], want) == Some(dpi))
            }
            Config::Other => true,
        })
        .map(|(_, a)| a)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    const FIXTURE: &[u8] = include_bytes!("../../testkit/fixtures/testsplit.xapk");

    fn apk(name: &str, split: Option<&str>, min_sdk: u32) -> Apk {
        let manifest = Manifest { package: "com.a".into(), split: split.map(Into::into), min_sdk };
        Apk { name: name.into(), path: name.into(), manifest }
    }

    fn phone(api: u32, abis: &str, density: u32) -> Profile {
        Profile::parse(&format!("{abis}\n{api}\nPhysical density: {density}\n"))
    }

    fn names(apks: &[Apk], p: &Profile) -> Vec<String> {
        let mut n: Vec<_> = select(apks, p).unwrap().into_iter().map(|a| a.name.clone()).collect();
        n.sort();
        n
    }

    fn archive(entries: &[(&str, &[u8])]) -> tempfile::TempPath {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        f.write_all(&w.finish().unwrap().into_inner()).unwrap();
        f.into_temp_path()
    }

    fn fixture(name: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let mut zip = ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
        zip.by_name(name).unwrap().read_to_end(&mut out).unwrap();
        out
    }

    #[test]
    fn reads_the_phone() {
        let out = "arm64-v8a,armeabi-v7a\r\n34\r\nPhysical density: 420\r\nOverride density: 360\r\n";
        let abis = vec!["arm64_v8a".into(), "armeabi_v7a".into()];
        assert_eq!(Profile::parse(out), Profile { api: Some(34), abis, density: Some(360) });
        assert_eq!(Profile::parse(""), Profile::default());
    }

    #[test]
    fn picks_one_abi_and_one_density_per_module() {
        let all = [
            apk("base", None, 23),
            apk("a64", Some("config.arm64_v8a"), 0),
            apk("a32", Some("config.armeabi_v7a"), 0),
            apk("h", Some("config.hdpi"), 0),
            apk("xx", Some("config.xxhdpi"), 0),
            apk("id", Some("config.in"), 0),
            apk("cam", Some("camera"), 0),
            apk("cam64", Some("camera.config.arm64_v8a"), 0),
            apk("camh", Some("camera.config.hdpi"), 0),
        ];
        assert_eq!(
            names(&all, &phone(34, "arm64-v8a,armeabi-v7a", 420)),
            ["a64", "base", "cam", "cam64", "camh", "id", "xx"]
        );
        assert_eq!(names(&all, &phone(34, "armeabi-v7a", 160)), ["a32", "base", "cam", "camh", "h", "id"]);
        assert_eq!(names(&all, &phone(34, "armeabi-v7a", 640)), ["a32", "base", "cam", "camh", "id", "xx"]);
        assert_eq!(names(&all, &Profile::default()).len(), all.len());
        let e = select(&all, &phone(34, "x86", 420)).unwrap_err().to_string();
        assert!(e.contains("x86") && e.contains("arm64_v8a"), "{e}");
    }

    #[test]
    fn picks_the_newest_variant_the_phone_can_run() {
        let all = [apk("base-master", None, 23), apk("base-master_2", None, 29)];
        assert_eq!(names(&all, &phone(34, "", 420)), ["base-master_2"]);
        assert_eq!(names(&all, &phone(28, "", 420)), ["base-master"]);
        let e = select(&all, &phone(22, "", 420)).unwrap_err();
        assert!(matches!(e, AppError::Unsupported { min_api: 23, .. }));
        let twice = [apk("one", None, 23), apk("two", None, 23)];
        assert!(select(&twice, &phone(34, "", 420)).is_err());
    }

    #[test]
    fn ignores_entries_that_are_not_installed() {
        let all = [
            "toc.pb",
            "splits/base-master.apk",
            "standalones/standalone-hdpi.apk",
            "instant/instant-base.apk",
            "__MACOSX/._base.apk",
            "Android/obb/com.a/main.1.com.a.obb",
            "icon.png",
        ];
        assert_eq!(wanted(all.into_iter()), ["splits/base-master.apk", "Android/obb/com.a/main.1.com.a.obb"]);
        assert_eq!(wanted(["standalones/x.apk"].into_iter()), ["standalones/x.apk"]);
    }

    #[test]
    fn opens_archives_and_cleans_up() {
        let path = archive(&[
            ("toc.pb", b"x"),
            ("splits/base-master.apk", &fixture("id.angonan.testsplit.apk")),
            ("splits/base-x86_64.apk", &fixture("config.x86_64.apk")),
            ("Android/obb/id.angonan.testsplit/main.1.obb", b"data"),
        ]);
        let b = Bundle::open(&path).unwrap();
        assert_eq!((b.package.as_str(), b.apks.len()), ("id.angonan.testsplit", 2));
        assert_eq!(b.obbs[0].name, "main.1.obb");
        assert_eq!(std::fs::read(&b.obbs[0].path).unwrap(), b"data");
        let dir = b.unpacked.as_ref().unwrap().path().to_owned();
        assert!(dir.exists());
        drop(b);
        for _ in 0..100 {
            if !dir.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("unpacked files left behind");
    }

    #[test]
    fn refuses_unusable_archives() {
        let why = |entries: &[(&str, &[u8])]| match Bundle::open(&archive(entries)) {
            Ok(_) => panic!("accepted"),
            Err(e) => e.to_string(),
        };
        let base = fixture("id.angonan.testsplit.apk");
        let other = include_bytes!("../../testkit/fixtures/testapp.apk");
        assert!(why(&[("readme.txt", b"x")]).contains("no APK"));
        assert!(why(&[("a.apk", b"x")]).contains("a.apk"));
        assert!(why(&[("a.apk", &fixture("config.x86_64.apk"))]).contains("base APK"));
        assert!(why(&[("a.apk", &base), ("b.apk", other)]).contains("more than one app"));
        assert!(why(&[("a.apk", &base), ("$(id).obb", b"x")]).contains("OBB name"));
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), b"encrypted").unwrap();
        assert!(Bundle::open(f.path()).is_err());
    }

    #[test]
    fn accepts_an_apk_under_another_name() {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), fixture("id.angonan.testsplit.apk")).unwrap();
        let b = Bundle::open(f.path()).unwrap();
        assert_eq!((b.apks.len(), b.unpacked.is_none()), (1, true));
        drop(b);
        assert!(f.path().exists(), "the original is not ours to remove");
    }
}
