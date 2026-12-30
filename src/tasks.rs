//! Fixed project task recipes. Executing one runs project code with user privileges.
use crate::{Result, sessions};
use rustix::process::{Pid, Signal, kill_process_group};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::{
        fs::OpenOptionsExt,
        process::{CommandExt, ExitStatusExt},
    },
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy)]
pub struct Task {
    pub system: &'static str,
    pub action: &'static str,
    argv: &'static [&'static str],
}
impl Task {
    pub fn command(self) -> String {
        self.argv.join(" ")
    }
}
fn regular(name: &str) -> bool {
    Path::new(name)
        .symlink_metadata()
        .is_ok_and(|m| m.is_file())
}
pub fn detect() -> Vec<Task> {
    let mut tasks = Vec::new();
    if regular("Cargo.toml") {
        let locked = regular("Cargo.lock");
        tasks.push(Task {
            system: "cargo",
            action: "build",
            argv: if locked {
                &["cargo", "build", "--locked"]
            } else {
                &["cargo", "build"]
            },
        });
        tasks.push(Task {
            system: "cargo",
            action: "test",
            argv: if locked {
                &["cargo", "test", "--locked"]
            } else {
                &["cargo", "test"]
            },
        });
    }
    if regular("gradlew")
        && [
            "settings.gradle",
            "settings.gradle.kts",
            "build.gradle",
            "build.gradle.kts",
        ]
        .iter()
        .any(|p| regular(p))
    {
        tasks.push(Task {
            system: "gradle",
            action: "build",
            argv: &["./gradlew", "--no-daemon", "assemble"],
        });
        tasks.push(Task {
            system: "gradle",
            action: "test",
            argv: &["./gradlew", "--no-daemon", "test"],
        });
    }
    if [
        "pyproject.toml",
        "setup.py",
        "setup.cfg",
        "requirements.txt",
        "pytest.ini",
    ]
    .iter()
    .any(|p| regular(p))
    {
        let pytest = regular("pytest.ini");
        let tests = Path::new("tests")
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir());
        tasks.push(Task {
            system: "python",
            action: "test",
            argv: if pytest {
                &["python3", "-m", "pytest"]
            } else if tests {
                &["python3", "-m", "unittest", "discover", "-s", "tests"]
            } else {
                &["python3", "-m", "unittest", "discover"]
            },
        });
    }
    tasks
}

pub fn history() -> Result<Vec<String>> {
    let dir = sessions::directory(false)?;
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let mut rows = vec![];
    for item in fs::read_dir(dir)? {
        let item = item?;
        if let Some(name) = item
            .file_name()
            .to_str()
            .and_then(|s| s.strip_suffix(".run"))
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && item.file_type()?.is_file()
        {
            rows.push(name.replace('-', " "));
        }
    }
    rows.sort_unstable_by(|a, b| b.cmp(a));
    rows.truncate(30);
    Ok(rows)
}

fn record(task: Task, code: u8, elapsed: Duration) -> Result<()> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let name = format!(
        "{stamp}-{}-{}-exit-{code}-{}ms.run",
        task.system,
        task.action,
        elapsed.as_millis()
    );
    let f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(sessions::directory(true)?.join(name))?;
    f.sync_all()?;
    Ok(())
}

pub fn execute(
    task: Task,
    timeout: Duration,
    log: bool,
    cancelled: impl Fn() -> bool,
) -> Result<u8> {
    let start = Instant::now();
    let mut child = Command::new(task.argv[0])
        .args(&task.argv[1..])
        .stdin(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| format!("Could not start {}: {e}", task.argv[0]))?;
    let group = Pid::from_raw(child.id() as i32).ok_or("Invalid child PID")?;
    let code = loop {
        if let Some(status) = child.try_wait()? {
            break status
                .code()
                .unwrap_or_else(|| 128 + status.signal().unwrap_or(1)) as u8;
        }
        let interrupted = cancelled();
        if interrupted || start.elapsed() >= timeout {
            // Keep the leader unreaped until the final signal to prevent PID reuse.
            let _ = kill_process_group(group, Signal::TERM);
            std::thread::sleep(Duration::from_millis(300));
            let _ = kill_process_group(group, Signal::KILL);
            let _ = child.kill();
            child.wait()?;
            break if interrupted { 130 } else { 124 };
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let elapsed = start.elapsed();
    if log && let Err(e) = record(task, code, elapsed) {
        writeln!(io::stderr(), "Could not record task result: {e}")?;
    }
    eprintln!(
        "{} {} · exit {code} · {:.2}s",
        task.system,
        task.action,
        elapsed.as_secs_f32()
    );
    Ok(code)
}
