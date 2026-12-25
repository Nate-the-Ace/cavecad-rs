//! A scans folder on disk: what is in it, one page's bytes, writing a page into it (never replacing
//! anything), and the one rule that keeps a request inside the folder the person chose.

use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Pictures and PDFs: what the Scans panel can show.
const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "svg", "avif", "pdf",
];

/// Photos and clips a cave keeps in its `images/` folder: what phone cameras write, HEIC and MOV included.
const PHOTO_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "webp", "mp4", "mov"];
/// Voice notes a cave keeps in its `audio/` folder: what phones record, and audio files added on the desktop.
const AUDIO_EXTENSIONS: &[&str] = &[
    "m4a", "aac", "mp4", "caf", "wav", "ogg", "opus", "webm", "3gp", "amr", "mp3", "flac",
];

/// Most pages one folder may hold (a guard against pointing at the whole disk).
pub const MAX_FILES: usize = 20_000;

/// One page in the folder.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Path from the folder, with `/` between folders on every system.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
}

fn has_extension(name: &str, list: &[&str]) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.contains(&e.to_ascii_lowercase().as_str()))
}

fn wanted(name: &str) -> bool {
    has_extension(name, EXTENSIONS)
}

/// A photo or clip, or a clip's direction track (`<name>.track.json`) or depth (`<name>.depth`).
fn photo_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    has_extension(name, PHOTO_EXTENSIONS)
        || lower.ends_with(".track.json")
        || lower.ends_with(".depth")
}

fn audio_file(name: &str) -> bool {
    has_extension(name, AUDIO_EXTENSIONS)
}

/// Every page under `root`, at any depth, in path order. Hidden files and folders (a leading dot) and
/// anything that is not a picture or PDF are left out.
pub fn list(root: &Path) -> io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    walk(root, "", &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<Entry>) -> io::Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let kind = item.file_type()?;
        let path = format!("{prefix}{name}");
        if kind.is_dir() {
            walk(&item.path(), &format!("{path}/"), out)?;
        } else if kind.is_file() && wanted(&name) {
            if out.len() >= MAX_FILES {
                return Err(io::Error::other("too many files in that folder"));
            }
            out.push(Entry {
                path,
                size: item.metadata()?.len(),
            });
        }
    }
    Ok(())
}

/// `root` joined with a relative path, but only when the result stays inside `root`: no absolute
/// paths, no `..`, nothing empty. `None` otherwise. (An empty `rel` is the folder itself.)
pub fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    if rel.starts_with(['/', '\\']) || rel.as_bytes().get(1) == Some(&b':') {
        return None; // an absolute path or a drive: not inside the folder
    }
    let mut path = root.to_path_buf();
    for part in rel.split(['/', '\\']).filter(|p| !p.is_empty()) {
        let comp = Path::new(part);
        let mut parts = comp.components();
        match (parts.next(), parts.next()) {
            (Some(Component::Normal(_)), None) => path.push(part),
            _ => return None, // `..`, a drive, a root: not a plain name
        }
    }
    Some(path)
}

/// One file's bytes, when `ok` accepts its name (a scan page, or a photo).
fn read_checked(root: &Path, rel: &str, ok: fn(&str) -> bool, what: &str) -> io::Result<Vec<u8>> {
    let path = safe_join(root, rel)
        .ok_or_else(|| io::Error::other(format!("that path is outside the {what}s folder")))?;
    if !ok(rel) {
        return Err(io::Error::other(format!("that is not a {what}")));
    }
    fs::read(path)
}

/// One page's bytes.
pub fn read(root: &Path, rel: &str) -> io::Result<Vec<u8>> {
    read_checked(root, rel, wanted, "scan")
}

/// The real file of a page to delete: inside `root` with no link on the way (as when writing), a plain file, and a
/// picture or PDF. `None` when there is no such file.
fn page_to_delete(root: &Path, rel: &str) -> io::Result<Option<PathBuf>> {
    let path = safe_join(root, rel)
        .ok_or_else(|| io::Error::other("that path is outside the scans folder"))?;
    if !wanted(rel) {
        return Err(io::Error::other("that is not a scan"));
    }
    let kind = match fs::symlink_metadata(&path) {
        Ok(m) => m.file_type(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !kind.is_file() {
        return Err(io::Error::other("that is not a plain file"));
    }
    let real = path.canonicalize()?;
    if !real.starts_with(root.canonicalize()?) {
        return Err(io::Error::other("that path is outside the scans folder"));
    }
    Ok(Some(path))
}

/// Moves a page to the system Trash (a phone or tablet has none: it is deleted). False when it was not there.
pub fn trash_scan(root: &Path, rel: &str) -> io::Result<bool> {
    let Some(path) = page_to_delete(root, rel)? else {
        return Ok(false);
    };
    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    {
        #[allow(unused_mut)]
        let mut bin = trash::TrashContext::default();
        #[cfg(target_os = "macos")]
        {
            // the system's own call: asking Finder (the library's default) needs a permission and is slow per file
            use trash::macos::{DeleteMethod, TrashContextExtMacos};
            bin.set_delete_method(DeleteMethod::NsFileManager);
        }
        bin.delete(&path).map_err(io::Error::other)?;
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    fs::remove_file(&path)?;
    Ok(true)
}

/// One photo's bytes, from a cave's `images/` folder.
pub fn read_photo(root: &Path, rel: &str) -> io::Result<Vec<u8>> {
    read_checked(root, rel, photo_file, "photo")
}

/// Most other names tried for one page before giving up (`name (2).jpg` … `name (1000).jpg`).
const MAX_TRIES: u32 = 1000;

/// `name (n).ext` (or `name (n)` with no extension).
fn numbered(name: &str, n: u32) -> String {
    match name.rfind('.') {
        Some(dot) if dot > 0 => format!("{} ({n}){}", &name[..dot], &name[dot..]),
        _ => format!("{name} ({n})"),
    }
}

/// True when `path` is a plain file (not a link) holding exactly `bytes`.
fn same_bytes(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    let meta = fs::symlink_metadata(path)?;
    Ok(meta.is_file() && meta.len() == bytes.len() as u64 && fs::read(path)? == bytes)
}

/// Puts the finished temporary file at `target` without ever replacing anything there. `false` when
/// something is already at `target`.
fn place(temp: &Path, target: &Path) -> io::Result<bool> {
    match fs::hard_link(temp, target) {
        Ok(()) => {
            fs::remove_file(temp)?; // our own temporary name; the page is at `target`
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        // a drive that cannot link (FAT, some network shares): rename, but only onto nothing
        Err(_) if fs::symlink_metadata(target).is_ok() => Ok(false),
        Err(_) => fs::rename(temp, target).map(|()| true),
    }
}

/// Writes a page into the scans folder `root` at `rel` and gives back the path it went to (from the
/// folder, with `/`). Nothing is ever replaced or deleted: a page already there with the same bytes
/// is left as it is (nothing written), and a different file at that name sends the page to
/// `name (2).ext`, `name (3).ext`, … instead. Missing folders inside `root` are made, but `root`
/// itself must exist (a drive that is not plugged in is never recreated on this disk), and no folder
/// on the way may be a link, so a page can never land outside `root`. The bytes go in through a
/// hidden `.part` file, so a crash never leaves half a page under the real name.
fn write_checked(
    root: &Path,
    rel: &str,
    bytes: &[u8],
    ok: fn(&str) -> bool,
    what: &str,
) -> io::Result<String> {
    let outside = || io::Error::other("that path is outside the scans folder");
    safe_join(root, rel).ok_or_else(outside)?;
    if !ok(rel) {
        return Err(io::Error::other(format!("that is not a {what}")));
    }
    let parts: Vec<&str> = rel.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let (name, dirs) = parts.split_last().ok_or_else(outside)?;
    if name.starts_with('.') {
        return Err(io::Error::other("a page's name cannot start with a dot"));
    }
    if !fs::metadata(root)?.is_dir() {
        return Err(io::Error::other("the scans folder is not there"));
    }
    let mut dir = root.to_path_buf();
    for part in dirs {
        dir.push(part);
        match fs::symlink_metadata(&dir) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Err(io::Error::other(format!("{part} is not a plain folder"))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(&dir)?,
            Err(e) => return Err(e),
        }
    }
    let prefix: String = dirs.iter().map(|d| format!("{d}/")).collect();
    let temp = dir.join(format!(".{name}.{}.part", std::process::id()));
    let mut wrote = false;
    for n in 1..=MAX_TRIES {
        let file = if n == 1 {
            name.to_string()
        } else {
            numbered(name, n)
        };
        let target = dir.join(&file);
        if fs::symlink_metadata(&target).is_ok() {
            if same_bytes(&target, bytes)? {
                if wrote {
                    let _ = fs::remove_file(&temp);
                }
                return Ok(format!("{prefix}{file}"));
            }
            continue;
        }
        if !wrote {
            fs::write(&temp, bytes)?;
            wrote = true;
        }
        match place(&temp, &target) {
            Ok(true) => return Ok(format!("{prefix}{file}")),
            Ok(false) => continue, // something appeared there meanwhile: look again at the next name
            Err(e) => {
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
        }
    }
    if wrote {
        let _ = fs::remove_file(&temp);
    }
    Err(io::Error::other("too many pages with that name"))
}

/// Writes a page into the scans folder `root` (see [`write_checked`]: never replaces anything).
pub fn write(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    write_checked(root, rel, bytes, wanted, "scan")
}

/// Writes a photo into a cave's `images/` folder `root`, never replacing anything. `images/` is made when the cave folder
/// holding it exists (a cave made before it had one); a cave folder that is not there is never made.
pub fn write_photo(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    if !root.exists() && root.parent().is_some_and(Path::is_dir) {
        fs::create_dir(root)?;
    }
    write_checked(root, rel, bytes, photo_file, "photo")
}

/// A LiDAR shot from CaveCAD Capture (retired 2026-12-12): a `.cvcap` file, still written when a cave carries one.
fn lidar_file(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cvcap"))
}

/// Writes a LiDAR shot into a cave's `lidar/` folder `root`, never replacing anything (see [`write_checked`]). `lidar/`
/// is made when the cave folder holding it exists; a cave folder that is not there is never made.
pub fn write_lidar(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    if !root.exists() && root.parent().is_some_and(Path::is_dir) {
        fs::create_dir(root)?;
    }
    write_checked(root, rel, bytes, lidar_file, "LiDAR shot")
}

/// The entry names of a zip, read from its central directory (nothing is unpacked). `None` when it is not a zip this can
/// read (no end-of-central-directory record, or one that points outside the file).
pub fn zip_names(bytes: &[u8]) -> Option<Vec<String>> {
    const EOCD: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
    const CEN: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];
    let u16_at = |at: usize| -> Option<usize> {
        Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as usize)
    };
    let u32_at = |at: usize| -> Option<usize> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    // the record is at least 22 bytes from the end, with up to 64 KiB of comment after it
    let lowest = bytes.len().saturating_sub(22 + 0xffff);
    let end = (lowest..=bytes.len().checked_sub(22)?)
        .rev()
        .find(|&i| bytes[i..i + 4] == EOCD)?;
    let count = u16_at(end + 10)?;
    let mut at = u32_at(end + 16)?;
    let mut names = Vec::with_capacity(count);
    for _ in 0..count {
        if bytes.get(at..at + 4)? != CEN {
            return None;
        }
        let name_len = u16_at(at + 28)?;
        let extra = u16_at(at + 30)?;
        let comment = u16_at(at + 32)?;
        let name = bytes.get(at + 46..at + 46 + name_len)?;
        names.push(String::from_utf8_lossy(name).into_owned());
        at += 46 + name_len + extra + comment;
    }
    Some(names)
}

/// True when a zip holds a `handoff.json` (at its top or in its one folder): a sync file, not some other zip.
pub fn is_sync_zip(bytes: &[u8]) -> bool {
    zip_names(bytes).is_some_and(|names| {
        names.iter().any(|n| {
            n == "handoff.json" || (n.ends_with("/handoff.json") && n.matches('/').count() == 1)
        })
    })
}

/// The path as the file system has it (links and `..` resolved), or as given when it cannot be resolved.
fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Whether the sync file at `path` may be offered for deletion: a plain `.zip` file (not a folder, not a link) that holds
/// a `handoff.json`; not one of `protected` (each shelf cave's home file and folder) nor inside a protected folder; and
/// not inside any cave folder (a folder holding a cave file, at any level above it). An error says why not.
pub fn sync_file_deletable(path: &Path, protected: &[PathBuf]) -> io::Result<()> {
    let named = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    if !named {
        return Err(io::Error::other("only a .zip sync file is deleted"));
    }
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::other("that is not a plain file"));
    }
    let me = real(path);
    for p in protected {
        let p = real(p);
        if me == p || me.starts_with(&p) {
            return Err(io::Error::other("that file belongs to a cave on the shelf"));
        }
    }
    for dir in me.ancestors().skip(1) {
        let Ok(items) = fs::read_dir(dir) else {
            continue;
        };
        let in_cave = items.flatten().any(|i| {
            let name = i.file_name().to_string_lossy().into_owned();
            cave_folder::is_cave_file(&name) && i.file_type().is_ok_and(|t| t.is_file())
        });
        if in_cave {
            return Err(io::Error::other("that file is inside a cave's folder"));
        }
    }
    if !is_sync_zip(&fs::read(path)?) {
        return Err(io::Error::other(
            "that zip is not a sync file (it has no handoff.json)",
        ));
    }
    Ok(())
}

/// Deletes a sync file the person picked in the app's own open dialog, after they said so, only when
/// [`sync_file_deletable`] allows it.
pub fn delete_sync_file(path: &Path, protected: &[PathBuf]) -> io::Result<()> {
    sync_file_deletable(path, protected)?;
    fs::remove_file(path)
}

/// One voice note's recording, from a cave's `audio/` folder.
pub fn read_audio(root: &Path, rel: &str) -> io::Result<Vec<u8>> {
    read_checked(root, rel, audio_file, "recording")
}

/// Writes a voice note's recording into a cave's `audio/` folder `root`, never replacing anything (as `write_checked`).
/// `audio/` is made when the cave folder holding it exists (a cave made before it had one); a cave folder that is not
/// there is never made.
pub fn write_audio(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    if !root.exists() && root.parent().is_some_and(Path::is_dir) {
        fs::create_dir(root)?;
    }
    write_checked(root, rel, bytes, audio_file, "recording")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(tag: &str) -> PathBuf {
        // each test its own folder: tests run at the same time
        let root = std::env::temp_dir().join(format!("cavecad-files-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("2024 Scans/Team A")).unwrap();
        fs::create_dir_all(root.join(".hidden")).unwrap();
        fs::write(root.join("cover.JPG"), b"jpg").unwrap();
        fs::write(root.join("notes.txt"), b"no").unwrap();
        fs::write(root.join(".DS_Store"), b"no").unwrap();
        fs::write(root.join(".hidden/p.png"), b"no").unwrap();
        fs::write(root.join("2024 Scans/p2.png"), b"22").unwrap();
        fs::write(root.join("2024 Scans/Team A/p1.pdf"), b"pdf!").unwrap();
        root
    }

    #[test]
    fn writes_and_reads_a_photo_in_images_heic_included() {
        let cave = tree("photo");
        let images = cave.join("images");
        let name = "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.heic";
        assert_eq!(write_photo(&images, name, b"heic").unwrap(), name);
        assert_eq!(read_photo(&images, name).unwrap(), b"heic");
        assert_eq!(
            write_photo(&images, "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.mov", b"clip").unwrap(),
            "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.mov",
            "a clip too"
        );
        assert_eq!(
            write_photo(&images, "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.track.json", b"{}").unwrap(),
            "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.track.json",
            "a clip's direction track"
        );
        assert!(
            write_photo(&images, "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.depth", b"CCDEPTH1").is_ok(),
            "a clip's depth"
        );
        assert!(
            write_photo(&images, "notes.txt", b"x").is_err(),
            "not a photo"
        );
        assert!(
            write_photo(&images, "../out.jpg", b"x").is_err(),
            "outside the folder"
        );
        assert!(
            write_photo(&cave.join("gone/images"), "a.jpg", b"x").is_err(),
            "a cave folder that is not there is never made"
        );
        assert!(!cave.join("gone").exists());
        assert!(
            read(&images, name).is_err(),
            "a HEIC photo is not a scan page"
        );
        let _ = fs::remove_dir_all(cave);
    }

    #[test]
    fn lists_pictures_and_pdfs_at_every_depth_with_slashes() {
        let root = tree("list");
        let got: Vec<_> = list(&root)
            .unwrap()
            .into_iter()
            .map(|e| (e.path, e.size))
            .collect();
        assert_eq!(
            got,
            [
                ("2024 Scans/Team A/p1.pdf".to_string(), 4),
                ("2024 Scans/p2.png".to_string(), 2),
                ("cover.JPG".to_string(), 3),
            ]
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_request_can_never_leave_the_folder() {
        let root = Path::new("/scans");
        assert_eq!(
            safe_join(root, "a/b.png"),
            Some(PathBuf::from("/scans/a/b.png"))
        );
        assert_eq!(safe_join(root, ""), Some(PathBuf::from("/scans")));
        assert_eq!(
            safe_join(root, "a\\b.png"),
            Some(PathBuf::from("/scans/a/b.png"))
        );
        for bad in [
            "../x.png",
            "a/../../x.png",
            "/etc/passwd",
            "a/./b.png",
            "..",
        ] {
            assert_eq!(safe_join(root, bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_a_page_and_refuses_anything_else() {
        let root = tree("read");
        assert_eq!(read(&root, "2024 Scans/p2.png").unwrap(), b"22");
        assert!(read(&root, "notes.txt").is_err(), "not a scan");
        assert!(read(&root, "../outside.png").is_err(), "outside the folder");
        assert!(read(&root, "missing.png").is_err());
        let _ = fs::remove_dir_all(root);
    }

    /// Every name in a folder, hidden ones too.
    fn names(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn only_a_plain_page_inside_the_folder_can_be_deleted() {
        let root = tree("delete");
        fs::create_dir_all(root.join("A")).unwrap();
        fs::write(root.join("A/p.png"), b"x").unwrap();
        fs::write(root.join("A/notes.txt"), b"x").unwrap();
        fs::create_dir_all(root.join("dir.png")).unwrap();
        assert_eq!(
            page_to_delete(&root, "A/p.png").unwrap(),
            Some(root.join("A/p.png"))
        );
        assert_eq!(page_to_delete(&root, "A/gone.png").unwrap(), None);
        for bad in ["../p.png", "/etc/p.png", "A/notes.txt", "dir.png", "", "A"] {
            assert!(page_to_delete(&root, bad).is_err(), "{bad}");
        }
        #[cfg(unix)]
        {
            let away = tree("delete-away");
            fs::write(away.join("p.png"), b"theirs").unwrap();
            std::os::unix::fs::symlink(&away, root.join("link")).unwrap();
            assert!(
                page_to_delete(&root, "link/p.png").is_err(),
                "through a link"
            );
            assert!(away.join("p.png").exists());
            let _ = fs::remove_dir_all(away);
        }
        assert!(!trash_scan(&root, "A/gone.png").unwrap());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn writes_a_page_making_its_folders_and_leaves_no_part_file() {
        let root = tree("write");
        assert_eq!(
            write(&root, "Trip 3/Day 1/p1.jpg", b"one").unwrap(),
            "Trip 3/Day 1/p1.jpg"
        );
        assert_eq!(fs::read(root.join("Trip 3/Day 1/p1.jpg")).unwrap(), b"one");
        assert_eq!(names(&root.join("Trip 3/Day 1")), ["p1.jpg"]);
        assert_eq!(
            write(&root, "a\\b.png", b"x").unwrap(),
            "a/b.png",
            "backslashes become slashes"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn the_same_page_again_writes_nothing() {
        let root = tree("same");
        assert_eq!(
            write(&root, "2024 Scans/p2.png", b"22").unwrap(),
            "2024 Scans/p2.png"
        );
        assert_eq!(names(&root.join("2024 Scans")), ["Team A", "p2.png"]);
        assert_eq!(fs::read(root.join("2024 Scans/p2.png")).unwrap(), b"22");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_different_file_at_the_name_is_never_replaced() {
        let root = tree("collide");
        assert_eq!(write(&root, "cover.JPG", b"new").unwrap(), "cover (2).JPG");
        assert_eq!(fs::read(root.join("cover.JPG")).unwrap(), b"jpg", "kept");
        assert_eq!(fs::read(root.join("cover (2).JPG")).unwrap(), b"new");
        assert_eq!(
            write(&root, "cover.JPG", b"newer").unwrap(),
            "cover (3).JPG"
        );
        // adding the second one again finds it where it went: nothing new
        assert_eq!(write(&root, "cover.JPG", b"new").unwrap(), "cover (2).JPG");
        assert_eq!(
            names(&root)
                .into_iter()
                .filter(|n| n.starts_with("cover"))
                .collect::<Vec<_>>(),
            ["cover (2).JPG", "cover (3).JPG", "cover.JPG"]
        );
        assert!(!names(&root).iter().any(|n| n.ends_with(".part")));
        assert_eq!(numbered("scan", 2), "scan (2)");
        assert_eq!(numbered("a.b.png", 4), "a.b (4).png");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_folder_at_the_page_name_is_left_alone() {
        let root = tree("dir");
        fs::create_dir_all(root.join("p.png")).unwrap();
        assert_eq!(write(&root, "p.png", b"x").unwrap(), "p (2).png");
        assert!(root.join("p.png").is_dir());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_what_is_not_a_page_inside_the_folder() {
        let root = tree("refuse");
        for bad in [
            "../out.png",
            "a/../../out.png",
            "/etc/x.png",
            "C:/x.png",
            "a/./b.png",
            "notes.txt",
            "",
            ".hidden.png",
            "a/.p.png",
        ] {
            assert!(write(&root, bad, b"x").is_err(), "{bad}");
        }
        assert!(
            write(&root.join("not here"), "p.png", b"x").is_err(),
            "the folder must exist"
        );
        assert!(!root.join("not here").exists(), "and is never made");
        assert!(!root.parent().unwrap().join("out.png").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn never_writes_through_a_link_out_of_the_folder() {
        use std::os::unix::fs::symlink;
        let root = tree("link");
        let away = std::env::temp_dir().join(format!("cavecad-files-away-{}", std::process::id()));
        let _ = fs::remove_dir_all(&away);
        fs::create_dir_all(&away).unwrap();
        fs::write(away.join("p.png"), b"theirs").unwrap();
        symlink(&away, root.join("elsewhere")).unwrap();
        assert!(write(&root, "elsewhere/p.png", b"x").is_err());
        assert!(write(&root, "elsewhere/new/q.png", b"x").is_err());
        assert_eq!(names(&away), ["p.png"], "nothing landed outside");
        // a link at the page's own name is not followed: the page goes beside it
        symlink(away.join("p.png"), root.join("linked.png")).unwrap();
        assert_eq!(
            write(&root, "linked.png", b"theirs").unwrap(),
            "linked (2).png"
        );
        assert_eq!(fs::read(away.join("p.png")).unwrap(), b"theirs");
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(away);
    }

    #[test]
    fn writes_and_reads_a_voice_note_in_audio() {
        let cave = tree("voice");
        let audio = cave.join("audio");
        let name = "01J9Z8Q4V6W2X3Y4Z5A6B7C83K.m4a";
        assert_eq!(write_audio(&audio, name, b"m4a").unwrap(), name);
        assert_eq!(read_audio(&audio, name).unwrap(), b"m4a");
        assert_eq!(
            write_audio(&audio, name, b"m4a").unwrap(),
            name,
            "the same bytes: left as they are"
        );
        assert_ne!(
            write_audio(&audio, name, b"other").unwrap(),
            name,
            "a different file never replaces it"
        );
        assert!(
            write_audio(&audio, "notes.txt", b"x").is_err(),
            "not a recording"
        );
        assert!(
            write_audio(&audio, "../out.m4a", b"x").is_err(),
            "outside the folder"
        );
        assert!(
            write_audio(&cave.join("gone/audio"), "a.m4a", b"x").is_err(),
            "a cave folder that is not there is never made"
        );
        assert!(!cave.join("gone").exists());
        assert!(
            read(&audio, name).is_err(),
            "a recording is not a scan page"
        );
        let _ = fs::remove_dir_all(cave);
    }

    #[test]
    fn lidar_shots_are_written_and_nothing_else() {
        let root = tree("lidar");
        let lidar = root.join("lidar");
        assert_eq!(
            write_lidar(&lidar, "s1.cvcap", b"shot").unwrap(),
            "s1.cvcap"
        );
        assert_eq!(
            write_lidar(&lidar, "s1.cvcap", b"shot").unwrap(),
            "s1.cvcap",
            "the same bytes are left"
        );
        assert_eq!(
            write_lidar(&lidar, "s1.cvcap", b"other").unwrap(),
            "s1 (2).cvcap",
            "never replaced"
        );
        assert_eq!(fs::read(lidar.join("s1.cvcap")).unwrap(), b"shot");
        assert!(
            write_lidar(&lidar, "notes.txt", b"x").is_err(),
            "not a LiDAR shot"
        );
        assert!(
            write_lidar(&lidar, "../s.cvcap", b"x").is_err(),
            "outside the folder"
        );
        assert!(
            write_lidar(&root.join("gone/lidar"), "s.cvcap", b"x").is_err(),
            "a cave folder that is not there is never made"
        );
        let _ = fs::remove_dir_all(root);
    }

    /// A stored (not compressed) zip of these named entries, enough for `zip_names`.
    fn tiny_zip(names: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for n in names {
            let at = out.len() as u32;
            out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
            out.extend_from_slice(&[0; 22]);
            out.extend_from_slice(&(n.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(n.as_bytes());
            central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
            central.extend_from_slice(&[0; 24]);
            central.extend_from_slice(&(n.len() as u16).to_le_bytes());
            central.extend_from_slice(&[0; 12]);
            central.extend_from_slice(&at.to_le_bytes());
            central.extend_from_slice(n.as_bytes());
        }
        let start = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0]);
        out.extend_from_slice(&(names.len() as u16).to_le_bytes());
        out.extend_from_slice(&(names.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&start.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn a_sync_zip_is_one_with_a_handoff() {
        let names = zip_names(&tiny_zip(&["Pit/Pit.cavecad", "Pit/handoff.json"])).unwrap();
        assert_eq!(names, vec!["Pit/Pit.cavecad", "Pit/handoff.json"]);
        assert!(is_sync_zip(&tiny_zip(&[
            "Pit/Pit.cavecad",
            "Pit/handoff.json"
        ])));
        assert!(is_sync_zip(&tiny_zip(&["handoff.json"])));
        assert!(
            !is_sync_zip(&tiny_zip(&["Pit/Pit.cavecad", "Pit/scans/x.png"])),
            "a project zip with no handoff"
        );
        assert!(
            !is_sync_zip(&tiny_zip(&["a/b/handoff.json"])),
            "a handoff buried deeper is not the sync file's"
        );
        assert!(!is_sync_zip(b"not a zip at all"));
        assert!(zip_names(&[]).is_none());
    }

    #[test]
    fn only_a_picked_sync_file_is_deleted() {
        let root = tree("syncdel");
        let sync = tiny_zip(&["Pit/Pit.cavecad", "Pit/handoff.json"]);
        let zip = root.join("Pit sync (from Phone).zip");
        fs::write(&zip, &sync).unwrap();
        delete_sync_file(&zip, &[]).unwrap();
        assert!(!zip.exists());
        assert!(
            delete_sync_file(&root.join("cover.JPG"), &[]).is_err(),
            "only a .zip"
        );
        assert!(root.join("cover.JPG").exists());
        let other = root.join("photos.zip");
        fs::write(&other, tiny_zip(&["a.jpg"])).unwrap();
        assert!(
            delete_sync_file(&other, &[]).is_err(),
            "never a zip that is not a sync file"
        );
        assert!(other.exists());
        fs::create_dir(root.join("folder.zip")).unwrap();
        assert!(
            delete_sync_file(&root.join("folder.zip"), &[]).is_err(),
            "never a folder"
        );
        #[cfg(unix)]
        {
            let target = root.join("real.zip");
            fs::write(&target, &sync).unwrap();
            std::os::unix::fs::symlink(&target, root.join("link.zip")).unwrap();
            assert!(
                delete_sync_file(&root.join("link.zip"), &[]).is_err(),
                "never through a link"
            );
            assert!(target.exists());
        }
        assert!(delete_sync_file(&root.join("gone.zip"), &[]).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_caves_own_files_are_never_deleted() {
        let root = tree("syncdel-cave");
        let sync = tiny_zip(&["Pit/Pit.cavecad", "Pit/handoff.json"]);
        // never a cave file, even one holding a sync file's contents
        let loose = root.join("loose");
        fs::create_dir_all(&loose).unwrap();
        let named_cave = loose.join("cave.cavecad");
        fs::write(&named_cave, &sync).unwrap();
        assert!(
            delete_sync_file(&named_cave, &[]).is_err(),
            "never a .cavecad"
        );
        // a shelf cave's home file, and anything inside its home folder
        let home = root.join("Home");
        fs::create_dir_all(home.join("exports")).unwrap();
        let in_home = home.join("exports").join("Pit sync.zip");
        fs::write(&in_home, &sync).unwrap();
        assert!(
            delete_sync_file(&in_home, std::slice::from_ref(&home)).is_err(),
            "inside a shelf cave's folder"
        );
        fs::create_dir_all(root.join("hf")).unwrap();
        let home_file = root.join("hf").join("Pit home.zip");
        fs::write(&home_file, &sync).unwrap();
        assert!(
            delete_sync_file(&home_file, std::slice::from_ref(&home_file)).is_err(),
            "a shelf cave's home file"
        );
        assert!(in_home.exists() && home_file.exists());
        // inside any cave folder, at any depth, even one the shelf does not list
        let cave = root.join("Other");
        fs::create_dir_all(cave.join("exports")).unwrap();
        fs::write(cave.join("Other.cavecad"), b"cave").unwrap();
        let deep = cave.join("exports").join("Other sync.zip");
        fs::write(&deep, &sync).unwrap();
        assert!(
            delete_sync_file(&deep, &[]).is_err(),
            "inside a cave folder"
        );
        assert!(deep.exists());
        // a sync file beside nothing of a cave's is deleted
        let free = root.join("Downloads");
        fs::create_dir_all(&free).unwrap();
        let ok = free.join("Pit sync.zip");
        fs::write(&ok, &sync).unwrap();
        delete_sync_file(&ok, std::slice::from_ref(&home)).unwrap();
        assert!(!ok.exists());
        let _ = fs::remove_dir_all(root);
    }
}
