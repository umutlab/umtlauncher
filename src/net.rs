//! HTTPS requests and verified parallel downloads.
use anyhow::{Context, Result, bail};
use serde::de::DeserializeOwned;
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

const WORKERS: usize = 24;

pub static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .https_only(true)
        .user_agent(concat!("umtlauncher/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(600)))
        .max_idle_connections(WORKERS * 2)
        .max_idle_connections_per_host(WORKERS)
        .build()
        .into()
});

#[derive(Default)]
pub struct Progress {
    pub label: Mutex<String>,
    pub done: AtomicU64,
    pub total: AtomicU64,
}

impl Progress {
    pub fn step(&self, label: &str) {
        *self.label.lock().unwrap() = label.to_owned();
        self.done.store(0, Relaxed);
        self.total.store(0, Relaxed);
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

pub fn get_json<T: DeserializeOwned>(url: &str) -> Result<T> {
    let mut response = AGENT.get(url).call().with_context(|| url.to_owned())?;
    response.body_mut().with_config().limit(32 << 20).read_json().with_context(|| url.to_owned())
}

/// Joins a path taken from remote metadata, refusing anything that could leave `base`.
pub fn safe_join(base: &Path, relative: &str) -> Result<PathBuf> {
    let path = Path::new(relative);
    let safe =
        !relative.is_empty() && !relative.contains(':') && path.components().all(|c| matches!(c, Component::Normal(_)));
    if !safe {
        bail!("Güvensiz dosya yolu: {relative}");
    }
    Ok(base.join(path))
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let temporary = part_path(path);
    fs::create_dir_all(path.parent().context("üst klasör yok")?)?;
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)?;
    Ok(())
}

fn part_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn file_sha1(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha1::new();
    let mut buffer = vec![0; 64 << 10];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hex(&hash.finalize())),
            n => hash.update(&buffer[..n]),
        }
    }
}

/// Size is enough for a normal start; `verify` also hashes the content and trusts nothing without a hash.
fn is_current(item: &Item, verify: bool) -> bool {
    let Ok(meta) = fs::metadata(&item.path) else { return false };
    if !meta.is_file() || item.size.is_some_and(|s| s != meta.len()) {
        return false;
    }
    // Without a size the hash is the only proof that the file is the right one.
    match &item.sha1 {
        Some(expected) if verify || item.size.is_none() => {
            file_sha1(&item.path).is_ok_and(|actual| actual.eq_ignore_ascii_case(expected))
        }
        None => !verify,
        _ => true,
    }
}

fn download(item: &Item, progress: &Progress) -> Result<()> {
    fs::create_dir_all(item.path.parent().context("üst klasör yok")?)?;
    let temporary = part_path(&item.path);
    let response = AGENT.get(&item.url).call()?;
    let mut reader = response.into_body().into_reader();
    let mut file = File::create(&temporary)?;
    let mut hash = Sha1::new();
    let mut buffer = vec![0; 64 << 10];
    let mut received = 0u64;
    let result = (|| {
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            received += n as u64;
            if item.size.is_some_and(|size| received > size) {
                bail!("beklenenden büyük dosya");
            }
            hash.update(&buffer[..n]);
            file.write_all(&buffer[..n])?;
            progress.done.fetch_add(n as u64, Relaxed);
        }
        if item.size.is_some_and(|size| received != size) {
            bail!("eksik dosya");
        }
        let actual = hex(&hash.finalize());
        if item.sha1.as_ref().is_some_and(|e| !e.eq_ignore_ascii_case(&actual)) {
            bail!("SHA-1 doğrulaması başarısız");
        }
        Ok(())
    })();
    drop(file);
    if let Err(error) = result {
        let _ = fs::remove_file(&temporary);
        progress.done.fetch_sub(received, Relaxed);
        return Err(error);
    }
    fs::rename(&temporary, &item.path)?;
    Ok(())
}

pub fn fetch(item: Item, verify: bool, progress: &Progress) -> Result<()> {
    fetch_all(vec![item], verify, progress)
}

/// Downloads everything that is missing or damaged. The first failure stops the rest.
pub fn fetch_all(mut items: Vec<Item>, verify: bool, progress: &Progress) -> Result<()> {
    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.path.clone()));
    let missing = Mutex::new(Vec::new());
    parallel(&items, |item| {
        if !is_current(item, verify) {
            missing.lock().unwrap().push(item.clone());
        }
        Ok(())
    })?;
    let missing = missing.into_inner().unwrap();
    progress.total.fetch_add(missing.iter().filter_map(|i| i.size).sum(), Relaxed);
    parallel(&missing, |item| {
        let mut attempt = 1;
        loop {
            match download(item, progress) {
                Ok(()) => return Ok(()),
                Err(_) if attempt < 3 => {
                    std::thread::sleep(Duration::from_millis(400 * attempt));
                    attempt += 1;
                }
                Err(error) => return Err(error).with_context(|| format!("İndirilemedi: {}", item.url)),
            }
        }
    })
}

fn parallel<T: Sync>(items: &[T], work: impl Fn(&T) -> Result<()> + Sync) -> Result<()> {
    let next = AtomicUsize::new(0);
    let failure = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(items.len()) {
            scope.spawn(|| {
                while failure.lock().unwrap().is_none() {
                    let Some(item) = items.get(next.fetch_add(1, Relaxed)) else { break };
                    if let Err(error) = work(item) {
                        failure.lock().unwrap().get_or_insert(error);
                    }
                }
            });
        }
    });
    failure.into_inner().unwrap().map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_paths_cannot_escape() {
        let base = Path::new("C:\\game");
        assert!(safe_join(base, "org/lwjgl/a.jar").is_ok());
        for bad in ["", "../x", "a/../../x", "/x", "C:/x", "a:stream", "\\\\host\\x", "a\\..\\..\\x"] {
            assert!(safe_join(base, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn damaged_file_is_not_current() {
        let path = std::env::temp_dir().join(format!("umt-net-{}", std::process::id()));
        fs::write(&path, b"abc").unwrap();
        let mut item = Item {
            url: String::new(),
            path: path.clone(),
            sha1: Some("a9993e364706816aba3e25717850c26c9cd0d89d".into()),
            size: Some(3),
        };
        assert!(is_current(&item, true));
        fs::write(&path, b"abd").unwrap();
        assert!(is_current(&item, false));
        assert!(!is_current(&item, true));
        item.size = None;
        assert!(!is_current(&item, false));
        fs::remove_file(path).unwrap();
    }
}
