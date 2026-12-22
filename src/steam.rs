use crate::lang::tr;
use crate::library::{self, Game, SUFFIX};
use anyhow::{ensure, Context, Result};
use std::{fs, io::Write, os::windows::process::CommandExt, path::Path, process::Command};
const HEAD: &[u8] = b"\0shortcuts\0";

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Status {
    New,
    Managed,
    Existing,
    Conflict,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::New => tr("미등록", "Not added"),
            Self::Managed => tr("등록됨", "In Steam"),
            Self::Existing => tr("등록됨 · 기존", "In Steam · Existing shortcut"),
            Self::Conflict => tr("확인 필요", "Review needed"),
        }
    }
}
#[derive(Default)]
pub struct Entry {
    body: Vec<u8>,
    id: u32,
    name: String,
    exe: String,
    uri: String,
    owned: bool,
}
fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, tail) = b
        .split_at_checked(n)
        .context(tr("잘린 Steam 파일", "Incomplete Steam file"))?;
    *b = tail;
    Ok(head)
}
fn string(b: &mut &[u8]) -> Result<String> {
    let n = b
        .iter()
        .position(|v| *v == 0)
        .context(tr("문자열 끝 누락", "Unterminated string"))?;
    Ok(String::from_utf8_lossy(&take(b, n + 1)?[..n]).into_owned())
}
fn object(b: &mut &[u8], e: &mut Entry, depth: u8, tags: bool) -> Result<()> {
    ensure!(depth < 16, tr("VDF 중첩 오류", "Invalid VDF nesting"));
    loop {
        let t = take(b, 1)?[0];
        if t == 8 {
            return Ok(());
        }
        let k = string(b)?.to_ascii_lowercase();
        match t {
            0 => object(b, e, depth + 1, depth == 0 && k == "tags")?,
            1 => {
                let v = string(b)?;
                if tags && v == "EpicToSteam" {
                    e.owned = true
                }
                if depth == 0 {
                    match k.as_str() {
                        "appname" => e.name = v,
                        "exe" => e.exe = v,
                        "launchoptions" => e.uri = v,
                        _ => {}
                    }
                }
            }
            2 | 3 | 4 | 6 => {
                let n = u32::from_le_bytes(take(b, 4)?.try_into()?);
                if depth == 0 && k == "appid" {
                    e.id = n
                }
            }
            7 | 10 => {
                take(b, 8)?;
            }
            _ => anyhow::bail!(
                "{} {t}",
                tr(
                    "지원하지 않는 Steam 데이터 형식",
                    "Unsupported Steam data type"
                )
            ),
        }
    }
}
fn parse(bytes: &[u8]) -> Result<Vec<Entry>> {
    let mut b = bytes
        .strip_prefix(HEAD)
        .context(tr("Steam 파일 헤더 오류", "Invalid Steam file header"))?;
    let mut entries = vec![];
    while b != [8, 8] {
        ensure!(
            take(&mut b, 1)? == [0],
            tr("Steam 바로가기 형식 오류", "Invalid Steam shortcut format")
        );
        string(&mut b)?.parse::<usize>()?;
        let before = b;
        let mut e = Entry::default();
        object(&mut b, &mut e, 0, false)?;
        e.body = before[..before.len() - b.len()].to_vec();
        entries.push(e);
    }
    Ok(entries)
}
fn encode(entries: &[Entry]) -> Vec<u8> {
    let mut out = HEAD.to_vec();
    for (i, e) in entries.iter().enumerate() {
        out.extend(format!("\0{i}\0").as_bytes());
        out.extend(&e.body);
    }
    out.extend([8, 8]);
    out
}
fn snapshot(dir: &Path) -> Result<Option<Vec<u8>>> {
    let p = dir.join("shortcuts.vdf");
    Ok(if p.try_exists()? {
        Some(fs::read(p)?)
    } else {
        None
    })
}
pub fn read(dir: &Path) -> Result<Vec<Entry>> {
    snapshot(dir)?.map_or(Ok(vec![]), |b| parse(&b))
}
fn same(e: &Entry, g: &Game) -> bool {
    let opts = e.uri.to_lowercase().replace("%3a", ":");
    let prefix = g.uri.split('?').next().unwrap().to_lowercase();
    let app = prefix.rsplit(':').next().unwrap();
    opts.contains(&prefix) || opts.contains(&format!("com.epicgames.launcher://apps/{app}?"))
}
pub fn status(entries: &[Entry], g: &Game) -> Status {
    if let Some(e) = entries.iter().find(|e| same(e, g)) {
        if e.owned && e.uri == g.uri {
            return Status::Managed;
        }
        return Status::Existing;
    }
    if entries.iter().any(|e| {
        e.exe
            .trim_matches('"')
            .eq_ignore_ascii_case(&g.exe.to_string_lossy())
    }) {
        return Status::Existing;
    }
    if entries
        .iter()
        .any(|e| e.name.eq_ignore_ascii_case(&g.title))
    {
        return Status::Conflict;
    }
    Status::New
}
fn make(g: &Game, launcher: &Path, id: u32) -> Result<Entry> {
    let mut body = vec![];
    for (key, n) in [
        ("appid", id),
        ("IsHidden", 0),
        ("AllowDesktopConfig", 1),
        ("AllowOverlay", 1),
        ("OpenVR", 0),
        ("Devkit", 0),
        ("DevkitOverrideAppID", 0),
        ("LastPlayTime", 0),
    ] {
        body.extend(format!("\x02{key}\0").as_bytes());
        body.extend(n.to_le_bytes());
    }
    for (k, v) in [
        ("AppName", g.title.clone()),
        ("Exe", format!("\"{}\"", launcher.display())),
        (
            "StartDir",
            format!(
                "\"{}\"",
                launcher
                    .parent()
                    .context(tr("런처 경로 오류", "Invalid launcher path"))?
                    .display()
            ),
        ),
        ("icon", g.exe.display().to_string()),
        ("ShortcutPath", String::new()),
        ("LaunchOptions", g.uri.clone()),
        ("DevkitGameID", String::new()),
        ("FlatpakAppID", String::new()),
    ] {
        ensure!(
            !v.contains('\0'),
            tr("잘못된 게임 정보", "Invalid game data")
        );
        body.extend(format!("\x01{k}\0{v}\0").as_bytes());
    }
    body.extend(b"\0tags\0\x010\0EpicToSteam\0\x08\x08");
    let mut e = Entry::default();
    object(&mut body.as_slice(), &mut e, 0, false)?;
    e.body = body;
    Ok(e)
}
fn stopped() -> Result<()> {
    let out = Command::new(
        std::path::PathBuf::from(
            std::env::var_os("SystemRoot")
                .context(tr("Windows 경로 오류", "Invalid Windows path"))?,
        )
        .join("System32/tasklist.exe"),
    )
    .args(["/FI", "IMAGENAME eq steam.exe", "/FO", "CSV", "/NH"])
    .creation_flags(0x08000000)
    .output()?;
    ensure!(
        out.status.success()
            && !String::from_utf8_lossy(&out.stdout)
                .to_lowercase()
                .contains("\"steam.exe\""),
        tr(
            "Steam 메뉴에서 Steam 종료를 선택한 후 다시 시도하세요.",
            "Choose Exit from the Steam menu, then try again."
        )
    );
    Ok(())
}
pub fn apply(dir: &Path, games: &[Game], remove: bool) -> Result<usize> {
    let account = dir
        .parent()
        .and_then(Path::file_name)
        .context(tr("프로필 오류", "Invalid Steam profile"))?;
    let root = library::home().join("backups").join(account);
    change(dir, games, remove, &root, &library::launcher()?, stopped)
}
fn change(
    dir: &Path,
    games: &[Game],
    remove: bool,
    root: &Path,
    launcher: &Path,
    guard: impl Fn() -> Result<()>,
) -> Result<usize> {
    guard()?;
    let original = snapshot(dir)?;
    let mut entries = original.as_ref().map_or(Ok(vec![]), |b| parse(b))?;
    let grid = dir.join("grid");
    let mut additions = vec![];
    let mut deletions = vec![];
    let backup = root.join(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
            .to_string(),
    );
    for g in games {
        let state = status(&entries, g);
        if remove {
            ensure!(
                state == Status::Managed,
                tr(
                    "해제할 수 없는 게임입니다. 새로고침하세요.",
                    "Cannot remove this game. Refresh and try again."
                )
            );
            let index = entries
                .iter()
                .position(|e| e.owned && e.uri == g.uri)
                .context(tr("등록 기록 없음", "Shortcut not found"))?;
            let id = entries.remove(index).id;
            for suffix in SUFFIX {
                let name = format!("{id}{suffix}.png");
                let p = grid.join(&name);
                if p.try_exists()? {
                    let data = fs::read(&p)?;
                    if fs::read(root.join("owned").join(&name)).is_ok_and(|old| old == data) {
                        deletions.push((name, data));
                    }
                }
            }
        } else {
            ensure!(
                state == Status::New && g.exe.is_file(),
                tr(
                    "설치 또는 등록 상태가 바뀌었습니다. 새로고침하세요.",
                    "Installation or shortcut changed. Refresh and try again."
                )
            );
            let mut id =
                crc32fast::hash(format!("\"{}\"{}", launcher.display(), g.title).as_bytes())
                    | 0x80000000;
            let names = if grid.try_exists()? {
                fs::read_dir(&grid)?
                    .map(|x| x.map(|f| f.file_name().to_string_lossy().into_owned()))
                    .collect::<std::io::Result<Vec<_>>>()?
            } else {
                vec![]
            };
            while entries.iter().any(|e| e.id == id)
                || names.iter().any(|n| n.starts_with(&id.to_string()))
            {
                id = id.wrapping_add(1) | 0x80000000;
            }
            entries.push(make(g, launcher, id)?);
            for (i, suffix) in SUFFIX.iter().enumerate() {
                if let Some(p) = &g.images[i] {
                    additions.push((format!("{id}{suffix}.png"), fs::read(p)?));
                }
            }
        }
    }
    let output = encode(&entries);
    parse(&output)?;
    fs::create_dir_all(&backup)?;
    if let Some(data) = &original {
        fs::write(backup.join("shortcuts.vdf"), data)?
    } else {
        fs::write(backup.join("no-previous-file"), [])?
    }
    fs::create_dir_all(root.join("owned"))?;
    fs::create_dir_all(&grid)?;
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    staged.write_all(&output)?;
    staged.as_file().sync_all()?;
    let mut created = vec![];
    let mut removed = vec![];
    let result = (|| -> Result<()> {
        guard()?;
        ensure!(
            snapshot(dir)? == original,
            tr("Steam 파일 변경 감지", "Steam file changed")
        );
        for (name, data) in &additions {
            let p = grid.join(name);
            let mut f = fs::File::create_new(&p)?;
            created.push(p);
            f.write_all(data)?;
            fs::write(root.join("owned").join(name), data)?;
        }
        for (name, data) in &deletions {
            let p = grid.join(name);
            ensure!(
                fs::read(&p)? == *data,
                tr("이미지 변경 감지", "Artwork changed")
            );
            fs::write(backup.join(name), data)?;
            fs::remove_file(&p)?;
            removed.push(name);
        }
        ensure!(
            snapshot(dir)? == original,
            tr("Steam 파일 변경 감지", "Steam file changed")
        );
        staged.persist(dir.join("shortcuts.vdf"))?;
        Ok(())
    })();
    if let Err(err) = result {
        for p in created {
            let _ = fs::remove_file(p);
        }
        for name in removed {
            let _ = fs::copy(backup.join(name), grid.join(name));
        }
        return Err(err.context(format!(
            "{} {}",
            tr("백업 위치", "Backup folder"),
            backup.display()
        )));
    }
    Ok(additions.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() -> Result<()> {
        let t = tempfile::tempdir()?;
        let dir = t.path();
        let backup = dir.join("backup");
        let exe = dir.join("game.exe");
        fs::write(&exe, [])?;
        let img = dir.join("test.png");
        image::RgbImage::new(4, 4).save(&img)?;
        let g = Game {
            title: "게임".into(),
            uri: "com.epicgames.launcher://apps/x:y:abc?action=launch".into(),
            exe: exe.clone(),
            images: std::array::from_fn(|_| Some(img.clone())),
            ..Default::default()
        };
        let games = std::slice::from_ref(&g);
        let old = encode(&[make(
            &Game {
                title: "Other".into(),
                uri: "other".into(),
                ..Default::default()
            },
            &dir.join("other.exe"),
            123,
        )?]);
        fs::write(dir.join("shortcuts.vdf"), &old)?;
        let run = |remove| change(dir, games, remove, &backup, &exe, || Ok(()));
        assert!(change(dir, games, false, &backup, &exe, || anyhow::bail!(
            "running"
        ))
        .is_err());
        assert_eq!(run(false)?, 4);
        let entries = read(dir)?;
        assert_eq!(status(&entries, &g), Status::Managed);
        assert!(run(false).is_err());
        let p = dir.join("grid").join(format!("{}p.png", entries[1].id));
        fs::write(&p, b"custom")?;
        run(true)?;
        assert_eq!(snapshot(dir)?.unwrap(), old);
        assert_eq!(fs::read(p)?, b"custom");
        assert_eq!(fs::read_dir(dir.join("grid"))?.count(), 1);
        assert!(run(true).is_err());
        Ok(())
    }
    #[test]
    fn bad_input() {
        assert!(parse(b"\0shortcuts\0\x00").is_err());
    }
    #[test]
    fn existing() {
        let g = Game {
            title: "Existing".into(),
            exe: "x.exe".into(),
            uri: "com.epicgames.launcher://apps/a:b:c?action=launch".into(),
            ..Default::default()
        };
        assert_eq!(
            status(
                &[Entry {
                    uri: g.uri.replace(':', "%3A").replacen("%3A", ":", 1),
                    ..Default::default()
                }],
                &g
            ),
            Status::Existing
        );
        assert_eq!(
            status(
                &[Entry {
                    name: g.title.clone(),
                    ..Default::default()
                }],
                &g
            ),
            Status::Conflict
        );
    }
}
