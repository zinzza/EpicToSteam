//! Steam lifecycle for one explicitly confirmed library change.
use crate::lang::tr;
use anyhow::{ensure, Context, Result};
use std::{
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prompt {
    pub pid: Option<u32>,
    pub restart: bool,
}
impl Prompt {
    pub fn new(pid: Option<u32>) -> Self {
        Self {
            pid,
            restart: pid.is_some(),
        }
    }
}

fn pids() -> Result<Vec<u32>> {
    let tasklist = PathBuf::from(
        std::env::var_os("SystemRoot").context(tr("Windows 경로 오류", "Invalid Windows path"))?,
    )
    .join("System32/tasklist.exe");
    let out = Command::new(tasklist)
        .args(["/FI", "IMAGENAME eq steam.exe", "/FO", "CSV", "/NH"])
        .creation_flags(0x08000000)
        .output()?;
    let msg = tr(
        "Steam 실행 상태를 확인하지 못했습니다.",
        "Could not check Steam's status.",
    );
    ensure!(out.status.success() && !out.stdout.is_empty(), msg);
    let mut ids = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut fields = line.split(',').map(|s| s.trim().trim_matches('"'));
        if fields
            .next()
            .is_some_and(|v| v.eq_ignore_ascii_case("steam.exe"))
        {
            ids.push(fields.next().context(msg)?.parse().context(msg)?);
        }
    }
    Ok(ids)
}

pub fn current() -> Result<Option<u32>> {
    let ids = pids()?;
    ensure!(
        ids.len() <= 1,
        tr(
            "Steam 프로세스가 여러 개입니다. 잠시 후 다시 시도하세요.",
            "Multiple Steam processes found. Try again shortly."
        )
    );
    Ok(ids.first().copied())
}

pub trait Client {
    fn pid(&self) -> Result<Option<u32>>;
    fn request_exit(&self) -> Result<()>;
    fn running(&self) -> Result<bool> {
        Ok(self.pid()?.is_some())
    }
    fn start(&self) -> Result<()>;
    fn pause(&self) {
        std::thread::sleep(Duration::from_millis(500));
    }
}
pub struct Windows;
fn steam_command() -> Result<Command> {
    let path: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")?
        .get_value("SteamExe")?;
    let path = PathBuf::from(path);
    ensure!(
        path.is_absolute()
            && path.is_file()
            && path
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("steam.exe")),
        tr(
            "Steam 실행 파일을 찾지 못했습니다.",
            "Steam executable not found."
        )
    );
    let mut cmd = Command::new(&path);
    cmd.current_dir(path.parent().unwrap());
    Ok(cmd)
}
impl Client for Windows {
    fn pid(&self) -> Result<Option<u32>> {
        current()
    }
    fn running(&self) -> Result<bool> {
        // The -shutdown helper can briefly coexist with the original client.
        Ok(!pids()?.is_empty())
    }
    fn request_exit(&self) -> Result<()> {
        steam_command()?.arg("-shutdown").spawn().context(tr(
            "Steam 종료 요청 실패",
            "Could not request Steam shutdown",
        ))?;
        Ok(())
    }
    fn start(&self) -> Result<()> {
        steam_command()?.spawn()?;
        Ok(())
    }
}

pub struct Outcome {
    pub change: Result<usize>,
    pub restart: Option<Result<()>>,
}
pub fn run(
    client: &impl Client,
    approved: Prompt,
    timeout: Duration,
    write: impl FnOnce() -> Result<usize>,
) -> Result<Outcome> {
    ensure!(
        client.pid()? == approved.pid,
        tr(
            "Steam 실행 상태가 바뀌었습니다. 다시 확인해 주세요.",
            "Steam's status changed. Please confirm again."
        )
    );
    if approved.pid.is_some() {
        client.request_exit()?;
        let start = Instant::now();
        loop {
            if !client.running()? {
                break;
            }
            ensure!(
                start.elapsed() < timeout,
                tr(
                    "Steam이 종료되지 않아 라이브러리를 변경하지 않았습니다.",
                    "Steam did not exit. Your library was not changed."
                )
            );
            client.pause();
        }
    }
    // Restore the user's previous session even when the file transaction fails.
    let change = write();
    let restart = if approved.pid.is_some() && approved.restart {
        Some(client.pid().and_then(|pid| {
            if pid.is_some() {
                Ok(())
            } else {
                client.start()
            }
        }))
    } else {
        None
    };
    Ok(Outcome { change, restart })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Mock {
        states: RefCell<Vec<Option<u32>>>,
        calls: RefCell<String>,
        fail_start: bool,
    }
    impl Mock {
        fn new(states: &[Option<u32>]) -> Self {
            Self {
                states: RefCell::new(states.iter().rev().copied().collect()),
                calls: RefCell::new(String::new()),
                fail_start: false,
            }
        }
        fn record(&self, c: char) {
            self.calls.borrow_mut().push(c)
        }
    }
    impl Client for Mock {
        fn pid(&self) -> Result<Option<u32>> {
            Ok(self.states.borrow_mut().pop().unwrap())
        }
        fn request_exit(&self) -> Result<()> {
            self.record('Q');
            Ok(())
        }
        fn start(&self) -> Result<()> {
            self.record('R');
            ensure!(!self.fail_start, "start failed");
            Ok(())
        }
        fn pause(&self) {}
    }
    #[test]
    fn order_and_opt_out() -> Result<()> {
        let on = Some(10);
        for (states, expected, restart) in [
            (vec![on, on, None, None], "QWR", true),
            (vec![on, None], "QW", false),
            (vec![None], "W", true),
            (vec![on, None, on], "QW", true),
        ] {
            let c = Mock::new(&states);
            let result = run(
                &c,
                Prompt {
                    pid: states[0],
                    restart,
                },
                Duration::from_secs(2),
                || {
                    c.record('W');
                    Ok(4)
                },
            )?;
            assert_eq!(result.change?, 4);
            assert_eq!(*c.calls.borrow(), expected);
        }
        Ok(())
    }
    #[test]
    fn no_write_after_timeout_or_pid_change() {
        for (before, states, expected) in [
            (None, vec![Some(2)], ""),
            (Some(1), vec![Some(2)], ""),
            (Some(1), vec![Some(1), Some(1)], "Q"),
        ] {
            let c = Mock::new(&states);
            assert!(run(&c, Prompt::new(before), Duration::ZERO, || panic!(
                "unexpected write"
            ))
            .is_err());
            assert_eq!(*c.calls.borrow(), expected);
        }
    }
    #[test]
    fn separate_failures() -> Result<()> {
        for failed in [true, false] {
            let mut c = Mock::new(&[Some(1), None, None]);
            c.fail_start = !failed;
            let out = run(&c, Prompt::new(Some(1)), Duration::ZERO, || {
                c.record('W');
                ensure!(!failed, "write failed");
                Ok(4)
            })?;
            assert_eq!(out.change.is_err(), failed);
            assert_ne!(out.restart.unwrap().is_err(), failed);
            assert_eq!(*c.calls.borrow(), "QWR");
        }
        Ok(())
    }
    #[test]
    #[ignore]
    fn read_only_windows() -> Result<()> {
        current()?;
        steam_command()?;
        Ok(())
    }
}
