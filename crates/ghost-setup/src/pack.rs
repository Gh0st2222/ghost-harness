//! What the installer carries: one compressed stream of files, kept as a resource of the program itself.

use anyhow::{bail, ensure, Context};
use lzma_rust2::{filter::FilterType, CheckType, XzOptions, XzReader, XzWriter};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::LibraryLoader::*;

const NAME: PCWSTR = w!("GHOST");
/// RT_RCDATA
const KIND: PCWSTR = PCWSTR(10 as *const u16);

/// Each file is its path, its size and its bytes. The number of files and the sum of their sizes come first.
pub fn squeeze(files: &[(String, PathBuf)]) -> anyhow::Result<Vec<u8>> {
    let mut o = XzOptions::with_preset(9);
    o.set_check_sum_type(CheckType::Sha256);
    // Programs become smaller when their jumps are written the same way everywhere.
    o.prepend_pre_filter(FilterType::BcjX86, 0);
    let mut z = XzWriter::new(vec![], o)?;
    let sizes = files.iter().map(|(_, p)| Ok(std::fs::metadata(p).with_context(|| p.display().to_string())?.len())).collect::<anyhow::Result<Vec<_>>>()?;
    z.write_all(&(files.len() as u32).to_le_bytes())?;
    z.write_all(&sizes.iter().sum::<u64>().to_le_bytes())?;
    for ((name, path), size) in files.iter().zip(sizes) {
        z.write_all(&(name.len() as u32).to_le_bytes())?;
        z.write_all(name.as_bytes())?;
        z.write_all(&size.to_le_bytes())?;
        let n = std::io::copy(&mut std::fs::File::open(path)?, &mut z)?;
        ensure!(n == size, "{} changed while it was read", path.display());
    }
    Ok(z.finish()?)
}

/// Writes the files below `to`. `step` hears the part that is done, and ends it by saying false.
pub fn unpack(data: &[u8], to: &Path, step: &mut dyn FnMut(f32, &str) -> bool) -> anyhow::Result<Vec<String>> {
    let mut z = XzReader::new(data, false);
    let mut four = [0u8; 4];
    let mut eight = [0u8; 8];
    z.read_exact(&mut four)?;
    let count = u32::from_le_bytes(four);
    z.read_exact(&mut eight)?;
    let all = u64::from_le_bytes(eight).max(1);
    let (mut done, mut names, mut buf) = (0u64, vec![], vec![0u8; 256 * 1024]);
    for _ in 0..count {
        z.read_exact(&mut four)?;
        let len = u32::from_le_bytes(four) as usize;
        ensure!(len < 1000, "The installer is damaged. Download it again.");
        let mut name = vec![0; len];
        z.read_exact(&mut name)?;
        let name = String::from_utf8(name)?;
        let rel = Path::new(&name);
        ensure!(rel.components().all(|c| matches!(c, Component::Normal(_))) && !name.contains(':'), "The installer holds a file with a bad name.");
        z.read_exact(&mut eight)?;
        let mut left = u64::from_le_bytes(eight);
        let path = to.join(rel);
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut f = std::fs::File::create(&path).with_context(|| format!("Can't write {}", path.display()))?;
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            z.read_exact(&mut buf[..n])?;
            f.write_all(&buf[..n]).with_context(|| format!("Can't write {}", path.display()))?;
            left -= n as u64;
            done += n as u64;
            if !step(done as f32 / all as f32, &name) {
                bail!(Cancelled);
            }
        }
        names.push(name);
    }
    // Reading to the end is what checks the whole.
    ensure!(z.read(&mut buf)? == 0, "The installer is damaged. Download it again.");
    Ok(names)
}

#[derive(Debug)]
pub struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Nothing was changed.")
    }
}
impl std::error::Error for Cancelled {}

/// What this program carries. The uninstaller carries nothing.
pub fn carried() -> Option<&'static [u8]> {
    unsafe {
        let at = FindResourceW(None, NAME, KIND);
        if at.is_invalid() {
            return None;
        }
        let size = SizeofResource(None, at) as usize;
        let p = LockResource(LoadResource(None, at).ok()?);
        (!p.is_null() && size > 0).then(|| std::slice::from_raw_parts(p as *const u8, size))
    }
}

/// Builds the installer: a copy of `stub` with the files inside. Folders are taken whole.
pub fn build(stub: &Path, out: &Path, parts: &[(String, PathBuf)]) -> anyhow::Result<()> {
    let mut files = vec![];
    for (name, path) in parts {
        collect(name, path, &mut files)?;
    }
    files.push(("uninstall.exe".into(), stub.into()));
    // Alike things next to each other compress better.
    files.sort_by_key(|(n, _)| (Path::new(n).extension().map(|e| e.to_ascii_lowercase()), n.clone()));
    let data = squeeze(&files)?;
    std::fs::create_dir_all(out.parent().unwrap())?;
    std::fs::copy(stub, out)?;
    unsafe {
        let h = BeginUpdateResourceW(&HSTRING::from(out), false)?;
        UpdateResourceW(h, KIND, NAME, 0, Some(data.as_ptr() as *const _), data.len() as u32)?;
        EndUpdateResourceW(h, false)?;
    }
    println!("{}: {} files, {:.1} MB", out.display(), files.len(), std::fs::metadata(out)?.len() as f64 / 1e6);
    Ok(())
}

/// Blood builds console programs without an icon. Windows opens a black window for those.
pub fn dress(to: &Path, from: &Path) -> anyhow::Result<()> {
    let mut b = std::fs::read(to).with_context(|| to.display().to_string())?;
    let pe = b.get(0x3C..0x40).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize).context("This is no program.")?;
    ensure!(b.get(pe..pe + 4) == Some(b"PE\0\0"), "This is no program.");
    b[pe + 24 + 68] = 2;
    std::fs::write(to, b)?;
    let kind = |n: usize| PCWSTR(n as *const u16);
    unsafe {
        let m = LoadLibraryExW(&HSTRING::from(from), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE)?;
        let read = |k: usize, id: PCWSTR| -> Option<Vec<u8>> {
            let r = FindResourceW(Some(m), id, kind(k));
            let size = SizeofResource(Some(m), r) as usize;
            let p = LockResource(LoadResource(Some(m), r).ok()?) as *const u8;
            (!p.is_null() && size > 0).then(|| std::slice::from_raw_parts(p, size).to_vec())
        };
        unsafe extern "system" fn first(_: windows::Win32::Foundation::HMODULE, _: PCWSTR, name: PCWSTR, to: isize) -> windows::core::BOOL {
            unsafe { *(to as *mut usize) = name.0 as usize };
            false.into()
        }
        let mut group = 0usize;
        let _ = EnumResourceNamesW(Some(m), kind(14), Some(first), &mut group as *mut _ as isize);
        let icons = read(14, kind(group)).context("The other program has no icon.")?;
        let mut all = vec![(14, 1, icons.clone())];
        // Each picture of the icon is 14 bytes in the list, and its number is the last two of them.
        for e in icons[6..].chunks_exact(14) {
            let id = u16::from_le_bytes([e[12], e[13]]) as usize;
            all.push((3, id, read(3, kind(id)).context("A picture of the icon is missing.")?));
        }
        if let Some(v) = read(16, kind(1)) {
            all.push((16, 1, v));
        }
        let _ = windows::Win32::Foundation::FreeLibrary(m);
        let h = BeginUpdateResourceW(&HSTRING::from(to), false)?;
        for (k, id, data) in &all {
            UpdateResourceW(h, kind(*k), kind(*id), 1033, Some(data.as_ptr() as *const _), data.len() as u32)?;
        }
        EndUpdateResourceW(h, false)?;
    }
    Ok(())
}

fn collect(name: &str, path: &Path, files: &mut Vec<(String, PathBuf)>) -> anyhow::Result<()> {
    if !path.is_dir() {
        files.push((name.into(), path.into()));
        return Ok(());
    }
    for e in std::fs::read_dir(path).with_context(|| path.display().to_string())? {
        let e = e?;
        let n = e.file_name().to_string_lossy().into_owned();
        if n != "__pycache__" {
            collect(&format!("{name}\\{n}"), &e.path(), files)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_out_as_they_went_in() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let big: Vec<u8> = (0..900_000u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect();
        for (n, d) in [("app.exe", &big[..]), ("guides\\größe\\a.md", b"hello"), ("empty.txt", b"")] {
            let p = a.path().join(n);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, d).unwrap();
        }
        let mut files = vec![];
        collect("x", a.path(), &mut files).unwrap();
        let data = squeeze(&files).unwrap();
        let mut last = 0.0;
        let names = unpack(&data, b.path(), &mut |p, _| {
            assert!(p >= last);
            last = p;
            true
        })
        .unwrap();
        assert_eq!((names.len(), last), (3, 1.0));
        assert_eq!(std::fs::read(b.path().join("x\\app.exe")).unwrap(), big);
        assert_eq!(std::fs::read(b.path().join("x\\guides\\größe\\a.md")).unwrap(), b"hello");
        assert_eq!(std::fs::read(b.path().join("x\\empty.txt")).unwrap(), b"");

        // One wrong byte is noticed, and so is an end that is missing.
        let mut bad = data.clone();
        let at = bad.len() / 2;
        bad[at] ^= 1;
        assert!(unpack(&bad, b.path(), &mut |_, _| true).is_err());
        assert!(unpack(&data[..data.len() - 40], b.path(), &mut |_, _| true).is_err());
        assert!(unpack(&data, b.path(), &mut |_, _| false).unwrap_err().is::<Cancelled>());
    }

    #[test]
    fn stays_in_its_folder() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("f");
        std::fs::write(&f, "x").unwrap();
        for bad in ["..\\up.txt", "C:\\abs.txt", "a\\..\\..\\b", "a:stream"] {
            let data = squeeze(&[(bad.into(), f.clone())]).unwrap();
            assert!(unpack(&data, &t.path().join("in"), &mut |_, _| true).is_err(), "{bad}");
        }
    }
}
