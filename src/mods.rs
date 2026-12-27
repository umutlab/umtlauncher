//! Fabric plus the performance mods, kept apart from the player's own `mods` folder.
use crate::net::{self, Item, Progress};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SODIUM: &str = "sodium";
/// Sodium is required; the others are added when they support the chosen game version.
const PERFORMANCE: [&str; 5] = [SODIUM, "lithium", "ferrite-core", "immediatelyfast", "entityculling"];
/// Replaces parts of the game's maths with native Rust code. Its author calls it experimental.
const RUST_MOD: &str = "oxidizium";

/// Writes the Fabric profile for `game_version` and returns its version id.
pub fn install_fabric(game: &Path, game_version: &str, verify: bool) -> Result<String> {
    let versions = game.join("versions");
    let suffix = format!("-{game_version}");
    let installed = || {
        let mut ids: Vec<String> = std::fs::read_dir(&versions)
            .ok()?
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|id| id.starts_with("fabric-loader-") && id.ends_with(&suffix))
            .filter(|id| versions.join(id).join(format!("{id}.json")).is_file())
            .collect();
        ids.sort_by_key(|id| loader_version(id));
        ids.pop()
    };
    if !verify && let Some(id) = installed() {
        return Ok(id);
    }
    let online = || -> Result<String> {
        let base = "https://meta.fabricmc.net/v2/versions/loader";
        let loaders: Vec<Value> = net::get_json(&format!("{base}/{game_version}"))?;
        let loader = loaders
            .iter()
            .map(|entry| &entry["loader"])
            .find(|loader| loader["stable"] == true)
            .and_then(|loader| loader["version"].as_str())
            .with_context(|| format!("Fabric {game_version} sürümünü desteklemiyor."))?;
        let profile: Value = net::get_json(&format!("{base}/{game_version}/{loader}/profile/json"))?;
        let id = profile["id"].as_str().context("Fabric yanıtı eksik")?.to_owned();
        let path = net::safe_join(&versions, &format!("{id}/{id}.json"))?;
        net::write_atomic(&path, &serde_json::to_vec(&profile)?)?;
        Ok(id)
    };
    online().or_else(|error| installed().ok_or(error))
}

/// `fabric-loader-0.16.2-1.21` becomes `[0, 16, 2]`, because text order puts 0.9 after 0.16.
fn loader_version(id: &str) -> Vec<u32> {
    let version = id.trim_start_matches("fabric-loader-").split('-').next().unwrap_or("");
    version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

/// Downloads the performance mods for one game version and returns their jars.
pub fn install(
    root: &Path,
    game_version: &str,
    rust_mod: bool,
    verify: bool,
    progress: &Progress,
) -> Result<Vec<PathBuf>> {
    let folder = net::safe_join(&root.join("performance"), game_version)?;
    let lock = folder.join(if rust_mod { "mods-rust.json" } else { "mods.json" });
    let saved = std::fs::read(&lock).ok().and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok());
    let files = match saved {
        Some(files) if !verify => files,
        saved => match (resolve(game_version, rust_mod), saved) {
            (Ok(files), _) => {
                net::write_atomic(&lock, &serde_json::to_vec_pretty(&files)?)?;
                files
            }
            (Err(_), Some(files)) => files,
            (Err(error), None) => return Err(error),
        },
    };
    let items = files.iter().map(|file| item(&folder, file)).collect::<Result<Vec<_>>>()?;
    let paths = items.iter().map(|item| item.path.clone()).collect();
    net::fetch_all(items, verify, progress)?;
    Ok(paths)
}

fn item(folder: &Path, file: &Value) -> Result<Item> {
    let name = file["filename"].as_str().context("Modrinth yanıtı eksik")?;
    Ok(Item {
        url: file["url"].as_str().context("Modrinth yanıtı eksik")?.into(),
        path: net::safe_join(folder, name)?,
        sha1: Some(file["hashes"]["sha1"].as_str().context("Mod dosyasının özeti yok")?.into()),
        size: file["size"].as_u64(),
    })
}

fn resolve(game_version: &str, rust_mod: bool) -> Result<Vec<Value>> {
    let mut queue: Vec<String> = PERFORMANCE.iter().map(|s| s.to_string()).collect();
    if rust_mod {
        queue.push(RUST_MOD.into());
    }
    let mut found = BTreeMap::new();
    while let Some(project) = queue.pop() {
        let releases: Vec<Value> = net::get_json(&format!(
            "https://api.modrinth.com/v2/project/{project}/version?loaders=%5B%22fabric%22%5D&game_versions=%5B%22{game_version}%22%5D"
        ))?;
        let Some((id, file, needs)) = pick(&releases) else {
            if project == SODIUM {
                bail!("Sodium {game_version} sürümünü desteklemiyor.");
            }
            continue;
        };
        if found.insert(id, file).is_none() {
            queue.extend(needs);
        }
    }
    Ok(found.into_values().collect())
}

/// Newest stable release: its project id, main file and required projects.
fn pick(releases: &[Value]) -> Option<(String, Value, Vec<String>)> {
    let release = releases.iter().find(|r| r["version_type"] == "release")?;
    let files = release["files"].as_array()?;
    let file = files.iter().find(|f| f["primary"] == true).or(files.first())?;
    let needs = release["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["dependency_type"] == "required")
        .filter_map(|d| d["project_id"].as_str().map(str::to_owned))
        .collect();
    Some((release["project_id"].as_str()?.into(), file.clone(), needs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_stable_primary_file_with_dependencies() {
        let releases = [
            json!({"version_type": "beta", "project_id": "p", "files": [{"filename": "beta.jar"}]}),
            json!({"version_type": "release", "project_id": "p",
                   "files": [{"filename": "sources.jar"}, {"filename": "main.jar", "primary": true}],
                   "dependencies": [{"project_id": "api", "dependency_type": "required"},
                                    {"project_id": "menu", "dependency_type": "optional"}]}),
        ];
        let (id, file, needs) = pick(&releases).unwrap();
        assert_eq!((id.as_str(), file["filename"].as_str()), ("p", Some("main.jar")));
        assert_eq!(needs, ["api"]);
        assert!(pick(&releases[..1]).is_none());
    }

    #[test]
    fn newer_loader_wins() {
        assert!(loader_version("fabric-loader-0.16.2-1.21") > loader_version("fabric-loader-0.9.3-1.21"));
    }

    #[test]
    fn mod_file_cannot_leave_its_folder() {
        let file = json!({"filename": "../../evil.jar", "url": "https://x", "hashes": {"sha1": "0"}});
        assert!(item(Path::new("mods"), &file).is_err());
    }
}
