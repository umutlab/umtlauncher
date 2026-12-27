#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod config;
mod game;
mod mods;
mod net;
mod ui;

use anyhow::{Context, Result, bail};
use std::path::PathBuf;
use std::process::ExitCode;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

fn main() -> ExitCode {
    trust_system_opengl();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let window = arguments.is_empty();
    if !window {
        // A windowed program has no console of its own to report errors in.
        // SAFETY: takes no pointers; failure only means that there is no parent console.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let result = config::data_root().and_then(|root| if window { ui::run(root) } else { play(root, &arguments) });
    let Err(error) = result else { return ExitCode::SUCCESS };
    if window {
        show_error(&format!("UMTLAUNCHER açılamadı.\n\n{error:#}"));
    } else {
        eprintln!("{error:#}");
    }
    ExitCode::FAILURE
}

/// Starts a version without opening the window, for shortcuts and tests:
/// `--play <version> [--root <folder>] [--name <player>] [--vanilla] [--rust-mod] [-- game arguments]`
fn play(mut root: PathBuf, arguments: &[String]) -> Result<()> {
    let split = arguments.iter().position(|a| a == "--").unwrap_or(arguments.len());
    let game_args = arguments.get(split + 1..).unwrap_or_default();
    let (mut version, mut name) = (None, None);
    let (mut vanilla, mut rust_mod) = (false, false);
    let mut words = arguments[..split].iter();
    while let Some(word) = words.next() {
        let mut value = || words.next().with_context(|| format!("{word} için değer gerekli"));
        match word.as_str() {
            "--play" => version = Some(value()?.clone()),
            "--root" => root = std::path::absolute(value()?)?,
            "--name" => name = Some(value()?.clone()),
            "--vanilla" => vanilla = true,
            "--rust-mod" => rust_mod = true,
            other => bail!("Bilinmeyen seçenek: {other}"),
        }
    }
    let mut config = config::Config::load(&root)?;
    let mut account = match name {
        Some(name) => auth::offline(&name)?,
        None => config.account().context("Kayıtlı hesap yok; --name kullan.")?.clone(),
    };
    let mut saved = config.clone();
    config.version = version.context("--play <sürüm> gerekli")?;
    config.performance &= !vanilla;
    config.rust_mod |= rust_mod;
    let manifest = game::Manifest::load(&root.join("game"))?;
    let old = account.clone();
    let token = auth::access_token(&mut account)?;
    if account != old {
        // A renewed session replaces the old one, which may no longer work.
        saved.put_account(account.clone());
        saved.save(&root)?;
    }
    let request = game::Request { root: &root, manifest: &manifest, config: &config, verify: false, game_args };
    let mut launch = game::launch(&request, &account, &token, &net::Progress::default())?;
    if let Some(notice) = &launch.notice {
        eprintln!("{notice}");
    }
    let status = launch.child.wait()?;
    if !status.success() {
        bail!("Oyun hata koduyla kapandı ({status}). Günlük: {}", launch.log.display());
    }
    Ok(())
}

/// Loads the real opengl32.dll first, so that a file planted next to the program is never used.
fn trust_system_opengl() {
    use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    // SAFETY: the name is NUL-terminated and outlives the call; the reserved handle must be null.
    unsafe { LoadLibraryExW(wide("opengl32.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn show_error(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let (text, title) = (wide(text), wide("UMTLAUNCHER"));
    // SAFETY: both strings are NUL-terminated and outlive the call; a null owner window is allowed.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
}

/// Opens a folder, file or web page with the program Windows associates with it.
pub fn open(target: &str) -> Result<()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let target_wide = wide(target);
    // SAFETY: `target_wide` is NUL-terminated and outlives the call; the other pointers may be null.
    let code = unsafe { ShellExecuteW(null_mut(), null(), target_wide.as_ptr(), null(), null(), SW_SHOWNORMAL) };
    if code as usize <= 32 {
        bail!("Açılamadı: {target}");
    }
    Ok(())
}
