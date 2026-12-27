//! Resolves a Minecraft version, downloads its files and starts it.
use crate::config::{Account, Config};
use crate::mods;
use crate::net::{self, Item, Progress};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const JAVA_RUNTIMES: &str =
    "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const LIBRARIES: &str = "https://libraries.minecraft.net/";
const ASSETS: &str = "https://resources.download.minecraft.net/";
/// Mojang's own launcher settings from before versions carried `default-user-jvm`.
const G1_ARGS: [&str; 6] = [
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:+UseG1GC",
    "-XX:G1NewSizePercent=20",
    "-XX:G1ReservePercent=20",
    "-XX:MaxGCPauseMillis=50",
    "-XX:G1HeapRegionSize=32M",
];

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<Version>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Latest {
    pub release: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
}

impl Manifest {
    /// Falls back to the last saved list when offline.
    pub fn load(game: &Path) -> Result<Self> {
        let path = game.join("versions/version_manifest_v2.json");
        match net::get_json::<Self>(MANIFEST) {
            Ok(manifest) => {
                net::write_atomic(&path, &serde_json::to_vec(&manifest)?)?;
                Ok(manifest)
            }
            Err(error) => Self::cached(game).ok_or(error).context("Sürüm listesi indirilemedi"),
        }
    }

    pub fn cached(game: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(game.join("versions/version_manifest_v2.json")).ok()?).ok()
    }

    pub fn get(&self, id: &str) -> Option<&Version> {
        self.versions.iter().find(|v| v.id == id)
    }
}

/// Installed profiles that Mojang does not list, such as Forge or OptiFine.
pub fn local_versions(game: &Path, manifest: &Manifest) -> Vec<String> {
    let entries = fs::read_dir(game.join("versions")).into_iter().flatten();
    let mut ids: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|id| game.join("versions").join(id).join(format!("{id}.json")).is_file())
        .filter(|id| manifest.get(id).is_none())
        .collect();
    ids.sort();
    ids
}

pub struct Request<'a> {
    pub root: &'a Path,
    pub manifest: &'a Manifest,
    pub config: &'a Config,
    pub verify: bool,
    pub game_args: &'a [String],
}

pub struct Launch {
    pub child: Child,
    pub log: PathBuf,
    /// Why the game starts without the performance mods, if it does.
    pub notice: Option<String>,
}

pub fn launch(request: &Request, account: &Account, token: &str, progress: &Progress) -> Result<Launch> {
    let Request { root, manifest, config, verify, .. } = *request;
    let game = root.join("game");
    let mut id = if config.version.is_empty() { manifest.latest.release.clone() } else { config.version.clone() };
    if id.is_empty() {
        bail!("Sürüm listesi yok. İnternet bağlantısını kontrol et.");
    }

    let mut extra_mods = Vec::new();
    let mut notice = None;
    if config.performance && manifest.get(&id).is_some() {
        progress.step("Sodium ve performans modları hazırlanıyor");
        let result = mods::install(root, &id, config.rust_mod, verify, progress)
            .and_then(|jars| Ok((jars, mods::install_fabric(&game, &id, verify)?)));
        match result {
            Ok((jars, fabric)) => (extra_mods, id) = (jars, fabric),
            Err(error) => notice = Some(format!("Oyun performans modları olmadan açıldı: {error:#}")),
        }
    }

    progress.step("Sürüm dosyaları hazırlanıyor");
    let version = resolve(&game, manifest, &id, 0)?;
    let files = collect(&game, &id, &version)?;
    net::fetch_all(files.downloads.clone(), verify, progress)?;
    provide_own_jar(&files.jar, &files.own_jar)?;
    if let Some(missing) = files.classpath.iter().chain(&files.natives).find(|path| !path.is_file()) {
        bail!("Sürüm dosyası eksik: {}", missing.display());
    }

    progress.step("Oyun içeriği hazırlanıyor");
    let assets = install_assets(&game, &version, verify, progress)?;
    progress.step("Java hazırlanıyor");
    let java = install_java(root, &version, verify, progress)?;

    progress.step("Oyun başlatılıyor");
    let natives = game.join("versions").join(&id).join("natives");
    for folder in ["java", "jna", "lwjgl", "netty"] {
        fs::create_dir_all(natives.join(folder))?;
    }
    for jar in &files.natives {
        extract_natives(jar, &natives, verify)?;
    }

    let classpath = join_paths(&files.classpath);
    let variables = [
        ("auth_player_name", account.name.clone()),
        ("auth_uuid", account.uuid.clone()),
        ("auth_access_token", token.to_owned()),
        ("auth_session", format!("token:{token}:{}", account.uuid)),
        ("auth_xuid", String::new()),
        ("clientid", String::new()),
        ("user_type", if account.microsoft.is_some() { "msa" } else { "legacy" }.into()),
        ("user_properties", "{}".into()),
        ("version_name", id.clone()),
        ("version_type", version["type"].as_str().unwrap_or("release").into()),
        ("game_directory", game.display().to_string()),
        ("assets_root", game.join("assets").display().to_string()),
        ("game_assets", assets.display().to_string()),
        ("assets_index_name", version["assetIndex"]["id"].as_str().unwrap_or("legacy").into()),
        ("natives_directory", natives.display().to_string()),
        ("launcher_name", "UMTLAUNCHER".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("classpath_separator", ";".into()),
        ("library_directory", game.join("libraries").display().to_string()),
        ("classpath", classpath.clone()),
    ];

    let mut command = Command::new(&java);
    command.args(memory_args(&version, config.memory_mb));
    if !extra_mods.is_empty() {
        command.arg(format!("-Dfabric.addMods={}", join_paths(&extra_mods)));
    }
    if let Some(argument) = files.log_argument {
        command.arg(argument);
    }
    if version["arguments"]["jvm"].is_array() {
        command.args(arguments(&version["arguments"]["jvm"], &variables));
    } else {
        command.arg(format!("-Djava.library.path={}", natives.display())).arg("-cp").arg(&classpath);
    }
    command.args(config.jvm_args.split_whitespace());
    command.arg(version["mainClass"].as_str().context("Sürümün ana sınıfı yok")?);
    match version["minecraftArguments"].as_str() {
        Some(old) => command.args(old.split_whitespace().map(|word| substitute(word, &variables))),
        None => command.args(arguments(&version["arguments"]["game"], &variables)),
    };
    command.args(request.game_args);

    let log = root.join("son-oyun.log");
    let output = File::create(&log)?;
    let child = command
        .current_dir(&game)
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(output)
        .spawn()
        .context("Java başlatılamadı")?;
    Ok(Launch { child, log, notice })
}

/// Loads a version and folds the versions it inherits from into it.
fn resolve(game: &Path, manifest: &Manifest, id: &str, depth: u8) -> Result<Value> {
    if depth > 4 {
        bail!("Sürüm zinciri çok uzun: {id}");
    }
    let path = net::safe_join(&game.join("versions"), &format!("{id}/{id}.json"))?;
    if let Some(remote) = manifest.get(id) {
        let item = Item { url: remote.url.clone(), path: path.clone(), sha1: Some(remote.sha1.clone()), size: None };
        net::fetch(item, false, &Progress::default())?;
    }
    let bytes = fs::read(&path).with_context(|| format!("Sürüm bulunamadı: {id}"))?;
    let mut version: Value = serde_json::from_slice(&bytes).with_context(|| format!("Sürüm dosyası bozuk: {id}"))?;
    if !version.is_object() || !(version["arguments"].is_object() || version["arguments"].is_null()) {
        bail!("Sürüm dosyası bozuk: {id}");
    }
    if version["jar"].is_null() {
        version["jar"] = id.into();
    }
    match version["inheritsFrom"].as_str().map(str::to_owned) {
        Some(parent) => Ok(merge(resolve(game, manifest, &parent, depth + 1)?, version)),
        None => Ok(version),
    }
}

fn merge(mut parent: Value, child: Value) -> Value {
    let Value::Object(child) = child else { return parent };
    let has_own_jar = child.get("downloads").is_some_and(|d| d["client"].is_object());
    for (key, value) in child {
        match (key.as_str(), value) {
            ("libraries", Value::Array(mut libraries)) => {
                let own: HashSet<String> = libraries.iter().filter_map(library_key).collect();
                if let Value::Array(inherited) = parent["libraries"].take() {
                    libraries
                        .extend(inherited.into_iter().filter(|l| library_key(l).is_none_or(|k| !own.contains(&k))));
                }
                parent["libraries"] = Value::Array(libraries);
            }
            ("arguments", Value::Object(arguments)) => {
                for (kind, extra) in arguments {
                    let Value::Array(extra) = extra else { continue };
                    match &mut parent["arguments"][&kind] {
                        Value::Array(list) => list.extend(extra),
                        missing => *missing = Value::Array(extra),
                    }
                }
            }
            // The jar belongs to the version that provides the download.
            ("jar", _) if !has_own_jar => {}
            (_, value) => parent[&key] = value,
        }
    }
    parent
}

/// `group:artifact[:classifier]`, the part that identifies a library regardless of its version.
fn library_key(library: &Value) -> Option<String> {
    let mut parts = library["name"].as_str()?.split('@').next()?.split(':');
    let (group, artifact, _version) = (parts.next()?, parts.next()?, parts.next()?);
    Some(format!("{group}:{artifact}:{}", parts.next().unwrap_or("")))
}

#[derive(Default)]
struct Files {
    downloads: Vec<Item>,
    classpath: Vec<PathBuf>,
    natives: Vec<PathBuf>,
    /// The downloaded game, and the same file under the name of the chosen profile.
    jar: PathBuf,
    own_jar: PathBuf,
    log_argument: Option<String>,
}

fn collect(game: &Path, id: &str, version: &Value) -> Result<Files> {
    let mut files = Files::default();
    let folder = game.join("libraries");
    for library in version["libraries"].as_array().into_iter().flatten() {
        let name = library["name"].as_str().context("Kitaplık adı yok")?;
        let foreign = [":natives-windows-arm64", ":natives-windows-x86"].iter().any(|s| name.ends_with(s));
        if foreign || !allowed(&library["rules"]) {
            continue;
        }
        if let Some(classifier) = library["natives"]["windows"].as_str() {
            let classifier = classifier.replace("${arch}", "64");
            let path = add_library(&mut files, &folder, library, name, Some(&classifier))?;
            files.natives.push(path);
            // Such an entry can also carry a normal jar.
            if !library["downloads"]["artifact"].is_object() {
                continue;
            }
        }
        let path = add_library(&mut files, &folder, library, name, None)?;
        if !files.classpath.contains(&path) {
            files.classpath.push(path);
        }
    }

    let jar = version["jar"].as_str().unwrap_or(id);
    files.jar = net::safe_join(&game.join("versions"), &format!("{jar}/{jar}.jar"))?;
    files.own_jar = net::safe_join(&game.join("versions"), &format!("{id}/{id}.jar"))?;
    if version["downloads"]["client"].is_object() {
        files.downloads.push(remote_item(&version["downloads"]["client"], files.jar.clone())?);
    }
    files.classpath.push(files.own_jar.clone());

    let logging = &version["logging"]["client"];
    if let (Some(argument), Some(name)) = (logging["argument"].as_str(), logging["file"]["id"].as_str()) {
        let path = net::safe_join(&game.join("assets/log_configs"), name)?;
        files.log_argument = Some(argument.replace("${path}", &path.display().to_string()));
        files.downloads.push(remote_item(&logging["file"], path)?);
    }
    Ok(files)
}

/// Forge recognises the game by the profile's own jar name; OptiFine ships a changed jar there.
fn provide_own_jar(jar: &Path, own: &Path) -> Result<()> {
    if own.exists() || fs::hard_link(jar, own).is_ok() {
        return Ok(());
    }
    net::write_atomic(own, &fs::read(jar).with_context(|| format!("Sürüm dosyası eksik: {}", jar.display()))?)
}

fn add_library(
    files: &mut Files,
    folder: &Path,
    library: &Value,
    name: &str,
    classifier: Option<&str>,
) -> Result<PathBuf> {
    let downloads = &library["downloads"];
    let artifact = match classifier {
        Some(c) => &downloads["classifiers"][c],
        None => &downloads["artifact"],
    };
    let relative = match artifact["path"].as_str() {
        Some(path) => path.to_owned(),
        None => maven_path(name, classifier)?,
    };
    let path = net::safe_join(folder, &relative)?;
    if artifact.is_object() {
        // Installers such as Forge leave the address empty for files they created themselves.
        if artifact["url"].as_str().is_some_and(|url| !url.is_empty()) {
            files.downloads.push(remote_item(artifact, path.clone())?);
        }
    } else {
        let base = https(library["url"].as_str().unwrap_or(LIBRARIES));
        files.downloads.push(Item {
            url: format!("{}/{relative}", base.trim_end_matches('/')),
            path: path.clone(),
            sha1: library["sha1"].as_str().map(str::to_owned),
            size: library["size"].as_u64(),
        });
    }
    Ok(path)
}

fn https(url: &str) -> String {
    url.strip_prefix("http://").map_or_else(|| url.to_owned(), |rest| format!("https://{rest}"))
}

fn remote_item(file: &Value, path: PathBuf) -> Result<Item> {
    Ok(Item {
        url: https(file["url"].as_str().context("Dosya adresi yok")?),
        path,
        sha1: file["sha1"].as_str().map(str::to_owned),
        size: file["size"].as_u64(),
    })
}

fn maven_path(name: &str, classifier: Option<&str>) -> Result<String> {
    let (name, extension) = name.split_once('@').unwrap_or((name, "jar"));
    let parts: Vec<&str> = name.split(':').collect();
    let [group, artifact, version, rest @ ..] = parts.as_slice() else { bail!("Geçersiz kitaplık adı: {name}") };
    let suffix = classifier.or(rest.first().copied()).map_or(String::new(), |c| format!("-{c}"));
    Ok(format!("{}/{artifact}/{version}/{artifact}-{version}{suffix}.{extension}", group.replace('.', "/")))
}

/// Mojang's rule lists: the last matching rule wins and no rules means allowed.
fn allowed(rules: &Value) -> bool {
    let Some(rules) = rules.as_array() else { return true };
    rules.iter().fold(false, |allow, rule| if matches(rule) { rule["action"] == "allow" } else { allow })
}

fn matches(rule: &Value) -> bool {
    // Demo, custom resolution and quick play are all switched off.
    if rule["features"].as_object().is_some_and(|f| f.values().any(|wanted| wanted == true)) {
        return false;
    }
    let os = &rule["os"];
    // shortcut: assumes Windows 10 1803 or newer x64, revisit if another platform is supported.
    os["name"].as_str().is_none_or(|name| name == "windows")
        && os["arch"].as_str().is_none_or(|arch| arch == "x86_64")
        && os["version"].as_str().is_none_or(|version| version.starts_with("^10"))
        && os["versionRange"]["max"].is_null()
}

fn arguments(list: &Value, variables: &[(&str, String)]) -> Vec<String> {
    let mut result = Vec::new();
    for entry in list.as_array().into_iter().flatten() {
        let value = match entry {
            Value::Object(conditional) if allowed(&entry["rules"]) => conditional.get("value"),
            Value::Object(_) => None,
            plain => Some(plain),
        };
        match value {
            Some(Value::String(one)) => result.push(substitute(one, variables)),
            Some(Value::Array(many)) => {
                result.extend(many.iter().filter_map(Value::as_str).map(|s| substitute(s, variables)));
            }
            _ => {}
        }
    }
    result
}

fn substitute(text: &str, variables: &[(&str, String)]) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        result.push_str(before);
        let Some((name, tail)) = after.split_once('}') else {
            result.push_str("${");
            rest = after;
            continue;
        };
        match variables.iter().find(|(key, _)| *key == name) {
            Some((_, value)) => result.push_str(value),
            None => result.push_str(&format!("${{{name}}}")),
        }
        rest = tail;
    }
    result + rest
}

fn memory_args(version: &Value, memory_mb: u32) -> Vec<String> {
    let megabytes = if memory_mb == 0 { automatic_memory() } else { memory_mb };
    let mut args = arguments(&version["arguments"]["default-user-jvm"], &[]);
    // Mojang sizes the heap by percentage; an exact -Xmx replaces that.
    args.retain(|a| !a.starts_with("-XX:MaxRAMPercentage") && !a.starts_with("-XX:ErgoHeapSizeLimit"));
    if args.is_empty() {
        args = G1_ARGS.map(str::to_owned).into();
    }
    args.push(format!("-Xmx{megabytes}M"));
    args
}

pub fn total_memory() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: `status` is a valid, writable structure whose length field is set as required.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return 8192;
    }
    (status.ullTotalPhys >> 20) as u32
}

pub fn automatic_memory() -> u32 {
    (total_memory() / 4).clamp(1024, 4096)
}

fn install_assets(game: &Path, version: &Value, verify: bool, progress: &Progress) -> Result<PathBuf> {
    let root = game.join("assets");
    let info = &version["assetIndex"];
    let Some(name) = info["id"].as_str() else { return Ok(root) };
    let index_path = net::safe_join(&root.join("indexes"), &format!("{name}.json"))?;
    net::fetch(remote_item(info, index_path.clone())?, true, progress)?;
    let index: Value = serde_json::from_slice(&fs::read(&index_path)?)?;
    let objects = index["objects"].as_object().context("İçerik listesi bozuk")?;

    let object_path = |object: &Value| -> Result<(String, PathBuf)> {
        let hash = object["hash"].as_str().unwrap_or("");
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("İçerik listesi bozuk");
        }
        let relative = format!("{}/{hash}", &hash[..2]);
        let path = root.join("objects").join(&relative);
        Ok((relative, path))
    };
    let mut items = Vec::with_capacity(objects.len());
    for object in objects.values() {
        let (relative, path) = object_path(object)?;
        items.push(Item {
            url: format!("{ASSETS}{relative}"),
            path,
            sha1: object["hash"].as_str().map(str::to_owned),
            size: object["size"].as_u64(),
        });
    }
    net::fetch_all(items, verify, progress)?;

    // Versions before 1.7.10 read assets by name instead of by hash.
    let named = if index["virtual"] == true {
        root.join("virtual").join(name)
    } else if index["map_to_resources"] == true {
        game.join("resources")
    } else {
        return Ok(root);
    };
    for (file, object) in objects {
        let target = net::safe_join(&named, file)?;
        if fs::metadata(&target).is_ok_and(|m| Some(m.len()) == object["size"].as_u64()) {
            continue;
        }
        fs::create_dir_all(target.parent().context("üst klasör yok")?)?;
        fs::copy(object_path(object)?.1, target)?;
    }
    Ok(named)
}

fn install_java(root: &Path, version: &Value, verify: bool, progress: &Progress) -> Result<PathBuf> {
    let component = version["javaVersion"]["component"].as_str().unwrap_or("jre-legacy");
    // Same layout as the Java version, so its runtimes are reused.
    let platform = net::safe_join(&root.join("jre"), &format!("{component}/windows-x64"))?;
    let home = platform.join(component);
    let marker = platform.join("umtlauncher.sha1");
    let executable = home.join("bin/javaw.exe");
    let installed = || (marker.is_file() && executable.is_file()).then(|| executable.clone());
    let recent = fs::metadata(&marker)
        .and_then(|m| m.modified())
        .is_ok_and(|time| time.elapsed().is_ok_and(|age| age.as_secs() < 7 * 24 * 3600));
    if recent
        && !verify
        && let Some(java) = installed()
    {
        return Ok(java);
    }

    let update = || -> Result<PathBuf> {
        let all: Value = net::get_json(JAVA_RUNTIMES)?;
        let info = &all["windows-x64"][component][0]["manifest"];
        let id = info["sha1"].as_str().with_context(|| format!("Java çalışma ortamı bulunamadı: {component}"))?;
        let manifest_path = platform.join("manifest.json");
        net::fetch(remote_item(info, manifest_path.clone())?, true, progress)?;
        let manifest: Value = serde_json::from_slice(&fs::read(&manifest_path)?)?;
        let mut items = Vec::new();
        for (name, file) in manifest["files"].as_object().unwrap_or(&Map::new()) {
            if file["type"] == "file" {
                items.push(remote_item(&file["downloads"]["raw"], net::safe_join(&home, name)?)?);
            }
        }
        net::fetch_all(items, true, progress)?;
        net::write_atomic(&marker, id.as_bytes())?;
        installed().context("Java kurulumu eksik")
    };
    update().or_else(|error| installed().ok_or(error))
}

fn extract_natives(jar: &Path, target: &Path, verify: bool) -> Result<()> {
    let mut archive = zip::ZipArchive::new(File::open(jar)?)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name()?.into_owned();
        if entry.is_dir() || name.starts_with("META-INF/") {
            continue;
        }
        let path = net::safe_join(target, &name)?;
        if !verify && fs::metadata(&path).is_ok_and(|m| m.len() == entry.size()) {
            continue;
        }
        fs::create_dir_all(path.parent().context("üst klasör yok")?)?;
        std::io::copy(&mut entry, &mut File::create(&path)?)?;
    }
    Ok(())
}

fn join_paths(paths: &[PathBuf]) -> String {
    paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(";")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rules_follow_the_last_match() {
        assert!(allowed(&Value::Null));
        assert!(allowed(&json!([{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}])));
        assert!(!allowed(&json!([{"action": "allow", "os": {"name": "linux"}}])));
        assert!(!allowed(&json!([{"action": "allow", "os": {"arch": "x86"}}])));
        assert!(!allowed(&json!([{"action": "allow", "features": {"is_demo_user": true}}])));
        assert!(!allowed(
            &json!([{"action": "allow", "os": {"name": "windows", "versionRange": {"max": "10.0.17134"}}}])
        ));
        assert!(allowed(
            &json!([{"action": "allow", "os": {"name": "windows", "versionRange": {"min": "10.0.17134"}}}])
        ));
    }

    #[test]
    fn child_version_overrides_parent() {
        let parent = json!({
            "id": "1.21", "jar": "1.21", "mainClass": "vanilla",
            "libraries": [{"name": "org.ow2.asm:asm:9.6"}, {"name": "a:b:1:natives-windows"}],
            "arguments": {"game": ["--username"], "jvm": ["-cp"]},
        });
        let child = json!({
            "id": "fabric", "jar": "fabric", "mainClass": "knot",
            "libraries": [{"name": "org.ow2.asm:asm:9.10"}, {"name": "a:b:1"}],
            "arguments": {"jvm": ["-Dx"]},
        });
        let merged = merge(parent, child);
        let names: Vec<_> =
            merged["libraries"].as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["org.ow2.asm:asm:9.10", "a:b:1", "a:b:1:natives-windows"]);
        assert_eq!((merged["mainClass"].as_str(), merged["jar"].as_str()), (Some("knot"), Some("1.21")));
        assert_eq!(merged["arguments"], json!({"game": ["--username"], "jvm": ["-cp", "-Dx"]}));
    }

    #[test]
    fn maven_names_become_paths() {
        assert_eq!(maven_path("net.fabricmc:loader:1.0", None).unwrap(), "net/fabricmc/loader/1.0/loader-1.0.jar");
        assert_eq!(maven_path("a.b:c:1:x@zip", None).unwrap(), "a/b/c/1/c-1-x.zip");
        assert_eq!(maven_path("a:c:1", Some("natives-windows")).unwrap(), "a/c/1/c-1-natives-windows.jar");
        assert!(maven_path("broken", None).is_err());
    }

    #[test]
    fn values_are_not_substituted_twice() {
        let variables = [("a", "${b}".to_owned()), ("b", "secret".to_owned())];
        assert_eq!(substitute("x${a}/${c}${", &variables), "x${b}/${c}${");
    }
}
