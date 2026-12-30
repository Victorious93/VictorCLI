//! Match untrusted diagnostic locations against workspace paths without opening
//! a file named directly by the log.
use crate::{Result, plan};
use std::{
    collections::{HashMap, HashSet},
    env,
    path::{Component, Path},
};

pub struct Location {
    pub path: String,
    pub line: u32,
}

fn parse(line: &str) -> Option<(&str, u32)> {
    let s = line.trim();
    let (name, number) = if let Some(frame) = s.strip_prefix("File \"") {
        frame.split_once("\", line ")?
    } else {
        let s = s
            .strip_prefix("-->")
            .or_else(|| s.strip_prefix(":::"))
            .or_else(|| s.strip_prefix("e: "))
            .unwrap_or(s)
            .trim_start();
        let s = s.strip_prefix("file://").unwrap_or(s);
        let (name, number) = s.split_once(':')?;
        (name, number.trim_start().trim_start_matches('('))
    };
    let n = number
        .split([':', ',', ')', ' '])
        .next()?
        .parse::<u32>()
        .ok()?;
    (n > 0).then_some((name, n))
}

pub fn locate(log: &str) -> Result<Vec<Location>> {
    let root = env::current_dir()?;
    let mut positions = HashMap::new();
    let mut order = Vec::new();
    for line in log.lines() {
        let Some((raw, n)) = parse(line) else {
            continue;
        };
        let path = Path::new(raw);
        let relative = if path.is_absolute() {
            let Ok(path) = path.strip_prefix(&root) else {
                continue;
            };
            path
        } else {
            path.strip_prefix(".").unwrap_or(path)
        };
        if !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
            || !plan::allowed(relative)
        {
            continue;
        }
        if let std::collections::hash_map::Entry::Vacant(e) = positions.entry(relative) {
            e.insert(n);
            order.push(relative);
        }
    }
    if order.is_empty() {
        return Ok(vec![]);
    }
    let mut found = HashSet::new();
    for item in plan::walker().take(20000) {
        let entry = item?;
        if let Some(err) = entry.error() {
            return Err(format!("Invalid ignore rules: {err}").into());
        }
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let path = entry.path().strip_prefix(".")?;
        if positions.contains_key(path) {
            found.insert(path.to_owned());
        }
    }
    Ok(order
        .into_iter()
        .filter(|p| found.contains(*p))
        .map(|p| Location {
            path: p.to_string_lossy().into_owned(),
            line: positions[p],
        })
        .collect())
}
