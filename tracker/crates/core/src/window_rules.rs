//! A person's own rules for window labels: this program, or this site, is for that. Kept on this computer. A rule only
//! chooses which of the fixed labels is noted while window kinds is on; no rule of counting reads a label.

use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::event::Category;

pub const FILE: &str = "window-rules.json";
pub const MAX_RULES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Match {
    Program,
    Site,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub kind: Match,
    pub name: String,
    pub label: Category,
}

/// The label a person typed, as it is written in the log: `video`, `code_review` and so on.
pub fn label(text: &str) -> Result<Category> {
    let text = text.to_ascii_lowercase().replace('-', "_");
    let label: Category = serde_json::from_value(text.clone().into()).unwrap_or(Category::Unknown);
    if label == Category::Unknown {
        bail!("{text:?} is not a label: video, social, game, chat, debugging, code_review, deploying, planning, design, meeting or mail");
    }
    Ok(label)
}

/// A program as the tracker names it (`obs64`), or a site's host (`example.com`), from what a person typed.
pub fn name(kind: Match, text: &str) -> Result<String> {
    let text = text.trim().to_lowercase();
    match kind {
        Match::Program => {
            let file = text.rsplit(['/', '\\']).next().unwrap_or_default().replace(' ', "-");
            let name = file.strip_suffix(".exe").unwrap_or(&file);
            if name.is_empty() || name.len() > 100 || name.chars().any(char::is_control) {
                bail!("a program rule takes a program's name, such as obs64");
            }
            Ok(name.to_string())
        }
        Match::Site => {
            let rest = text.split_once("://").map_or(text.as_str(), |(_, rest)| rest);
            let host = rest.split(['/', '?', '#', ':']).next().unwrap_or_default();
            let host = host.strip_prefix("www.").unwrap_or(host).trim_end_matches('.');
            let plain = host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
            if !plain || !host.contains('.') || host.starts_with('.') || host.len() > 253 {
                bail!("a site rule takes a site's name, such as example.com");
            }
            Ok(host.to_string())
        }
    }
}

pub fn load(dir: &Path) -> Result<Vec<Rule>> {
    match std::fs::read(dir.join(FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).with_context(|| format!("reading {FILE}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).with_context(|| format!("reading {FILE}")),
    }
}

fn save(dir: &Path, rules: &[Rule]) -> Result<()> {
    crate::paths::ensure_data_dir_at(dir)?;
    crate::account::atomic_write_private(&dir.join(FILE), &serde_json::to_vec_pretty(rules)?)
        .with_context(|| format!("writing {FILE}"))
}

/// Takes the place of an earlier rule for the same program or site.
pub fn add(dir: &Path, kind: Match, text: &str, as_label: &str) -> Result<Rule> {
    let rule = Rule { kind, name: name(kind, text)?, label: label(as_label)? };
    let mut rules = load(dir)?;
    rules.retain(|r| (r.kind, &r.name) != (rule.kind, &rule.name));
    if rules.len() >= MAX_RULES {
        bail!("{MAX_RULES} rules exist already. Remove some first.");
    }
    rules.push(rule.clone());
    save(dir, &rules)?;
    Ok(rule)
}

/// `number` is the rule's place in the list, from 1.
pub fn remove(dir: &Path, number: usize) -> Result<Rule> {
    let mut rules = load(dir)?;
    if !(1..=rules.len()).contains(&number) {
        bail!("there is no rule {number}; parallax window-kinds rule list shows them");
    }
    let gone = rules.remove(number - 1);
    save(dir, &rules)?;
    Ok(gone)
}

/// A program's label by the person's rules. `app` is the program's name, `wclass` its window class where there is one.
pub fn for_program(rules: &[Rule], app: &str, wclass: &str) -> Option<Category> {
    let (app, wclass) = (app.to_lowercase(), wclass.to_lowercase());
    rules.iter().find(|r| r.kind == Match::Program && (r.name == app || r.name == wclass)).map(|r| r.label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_kept_replaced_and_removed() {
        let dir = std::env::temp_dir().join(format!("parallax-window-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(load(&dir).unwrap().is_empty());
        add(&dir, Match::Program, r"C:\Tools\OBS64.exe", "video").unwrap();
        add(&dir, Match::Site, "https://www.Example.com/path?q=1", "code-review").unwrap();
        add(&dir, Match::Program, "obs64", "meeting").unwrap();
        let rules = load(&dir).unwrap();
        assert_eq!(rules.len(), 2);
        assert_eq!((rules[0].name.as_str(), rules[0].label), ("example.com", Category::CodeReview));
        assert_eq!(for_program(&rules, "OBS64", ""), Some(Category::Meeting));
        assert_eq!(for_program(&rules, "example.com", ""), None, "a site rule names no program");
        assert!(remove(&dir, 3).is_err() && remove(&dir, 0).is_err());
        assert_eq!(remove(&dir, 1).unwrap().name, "example.com");
        assert!(add(&dir, Match::Program, "x", "unknown").is_err());
        assert!(add(&dir, Match::Program, "x", "work").is_err());
        for bad in ["localhost", "", ".com", "a b.com"] {
            assert!(name(Match::Site, bad).is_err(), "{bad:?}");
        }
        std::fs::remove_dir_all(dir).ok();
    }
}
