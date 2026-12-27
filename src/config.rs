//! Settings, accounts and the location of the game data.
use crate::{auth, net};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    pub uuid: String,
    /// `None` for an offline account.
    pub microsoft: Option<auth::Tokens>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub accounts: Vec<Account>,
    pub selected: usize,
    /// Empty means the latest release.
    pub version: String,
    pub performance: bool,
    pub rust_mod: bool,
    pub snapshots: bool,
    pub auto_start: bool,
    /// 0 means automatic.
    pub memory_mb: u32,
    pub jvm_args: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            selected: 0,
            version: String::new(),
            performance: true,
            rust_mod: false,
            snapshots: false,
            auto_start: false,
            memory_mb: 0,
            jvm_args: String::new(),
        }
    }
}

impl Config {
    pub fn load(root: &Path) -> Result<Self> {
        let path = root.join("umtlauncher.json");
        if path.exists() {
            let bytes = std::fs::read(&path)?;
            return serde_json::from_slice(&bytes)
                .with_context(|| format!("Ayar dosyası okunamadı: {}", path.display()));
        }
        Ok(Self { accounts: import_offline(&root.join("game/tlauncher_profiles.json")), ..Self::default() })
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        net::write_atomic(&root.join("umtlauncher.json"), &serde_json::to_vec_pretty(self)?)
    }

    pub fn account(&self) -> Option<&Account> {
        self.accounts.get(self.selected)
    }

    /// Replaces an account with the same id, otherwise appends it, and selects it.
    pub fn put_account(&mut self, account: Account) {
        self.selected = match self.accounts.iter().position(|a| a.uuid == account.uuid) {
            Some(i) => i,
            None => {
                self.accounts.push(account.clone());
                self.accounts.len() - 1
            }
        };
        self.accounts[self.selected] = account;
    }
}

/// Offline names of the Java version; its Microsoft sessions need a new sign-in.
fn import_offline(path: &Path) -> Vec<Account> {
    let Ok(bytes) = std::fs::read(path) else { return Vec::new() };
    let Ok(json) = serde_json::from_slice::<Value>(&bytes) else { return Vec::new() };
    json["userSet"]["list"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|user| user["type"] == "plain")
        .filter_map(|user| auth::offline(user["username"].as_str()?).ok())
        .collect()
}

/// Data of an existing installation wins so that worlds stay where they are.
pub fn data_root() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let folder = exe.parent().context("program klasörü yok")?;
    if folder.join("game").is_dir() || folder.join("unins000.exe").is_file() {
        return Ok(folder.to_owned());
    }
    Ok(folder.join("UMTLAUNCHER-Data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_account_is_replaced() {
        let mut config = Config::default();
        config.put_account(auth::offline("Umut").unwrap());
        config.put_account(auth::offline("Ada").unwrap());
        config.put_account(auth::offline("Umut").unwrap());
        assert_eq!((config.accounts.len(), config.selected), (2, 0));
    }

    #[test]
    fn missing_settings_use_defaults() {
        let config: Config = serde_json::from_str(r#"{"memory_mb":2048}"#).unwrap();
        assert!(config.performance && config.memory_mb == 2048);
    }
}
