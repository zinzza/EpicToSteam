use crate::lang::tr;
use anyhow::{ensure, Result};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use winreg::{enums::*, RegKey};

#[derive(Clone, Debug, Default)]
pub struct Game {
    pub title: String,
    pub exe: PathBuf,
    pub uri: String,
    pub urls: [String; 4],
    pub images: [Option<PathBuf>; 4],
}
pub const SUFFIX: [&str; 4] = ["p", "", "_hero", "_logo"];
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("EpicToSteam")
}
pub fn profiles() -> Result<Vec<PathBuf>> {
    let root: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")?
        .get_value("SteamPath")?;
    let mut out = vec![];
    for p in fs::read_dir(Path::new(&root).join("userdata"))? {
        let p = p?.path();
        if p.file_name()
            .unwrap()
            .to_string_lossy()
            .parse::<u32>()
            .is_ok()
            && p.join("config").is_dir()
        {
            out.push(p.join("config"))
        }
    }
    ensure!(
        !out.is_empty(),
        tr(
            "Steam 프로필이 없습니다. Steam에 로그인하세요.",
            "No Steam profile found. Sign in to Steam."
        )
    );
    Ok(out)
}
pub fn launcher() -> Result<PathBuf> {
    let cmd: String = RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(r"com.epicgames.launcher\shell\open\command")?
        .get_value("")?;
    let i = cmd
        .to_lowercase()
        .find(".exe")
        .ok_or_else(|| anyhow::anyhow!(tr("에픽 런처 경로 오류", "Invalid Epic launcher path")))?;
    let path = PathBuf::from(cmd[..i + 4].trim_matches('"'));
    ensure!(
        path.is_file() && path.ends_with("EpicGamesLauncher.exe"),
        tr(
            "에픽 런처를 찾지 못했습니다.",
            "Epic Games Launcher not found."
        )
    );
    Ok(path)
}
fn json(path: PathBuf) -> Value {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn scan() -> Result<Vec<Game>> {
    discover(
        &home().parent().unwrap().join("com.epicgames.eglv2"),
        &PathBuf::from(std::env::var_os("ProgramData").unwrap())
            .join("Epic/EpicGamesLauncher/Data/Manifests"),
    )
}
fn discover(root: &Path, old: &Path) -> Result<Vec<Game>> {
    let mut rows = BTreeMap::new();
    let log = root.join("installations.jsonl");
    if log.try_exists()? {
        for line in fs::read_to_string(log)?
            .trim_start_matches('\u{feff}')
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            let v: Value = serde_json::from_str(line)?;
            if let Some(id) = v["installationId"].as_str() {
                rows.insert(id.to_owned(), v);
            }
        }
    }
    if old.try_exists()? {
        for f in fs::read_dir(old)? {
            let p = f?.path();
            if !p.extension().is_some_and(|e| e == "item") {
                continue;
            }
            let v = json(p);
            if v["bIsDlc"] == true
                || v["bIsIncompleteInstall"] == true
                || v["bIsApplication"] == false
            {
                continue;
            }
            rows.insert(format!("old-{}",v["AppName"]),serde_json::json!({"complete":true,"title":v["DisplayName"],"dir":v["InstallLocation"],"launchExecutable":v["LaunchExecutable"],"namespace":v["CatalogNamespace"],"itemId":v["CatalogItemId"],"artifactId":v["AppName"]}));
        }
    }
    let prod = root.join("cache/prod");
    let catalog = json(prod.join("catalog-cache.json"));
    let mapping = json(prod.join("product-mapping-cache.json"));
    let art = json(prod.join("product-art-cache.json"));
    let mut games = vec![];
    for v in rows.values() {
        let [ns, id, app] = ["namespace", "itemId", "artifactId"].map(|k| s(&v[k]));
        if v["complete"] != true
            || [ns, id, app].iter().any(|i| {
                i.is_empty()
                    || !i
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            })
        {
            continue;
        }
        let item = &catalog["items"][id]["item"];
        let dir = Path::new(s(&v["dir"]));
        let file = Path::new(s(&v["launchExecutable"]));
        if !dir.is_absolute()
            || file
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
            || !item["mainGameItem"].is_null()
        {
            continue;
        }
        let exe = dir.join(file);
        if !exe.is_file() || !exe.to_string_lossy().to_lowercase().ends_with(".exe") {
            continue;
        }
        let title = item["title"]
            .as_str()
            .or(v["title"].as_str())
            .unwrap_or_else(|| dir.file_name().and_then(|x| x.to_str()).unwrap_or(app));
        let uri = format!("com.epicgames.launcher://apps/{ns}:{id}:{app}?action=launch");
        if games.iter().any(|g: &Game| g.uri == uri || g.exe == exe) {
            continue;
        }
        let slug = s(&mapping["mapping"][ns]);
        let product = art["entries"].as_object().and_then(|a| {
            a.values()
                .map(|x| &x["art"])
                .find(|a| !slug.is_empty() && a["slug"] == slug)
        });
        let mut g = Game {
            title: title.into(),
            exe,
            uri,
            ..Default::default()
        };
        if let Some(a) = product {
            g.urls = [
                &a["portraitUrl"],
                &a["landscapeUrl"],
                &a["media"][1],
                &a["logoUrl"],
            ]
            .map(|v| s(v).to_owned());
        }
        for a in item["keyImages"].as_array().into_iter().flatten() {
            let i = match s(&a["type"]) {
                "DieselGameBoxTall" => 0,
                "DieselGameBox" => 1,
                "DieselGameBoxLogo" | "Logo" => 3,
                _ => continue,
            };
            g.urls[i] = s(&a["url"]).into();
            let key = s(&a["md5"]);
            if key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
                let p = root.join("images").join(format!("{key}.jpg"));
                if p.is_file() {
                    g.images[i] = Some(p);
                }
            }
        }
        if g.urls[2].is_empty() {
            g.urls[2] = g.urls[1].clone()
        }
        games.push(g);
    }
    games.sort_by_key(|g| g.title.to_lowercase());
    Ok(games)
}
fn fetch(url: &str) -> Result<image::DynamicImage> {
    let host = url
        .strip_prefix("https://")
        .and_then(|u| u.split('/').next())
        .unwrap_or("");
    ensure!(
        host.ends_with(".epicgames.com") || host.ends_with(".unrealengine.com"),
        tr("지원하지 않는 이미지 주소", "Unsupported image URL")
    );
    let mut bytes = Vec::new();
    ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .get(url)
        .call()?
        .into_reader()
        .take(16_000_000)
        .read_to_end(&mut bytes)?;
    Ok(image::load_from_memory(&bytes)?)
}
pub fn prepare(g: &mut Game, i: usize) -> Result<()> {
    let url = &g.urls[i];
    let cache = home().join("covers");
    fs::create_dir_all(&cache)?;
    let out = cache.join(format!(
        "{:08x}-{i}.png",
        crc32fast::hash(format!("{}{url}", g.uri).as_bytes())
    ));
    let img = if out.is_file() && image::image_dimensions(&out).is_ok() {
        None
    } else {
        let img = g.images[i]
            .as_ref()
            .and_then(|p| image::open(p).ok())
            .map(Ok)
            .unwrap_or_else(|| fetch(url))?;
        let (w, h) = [(600, 900), (920, 430), (1920, 620), (640, 360)][i];
        Some(if i == 2 {
            img.resize_to_fill(w, h, image::imageops::FilterType::Triangle)
        } else {
            img.thumbnail(w, h)
        })
    };
    if let Some(img) = img {
        img.save(&out)?;
    }
    g.images[i] = Some(out);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_and_missing() -> Result<()> {
        let t = tempfile::tempdir()?;
        let d = t.path();
        fs::write(d.join("a.exe"), [])?;
        let line = |id: &str, done: bool| {
            serde_json::json!({"installationId":id,"complete":done,"dir":d,"launchExecutable":"a.exe","namespace":"ns","itemId":"id","artifactId":id}).to_string()
        };
        fs::write(
            d.join("installations.jsonl"),
            [
                line("a", true),
                line("a", false),
                line("b", true),
                line("b", true),
            ]
            .join("\n"),
        )?;
        let games = discover(d, d)?;
        assert_eq!(games.len(), 1);
        assert!(games[0].uri.contains(":b?"));
        assert!(games[0].images.iter().all(Option::is_none));
        fs::remove_file(d.join("a.exe"))?;
        assert!(discover(d, d)?.is_empty());
        Ok(())
    }
    #[test]
    #[ignore]
    fn local_read_only() -> Result<()> {
        let mut games = scan()?;
        assert!(!games.is_empty());
        assert!(!profiles()?.is_empty());
        launcher()?;
        for g in &mut games {
            for i in 0..4 {
                prepare(g, i)?;
                image::open(g.images[i].as_ref().unwrap())?;
            }
        }
        Ok(())
    }
}
