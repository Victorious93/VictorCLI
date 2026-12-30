//! Explicit, private snapshots scoped to the current working directory.
use crate::{Message, Ollama, Result, Session};
use serde::Deserialize;
use std::{
    env,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub(crate) fn private(meta: &fs::Metadata) -> bool {
    meta.uid() == rustix::process::geteuid().as_raw() && meta.mode() & 0o077 == 0
}

pub(crate) fn directory(create: bool) -> Result<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".local/state"))
        })
        .ok_or("Set HOME or XDG_STATE_HOME to an absolute directory.")?;
    let meta = fs::metadata(".")?;
    let mut dir = base;
    for part in [
        "victor".to_string(),
        format!("{}-{}", meta.dev(), meta.ino()),
    ] {
        dir.push(part);
        if create {
            DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
        }
        match dir.symlink_metadata() {
            Ok(m) if m.is_dir() && private(&m) => {}
            Err(e) if !create && e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("Session directories must be private, owned and not symlinks.".into()),
        }
    }
    Ok(dir)
}
fn path(name: &str, create: bool) -> Result<PathBuf> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Use 1-64 letters, digits, underscores or hyphens for a session name.".into());
    }
    Ok(directory(create)?.join(format!("{name}.json")))
}

pub fn list() -> Result<Vec<String>> {
    let dir = directory(false)?;
    if !dir.try_exists()? {
        return Ok(vec![]);
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Some(name) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.strip_suffix(".json"))
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

impl Session<'_> {
    pub fn save(&self, name: &str) -> Result<()> {
        if self.history.is_empty() {
            return Err("No completed turns to save.".into());
        }
        let data = serde_json::to_vec(
            &serde_json::json!({"directory":env::current_dir()?,"history":self.history,"model":self.model}),
        )?;
        let dest = path(name, true)?;
        let mut f = OpenOptions::new()
            .mode(0o600)
            .create_new(true)
            .write(true)
            .open(&dest)?;
        if let Err(e) = f.write_all(&data).and_then(|_| f.sync_all()) {
            let _ = fs::remove_file(dest);
            return Err(e.into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct Saved {
    directory: PathBuf,
    model: String,
    history: Vec<Message>,
}
impl Saved {
    pub fn load(name: &str) -> Result<Self> {
        let file = File::from(rustix::fs::open(
            path(name, false)?,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::NONBLOCK
                | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )?);
        let meta = file.metadata()?;
        if !meta.is_file() || !private(&meta) || meta.nlink() != 1 || meta.len() > 1048576 {
            return Err("Unsafe session file.".into());
        }
        let saved: Self = serde_json::from_reader(file.take(1048576))?;
        let h = &saved.history;
        if saved.directory != Path::new(&env::current_dir()?)
            || h.is_empty()
            || h.len() > 16
            || !h.len().is_multiple_of(2)
            || h.iter().map(|m| m.content.len()).sum::<usize>() > 131072
            || h.iter().enumerate().any(|(i, m)| {
                m.content.trim().is_empty()
                    || m.role != if i % 2 == 0 { "user" } else { "assistant" }
            })
        {
            return Err("Invalid session or wrong working directory.".into());
        }
        Ok(saved)
    }
    pub fn transcript(&self) -> String {
        self.history
            .iter()
            .map(|m| format!("{}: {}\n", m.role, m.content))
            .collect()
    }
    pub fn resume(self, client: &Ollama) -> Result<Session<'_>> {
        let mut session = client.session(Some(&self.model))?;
        session.history = self.history;
        Ok(session)
    }
}
