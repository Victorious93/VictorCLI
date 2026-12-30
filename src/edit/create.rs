//! Publish new files without replacing an existing directory entry.
use super::*;
use fs::AtFlags;
use rustix::io::Errno;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    content: String,
}

#[derive(Serialize, Deserialize)]
pub struct Creation {
    directory: PathBuf,
    path: PathBuf,
    content: String,
    dirs: Vec<PathBuf>,
    identity: Option<(u64, u64, i64, i64)>,
}

fn identity(file: &File) -> Result<(u64, u64, i64, i64)> {
    let m = file.metadata()?;
    Ok((m.dev(), m.ino(), m.mtime(), m.mtime_nsec()))
}

fn inspect(path: &Path) -> Result<Vec<PathBuf>> {
    if !plan::allowed(path)
        || path.components().count() > 32
        || !path.components().all(|c| matches!(c, Component::Normal(_)))
        || path.iter().any(|p| {
            matches!(
                p.to_str(),
                Some("target" | "node_modules" | "build" | "dist" | "vendor" | "__pycache__")
            )
        })
    {
        return Err(
            "Choose a relative source path outside hidden and generated directories.".into(),
        );
    }
    let mut dir = File::open(".")?;
    let mut prefix = PathBuf::new();
    let mut missing = vec![];
    for component in path
        .parent()
        .ok_or("Missing parent")?
        .iter()
        .chain(std::iter::once(path.file_name().ok_or("Missing filename")?))
    {
        if missing.is_empty() {
            match fs::statat(&dir, ".gitignore", AtFlags::SYMLINK_NOFOLLOW) {
                Ok(stat) => {
                    if !fs::FileType::from_raw_mode(stat.st_mode).is_file() {
                        return Err("Unsafe ignore file.".into());
                    }
                    let (rules, err) = ignore::gitignore::Gitignore::new(prefix.join(".gitignore"));
                    if let Some(e) = err {
                        return Err(e.into());
                    }
                    if rules.matched_path_or_any_parents(path, false).is_ignore() {
                        return Err("Ignored target.".into());
                    }
                }
                Err(Errno::NOENT) => {}
                Err(e) => return Err(e.into()),
            }
        }
        prefix.push(component);
        if prefix == path {
            if missing.is_empty() {
                match fs::statat(&dir, component, AtFlags::SYMLINK_NOFOLLOW) {
                    Err(Errno::NOENT) => {}
                    Ok(_) => return Err("Destination already exists.".into()),
                    Err(e) => return Err(e.into()),
                }
            }
            break;
        }
        if missing.is_empty() {
            match fs::openat(&dir, component, FLAGS | OFlags::DIRECTORY, Mode::empty()) {
                Ok(fd) => {
                    dir = fd.into();
                    continue;
                }
                Err(Errno::NOENT) => {}
                Err(e) => return Err(e.into()),
            }
        }
        missing.push(prefix.clone());
    }
    Ok(missing)
}

impl Creation {
    pub fn prepare(path: &str, parents: bool) -> Result<Self> {
        if path.ends_with('/') || path.split('/').any(|p| p.is_empty() || p == ".") {
            return Err("Invalid file path.".into());
        }
        let path = PathBuf::from(path);
        let dirs = inspect(&path)?;
        if !parents && !dirs.is_empty() {
            return Err("Missing parent directory. Use --parents.".into());
        }
        Ok(Self {
            directory: env::current_dir()?,
            path,
            dirs,
            content: String::new(),
            identity: None,
        })
    }
    pub fn propose(&mut self, response: &str) -> Result<()> {
        let proposal: Proposal = serde_json::from_str(response)
            .map_err(|_| "Expected only a JSON content string field.")?;
        self.set_text(proposal.content)
    }
    pub fn set_text(&mut self, text: String) -> Result<()> {
        if !valid(&text) {
            return Err("Expected nonempty eligible UTF-8 text up to 60,000 bytes.".into());
        }
        self.content = text;
        Ok(())
    }
    pub fn preview(&self) -> String {
        let mut out = String::new();
        let undo = self.identity.is_some();
        if !undo {
            for d in &self.dirs {
                out.push_str(&format!("Create directory {d:?}\n"));
            }
        }
        out.push_str(&format!(
            "{} file {:?}\n",
            if undo { "Remove" } else { "Create" },
            self.path
        ));
        for line in self.content.split_inclusive('\n') {
            out.push_str(&format!("{} {line:?}\n", if undo { '-' } else { '+' }));
        }
        out
    }
    pub fn apply(mut self) -> Result<String> {
        if self.identity.is_some()
            || !valid(&self.content)
            || env::current_dir()? != self.directory
            || inspect(&self.path)? != self.dirs
        {
            return Err("Destination changed. Preview again.".into());
        }
        let state = File::open(sessions::directory(true)?)?;
        let id = format!(
            "c{}",
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        );
        let mut created = Vec::new();
        let mut checkpoint_created = false;
        let result = (|| -> Result<()> {
            for d in &self.dirs {
                let dir = parent(d)?;
                let name = d.file_name().ok_or("Invalid directory")?;
                fs::mkdirat(&dir, name, Mode::from_raw_mode(0o700))?;
                created.push((dir, name.to_owned()));
            }
            let dir = parent(&self.path)?;
            let tmp = format!(".victor-{id}.tmp");
            let mut file = File::from(fs::openat(&dir, &tmp, CREATE, Mode::from_raw_mode(0o600))?);
            let result = (|| -> Result<()> {
                file.write_all(self.content.as_bytes())?;
                file.sync_all()?;
                self.identity = Some(identity(&file)?);
                let mut checkpoint = File::from(fs::openat(
                    &state,
                    format!("{id}.edit"),
                    CREATE,
                    Mode::from_raw_mode(0o600),
                )?);
                checkpoint_created = true;
                serde_json::to_writer(&mut checkpoint, &self)?;
                checkpoint.sync_all()?;
                state.sync_all()?;
                // linkat fails on any existing destination, including dangling symlinks.
                fs::linkat(
                    &dir,
                    &tmp,
                    &dir,
                    self.path.file_name().ok_or("Invalid name")?,
                    AtFlags::empty(),
                )?;
                Ok(())
            })();
            let _ = fs::unlinkat(&dir, &tmp, AtFlags::empty());
            result
        })();
        if result.is_err() {
            if checkpoint_created {
                let _ = fs::unlinkat(&state, format!("{id}.edit"), AtFlags::empty());
            }
            for (dir, name) in created.into_iter().rev() {
                let _ = fs::unlinkat(dir, name, AtFlags::REMOVEDIR);
            }
        }
        result?;
        Ok(id)
    }
    fn check(&self) -> Result<File> {
        if self.directory != env::current_dir()? || !valid(&self.content) {
            return Err("Invalid creation checkpoint.".into());
        }
        eligible(self.path.to_str().ok_or("Invalid path")?)?;
        let dir = parent(&self.path)?;
        let f = File::from(fs::openat(
            &dir,
            self.path.file_name().ok_or("Invalid name")?,
            FLAGS,
            Mode::empty(),
        )?);
        if self.identity != Some(identity(&f)?)
            || current(&dir, &self.path)? != (self.content.clone(), 0o600)
        {
            return Err("Created file changed. Refusing removal.".into());
        }
        Ok(dir)
    }
    pub fn undo(id: &str) -> Result<Self> {
        if !id.starts_with('c') || id[1..].parse::<u128>().is_err() {
            return Err("Invalid creation ID.".into());
        }
        let file = File::from(fs::open(
            sessions::directory(false)?.join(format!("{id}.edit")),
            FLAGS,
            Mode::empty(),
        )?);
        let meta = file.metadata()?;
        if !meta.is_file() || !sessions::private(&meta) || meta.nlink() != 1 || meta.len() > LIMIT {
            return Err("Unsafe checkpoint.".into());
        }
        let item: Self = serde_json::from_reader(file.take(LIMIT))?;
        item.check()?;
        Ok(item)
    }
    pub fn remove(self) -> Result<()> {
        let dir = self.check()?;
        fs::unlinkat(
            dir,
            self.path.file_name().ok_or("Invalid name")?,
            AtFlags::empty(),
        )?;
        Ok(())
    }
}
