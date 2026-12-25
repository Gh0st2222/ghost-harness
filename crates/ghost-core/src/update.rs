//! New versions of Ghost, from its page on GitHub.

use crate::util;
use anyhow::{bail, ensure, Context};
use futures_util::StreamExt;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const REPO: &str = "Gh0st2222/ghost-harness";
/// Far more than an installer needs.
const LARGEST: u64 = 400_000_000;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Found {
    pub version: String,
    /// What's new, in Markdown.
    pub notes: String,
    pub page: String,
    pub size: u64,
    #[serde(skip)]
    pub file: String,
    #[serde(skip)]
    pub url: String,
    #[serde(skip)]
    pub sha256: String,
}

/// Where to ask. The tests have a stand-in.
fn place() -> (String, String) {
    match std::env::var("GHOST_UPDATES") {
        Ok(u) => (format!("{u}/releases/latest"), u),
        Err(_) => (format!("https://api.github.com/repos/{REPO}/releases/latest"), format!("https://github.com/{REPO}/releases/download/")),
    }
}

fn client() -> anyhow::Result<reqwest::Client> {
    let c = reqwest::Client::builder().user_agent(concat!("ghost-harness/", env!("CARGO_PKG_VERSION"))).connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30));
    // A stand-in has no certificate. Everything else has to be encrypted all the way.
    Ok(c.https_only(std::env::var_os("GHOST_UPDATES").is_none()).build()?)
}

fn numbers(v: &str) -> Option<Vec<u32>> {
    v.trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect::<Option<Vec<_>>>().filter(|n| n.len() == 3)
}

/// The version after `now`, if this release is one that can be installed.
fn read(r: &Value, now: &str, from: &str) -> anyhow::Result<Option<Found>> {
    let tag = r["tag_name"].as_str().context("GitHub's answer has no version")?;
    let (Some(new), Some(old)) = (numbers(tag), numbers(now)) else { return Ok(None) };
    if new <= old || r["draft"] == true || r["prerelease"] == true {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v').to_string();
    let name = format!("Ghost_{version}_x64-setup.exe");
    // It may still be on its way up. The next look finds it.
    let Some(a) = r["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name.as_str()) else { return Ok(None) };
    let url = a["browser_download_url"].as_str().unwrap_or("").to_string();
    ensure!(url.starts_with(from), "The new version isn't on Ghost's own page, so it was left alone");
    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|h| h.len() == 64).context("GitHub gives no checksum for the new version")?.to_lowercase();
    let size = a["size"].as_u64().unwrap_or(0);
    ensure!((1..LARGEST).contains(&size), "The new version has an impossible size");
    Ok(Some(Found { version, notes: util::clip(r["body"].as_str().unwrap_or(""), 20_000), page: r["html_url"].as_str().unwrap_or("").into(), size, file: name, url, sha256 }))
}

/// Asks for a version newer than this one.
pub async fn look() -> anyhow::Result<Option<Found>> {
    let (url, from) = place();
    let r = client()?.get(url).header("accept", "application/vnd.github+json").timeout(Duration::from_secs(30)).send().await.map_err(|e| e.without_url()).context("Couldn't reach GitHub")?;
    match r.status().as_u16() {
        200 => read(&r.json().await.context("GitHub's answer can't be read")?, env!("CARGO_PKG_VERSION"), &from),
        403 | 429 => bail!("GitHub asks for a pause. Try again in an hour"),
        s => bail!("GitHub answered with error {s}"),
    }
}

fn folder() -> PathBuf {
    util::home().join("updates")
}

/// Whether this is, byte for byte, the file GitHub describes.
pub fn matches(file: &Path, f: &Found) -> bool {
    let Ok(mut r) = std::fs::File::open(file) else { return false };
    let mut h = Sha256::new();
    std::io::copy(&mut r, &mut h).is_ok() && format!("{:x}", h.finalize()) == f.sha256
}

/// Downloads the installer, or takes the one from last time. `step` hears how many bytes there are.
pub async fn fetch(f: &Found, mut step: impl FnMut(u64)) -> anyhow::Result<PathBuf> {
    let to = folder().join(&f.file);
    if matches(&to, f) {
        return Ok(to);
    }
    std::fs::create_dir_all(folder())?;
    let part = to.with_extension("part");
    let r = client()?.get(&f.url).send().await.map_err(|e| e.without_url()).context("Couldn't reach GitHub")?;
    ensure!(r.status().is_success(), "GitHub answered with error {}", r.status().as_u16());
    let (mut s, mut out, mut n) = (r.bytes_stream(), std::fs::File::create(&part)?, 0u64);
    while let Some(b) = s.next().await {
        let b = b.map_err(|e| e.without_url()).context("The download broke off")?;
        n += b.len() as u64;
        ensure!(n <= f.size, "The download is larger than it should be");
        out.write_all(&b).context("Couldn't save the download")?;
        step(n);
    }
    drop(out);
    if !matches(&part, f) {
        let _ = std::fs::remove_file(&part);
        bail!("The download doesn't match the checksum on GitHub, so it was thrown away");
    }
    std::fs::rename(&part, &to)?;
    Ok(to)
}

/// Installers that did their work.
pub fn sweep() {
    for e in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let v = name.strip_prefix("Ghost_").and_then(|n| n.split('_').next()).and_then(numbers);
        if name.ends_with(".part") || v.is_some_and(|v| Some(v) <= numbers(env!("CARGO_PKG_VERSION"))) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_newer_whole_release_counts() {
        let from = "https://github.com/Gh0st2222/ghost-harness/releases/download/";
        let r = |tag: &str| json!({"tag_name": tag, "body": "New", "html_url": "p", "assets": [
            {"name": "other.zip"},
            {"name": format!("Ghost_{}_x64-setup.exe", tag.trim_start_matches('v')), "size": 9, "browser_download_url": format!("{from}{tag}/x.exe"), "digest": format!("sha256:{}", "A".repeat(64))}]});
        let f = read(&r("v0.10.0"), "0.9.12", from).unwrap().unwrap();
        assert_eq!((f.version.as_str(), f.sha256.as_str(), f.size), ("0.10.0", "a".repeat(64).as_str(), 9));
        for old in ["v0.9.12", "v0.9.2", "nightly", "v1"] {
            assert_eq!(read(&r(old), "0.9.12", from).unwrap(), None, "{old}");
        }
        let change = |k: &str, v: Value| {
            let mut x = r("v1.0.0");
            x[k] = v;
            read(&x, "0.9.12", from)
        };
        assert_eq!(change("prerelease", json!(true)).unwrap(), None);
        assert_eq!(change("assets", json!([])).unwrap(), None);
        for (k, v) in [("browser_download_url", json!("https://example.com/x.exe")), ("digest", Value::Null), ("size", json!(0))] {
            let mut x = r("v1.0.0");
            x["assets"][1][k] = v;
            assert!(read(&x, "0.9.12", from).is_err(), "{k}");
        }
    }

    /// The real page: cargo test -p ghost-core -- --ignored reads_the_real_page
    #[tokio::test]
    #[ignore]
    async fn reads_the_real_page() {
        let (url, from) = place();
        let r: Value = client().unwrap().get(url).send().await.unwrap().json().await.unwrap();
        let f = read(&r, "0.0.1", &from).unwrap().expect("a release with an installer");
        println!("{} {} bytes, {}", f.version, f.size, f.sha256);
        look().await.unwrap();
    }
}
