//! What the server notices about a submission. Each check is a fixed rule with a fixed limit; none of them decides
//! anything, and every one says what usually explains it harmlessly. The functions here only look at what they are
//! given; `run` gathers it.

use std::collections::HashMap;

use chrono::DateTime;
use chrono_tz::Tz;
use parallax_core::{union, Interval};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::ms;
use crate::credit::local_day;
use crate::util::human;

const PROMPTS: usize = 20;
/// A pause this long ends a sitting of prompts.
const PROMPT_SITTING: f64 = 3600.0;
const BREAK: f64 = 3.0 * 3600.0;
const WITHOUT_BREAK: f64 = 24.0 * 3600.0;
const SECS_PER_OUTPUT: f64 = 5.0 * 3600.0;
const LARGE_COMMIT: i64 = 3000;
/// The repository was made this long before the first counted time.
const OLDER: f64 = 30.0 * 86_400.0;
const EVIDENCE: usize = 12;
/// Shorter prompts of one length, such as "continue", are ordinary.
const SAME_LENGTH_WORDS: i64 = 5;
/// Why a repository was not read, where that is down to the link and asking again would not help.
pub const NOT_A_REPO: &str = "this link does not lead to a repository";
pub const ELSEWHERE: &str = "not a GitHub link, so GitHub was not asked";
const FROM_GITHUB: &[&str] = &["repo_unreadable", "repo_fork", "repo_older", "repo_missing", "repo_other_people"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub text: String,
    pub day: Option<String>,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    /// The id of another account this points at. Only site reviewers are told whose it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<i64>,
    /// The program of the submission this points at. Program reviewers are only shown their own programs'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<i64>,
}

impl Item {
    pub fn new(text: impl Into<String>) -> Item {
        Item { text: text.into(), day: None, start_ms: None, end_ms: None, who: None, program: None }
    }

    pub fn on(mut self, tz: Tz, at: f64) -> Item {
        self.day = Some(local_day(tz, at).to_string());
        self
    }

    pub fn over(mut self, tz: Tz, (start, end): Interval) -> Item {
        (self.start_ms, self.end_ms) = (Some(ms(start)), Some(ms(end)));
        self.on(tz, start)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    pub id: String,
    pub level: String,
    pub title: String,
    pub explanation: String,
    pub honest: String,
    pub evidence: Vec<Item>,
    pub more: usize,
}

impl Check {
    /// What is left for someone who may only be shown these programs' submissions; `None` if that is nothing.
    pub fn limited(&self, programs: Option<&[i64]>) -> Option<Check> {
        let mut check = self.clone();
        if let Some(programs) = programs {
            check.evidence.retain(|e| e.program.is_none_or(|p| programs.contains(&p)));
        }
        (!check.evidence.is_empty()).then_some(check)
    }

    /// The `Check` shape. `names` are the usernames of the other accounts, for those who are told.
    pub fn shown(&self, names: Option<&HashMap<i64, String>>) -> Value {
        let evidence: Vec<Value> = self
            .evidence
            .iter()
            .take(EVIDENCE)
            .map(|e| {
                let text = match (e.who, names) {
                    (Some(who), Some(names)) => match names.get(&who) {
                        Some(name) => format!("{} (@{name})", e.text),
                        None => format!("{} (a deleted account)", e.text),
                    },
                    _ => e.text.clone(),
                };
                json!({ "text": text, "day": e.day, "start_ms": e.start_ms, "end_ms": e.end_ms })
            })
            .collect();
        json!({ "id": self.id, "level": self.level, "title": self.title, "explanation": self.explanation,
                "honest": self.honest, "evidence": evidence, "more": self.more + self.evidence.len().saturating_sub(EVIDENCE) })
    }

    pub fn without_names(mut self) -> Check {
        for e in &mut self.evidence {
            e.who = None;
        }
        self
    }
}

/// `(id, level, title, explanation, the usual harmless reason)`. For the signals the review page also shows, the
/// level, title and explanation come from `signals`.
pub const CATALOGUE: &[(&str, &str, &str, &str, &str)] = &[
    ("long_day", "notice", "Days over 12 hours", "More than 12 hours of focus time in one day.",
     "A hackathon or a deadline."),
    ("unbroken_input", "notice", "Input without a break for 4 hours or more", "A device sent input for four hours or more without a break.",
     "A long session with short pauses, drawing, or a game."),
    ("regular_input", "notice", "Input at an even beat", "For an hour or more, nearly every pause between seconds with input had the same length.",
     "Software that keeps a screen awake, or a controller or tool that repeats."),
    ("dense_input", "info", "Near-continuous input", "At least 20 minutes with input in nearly every second.",
     "Games, drawing, long typing, or assistive input."),
    ("missing_input", "info", "Input coverage unavailable", "Some stretches lack a usable record of input.",
     "Some systems do not let a program see input."),
    ("overlap", "notice", "Focus on two devices at once", "Focus time on two devices at the same moment for more than 10 minutes in a day. Totals count those seconds once.",
     "A test machine beside a laptop."),
    ("no_output", "notice", "Long project time with no commits or saves", "5 hours or more on a project with no commits and no saved files.",
     "Research, planning, design work, or an editor without the add-on."),
    ("commit_dates", "notice", "Commit dates that don't match when they were made", "A commit's git date is far from when the device saw it being made.",
     "Rebases and copied commits keep old dates."),
    ("blind_device", "info", "Time from devices that can't see focus or input", "Some time came from a device that could not report focus or input.",
     "Common on some Linux desktops."),
    ("late_upload", "info", "Uploaded more than 48 hours later", "Events reached the server more than 48 hours after they happened.",
     "A computer that was offline, for example while travelling."),
    ("regular_prompts", "notice", "Prompts at an even beat or of one length", "20 or more prompts in one sitting came at an even beat, or nearly all had the same number of words, five or more.",
     "Repeating a short instruction such as \"continue\", or working through a list."),
    ("no_long_break", "notice", "No long break for over a day", "More than 24 hours passed with no gap of 3 hours in the counted time.",
     "Hackathons, or two people helping on one project."),
    ("little_output", "info", "Little output for the time", "A project has 5 hours or more for each commit or saved file.",
     "Research, planning, hard bugs, or large commits."),
    ("copied_record", "notice", "Same stretches as another account", "10 or more counted stretches start and end at the same millisecond as in another account.",
     "One person with two accounts."),
    ("shared_commits", "notice", "Commits also in another account", "Some commits are also recorded by another account. Ask who did what.",
     "Common for teams and shared repositories."),
    ("large_commit", "info", "One large commit", "One commit has most of the added lines, and more than 3,000 of them.",
     "Lock files, generated code, or a first commit."),
    ("repo_elsewhere", "notice", "Repository submitted by another account", "Another account submitted the same repository.",
     "Common for teams."),
    ("repo_again", "info", "Repository submitted before", "This person submitted the same repository before.",
     "An update to a project."),
    ("earlier_decision", "info", "An earlier submission was not accepted", "An earlier submission with this repository or project was not accepted. This is history, not an accusation.",
     "The problem was fixed and it is sent again."),
    ("proof_missed", "notice", "Pictures not sent", "A request for pictures of these dates was not answered in time.",
     "Away, or the computer was off."),
    ("proof_not_ok", "notice", "Pictures did not match", "A reviewer answered that pictures for these dates did not match.",
     "The wrong window was in front. Read the note."),
    ("time_changed", "info", "Counted time has changed", "The counted time now differs from the figure frozen when this was sent.",
     "A late upload, or projects merged or split."),
    ("repo_fork", "notice", "Repository is a fork", "The repository was forked from another one.",
     "Real contributions to an existing project."),
    ("repo_older", "info", "Repository older than the work", "The repository was made more than 30 days before the first counted time.",
     "Continuing a project started earlier."),
    ("repo_missing", "notice", "Commits not on GitHub", "Some commits recorded on this person's computers are not in the repository.",
     "Commits not pushed yet, or squashed or rebased."),
    ("repo_unreadable", "info", "Repository could not be read", "GitHub did not show the repository.",
     "It is private, renamed or not pushed yet."),
    ("repo_other_people", "notice", "Most commits were not seen on this person's computers", "Most commits on the branch in these dates were not seen by this person's computers. Ask who did what.",
     "Teammates, or a computer without Parallax."),
];

fn entry(id: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, &'static str)> {
    CATALOGUE.iter().find(|c| c.0 == id)
}

pub fn title(id: &str) -> &'static str {
    entry(id).map_or("", |c| c.2)
}

/// Where a check comes in the catalogue, to list the clear ones in an order that says nothing.
pub fn place(id: &str) -> Option<usize> {
    CATALOGUE.iter().position(|c| c.0 == id)
}

pub fn honest(id: &str) -> &'static str {
    entry(id).map_or("", |c| c.4)
}

/// "1 commit", "2 commits": the number with the words that go with it.
pub fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The results of one run: what was found, and what ran and found nothing.
#[derive(Default)]
pub struct Found {
    pub checks: Vec<Check>,
    pub clear: Vec<String>,
}

impl Found {
    pub fn push(&mut self, mut check: Check) {
        // Evidence from other programs is kept whole: how much of it there is depends on who is looking.
        if check.evidence.iter().all(|e| e.program.is_none()) {
            check.more += check.evidence.len().saturating_sub(EVIDENCE);
            check.evidence.truncate(EVIDENCE);
        }
        self.checks.push(check);
    }

    /// A check from the catalogue that ran: found with evidence, clear without.
    pub fn ran(&mut self, id: &str, evidence: Vec<Item>) {
        let Some(&(id, level, title, explanation, honest)) = entry(id) else { return };
        if evidence.is_empty() {
            self.clear.push(id.to_string());
            return;
        }
        self.push(Check { id: id.into(), level: level.into(), title: title.into(), explanation: explanation.into(), honest: honest.into(), evidence, more: 0 });
    }

    /// Notices first, in the order they were run.
    pub fn sorted(mut self) -> Found {
        self.checks.sort_by_key(|c| c.level != "notice");
        self
    }
}

/// Sittings of 20 or more prompts at an even beat, or nearly all of one length. `prompts` are `(time, words)` in time
/// order.
pub fn regular_prompts(tz: Tz, prompts: &[(f64, i64)]) -> Vec<Item> {
    let mut out = Vec::new();
    for sitting in prompts.chunk_by(|a, b| b.0 - a.0 <= PROMPT_SITTING) {
        if sitting.len() < PROMPTS {
            continue;
        }
        let mut gaps: Vec<f64> = sitting.windows(2).map(|w| w[1].0 - w[0].0).collect();
        gaps.sort_by(f64::total_cmp);
        let usual = gaps[gaps.len() / 2];
        let slack = (usual * 0.02).max(2.0);
        let beat = gaps.iter().filter(|g| (*g - usual).abs() <= slack).count() * 10 >= gaps.len() * 9;
        let mut lengths: HashMap<i64, usize> = HashMap::new();
        for p in sitting {
            *lengths.entry(p.1).or_default() += 1;
        }
        let same = lengths.iter().max_by_key(|l| *l.1).filter(|l| *l.0 >= SAME_LENGTH_WORDS && *l.1 * 20 >= sitting.len() * 19).map(|l| *l.0);
        let what = match (beat, same) {
            (true, _) => format!("one about every {}", if usual < 90.0 { plural(usual.round() as i64, "second", "seconds") } else { human(usual) }),
            (false, Some(words)) => format!("nearly all {words} words long"),
            _ => continue,
        };
        let span = (sitting[0].0, sitting[sitting.len() - 1].0);
        out.push(Item::new(format!("{} prompts, {what}", sitting.len())).over(tz, span));
    }
    out
}

/// Runs of more than a day where no gap in the counted time reached three hours.
pub fn no_long_break(tz: Tz, counted: &[Interval]) -> Vec<Item> {
    let mut runs: Vec<Interval> = Vec::new();
    for (start, end) in union(counted.to_vec()) {
        match runs.last_mut() {
            Some(run) if start - run.1 < BREAK => run.1 = end,
            _ => runs.push((start, end)),
        }
    }
    runs.into_iter()
        .filter(|r| r.1 - r.0 > WITHOUT_BREAK)
        .map(|r| Item::new(format!("{} from the first to the last counted second, with no gap of 3 hours", human(r.1 - r.0))).over(tz, r))
        .collect()
}

/// `(project, counted seconds, commits and saved files)`. None at all is `no_output`'s case.
pub fn little_output(projects: &[(String, f64, i64)]) -> Vec<Item> {
    projects
        .iter()
        .filter(|(_, secs, outputs)| *outputs > 0 && *secs / *outputs as f64 >= SECS_PER_OUTPUT)
        .map(|(p, secs, outputs)| Item::new(format!("{p}: {} for {}", human(*secs), plural(*outputs, "commit or saved file", "commits and saved files"))))
        .collect()
}

/// `(sha, project, time, added lines)`.
pub fn large_commit(tz: Tz, commits: &[(String, String, f64, i64)]) -> Vec<Item> {
    let total: i64 = commits.iter().map(|c| c.3).sum();
    commits
        .iter()
        .filter(|c| c.3 > LARGE_COMMIT && c.3 * 2 > total)
        .map(|(sha, project, at, added)| {
            let short: String = sha.chars().take(7).collect();
            Item::new(format!("{short} in {project} adds {added} of {total} lines")).on(tz, *at)
        })
        .collect()
}

/// One repository as GitHub described it. Kept with the submission.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RepoFacts {
    pub url: String,
    pub error: Option<String>,
    pub fork: bool,
    pub fork_of: Option<String>,
    pub created_ms: Option<i64>,
    pub readme: Option<bool>,
    pub matched: usize,
    pub differ: usize,
    pub missing: usize,
    pub unseen: usize,
    /// Commits on the branch in the dates.
    pub history: usize,
}

/// The five checks that come from GitHub. `first` is the first counted second.
pub fn github(found: &mut Found, repos: &[RepoFacts], first: Option<f64>) {
    // A link elsewhere is not something GitHub could answer for, and leaves nothing to call clear.
    let elsewhere = repos.iter().any(|r| r.error.as_deref() == Some(ELSEWHERE));
    let repos: Vec<&RepoFacts> = repos.iter().filter(|r| r.error.as_deref() != Some(ELSEWHERE)).collect();
    if repos.is_empty() {
        return;
    }
    let read = || repos.iter().filter(|r| r.error.is_none());
    let each = |matching: &dyn Fn(&RepoFacts) -> Option<String>| repos.iter().filter_map(|r| matching(r)).map(Item::new).collect::<Vec<_>>();
    found.ran("repo_unreadable", each(&|r| r.error.as_ref().map(|e| format!("{}: {e}", r.url))));
    if read().next().is_none() {
        return;
    }
    found.ran("repo_fork", each(&|r| {
        r.fork.then(|| match &r.fork_of {
            Some(of) => format!("{} was forked from {of}", r.url),
            None => format!("{} is a fork", r.url),
        })
    }));
    found.ran("repo_older", each(&|r| {
        let (created, first) = (r.created_ms? as f64 / 1000.0, first?);
        let day = DateTime::from_timestamp(created as i64, 0)?.format("%b %-d, %Y");
        (first - created > OLDER).then(|| format!("{} was made on {day}", r.url))
    }));
    found.ran("repo_missing", each(&|r| (r.missing > 0).then(|| format!("{}: {}", r.url, plural(r.missing as i64, "commit is not on GitHub", "commits are not on GitHub")))));
    found.ran("repo_other_people", each(&|r| {
        (r.history >= 3 && r.unseen * 2 > r.history).then(|| format!("{}: {} of {} commits were not seen on this person's computers", r.url, r.unseen, r.history))
    }));
    if elsewhere {
        found.clear.retain(|id| !FROM_GITHUB.contains(&id.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: f64 = 3600.0;
    const UTC: Tz = chrono_tz::UTC;

    fn prompts(n: usize, mut next: impl FnMut(usize) -> (f64, i64)) -> Vec<(f64, i64)> {
        let mut at = 1_780_272_000.0;
        (0..n)
            .map(|k| {
                let (gap, words) = next(k);
                at += gap;
                (at, words)
            })
            .collect()
    }

    #[test]
    fn scripted_prompts_are_flagged_and_natural_ones_are_not() {
        assert_eq!(regular_prompts(UTC, &prompts(25, |k| (120.0, 3 + k as i64 % 11))).len(), 1, "even beat");
        assert_eq!(regular_prompts(UTC, &prompts(25, |k| (30.0 + (k * 97 % 400) as f64, 7))).len(), 1, "one length");
        assert_eq!(regular_prompts(UTC, &prompts(25, |k| (30.0 + (k * 97 % 400) as f64, 5))).len(), 1, "five words");
        for words in [1, 4] {
            assert!(regular_prompts(UTC, &prompts(20, |k| (30.0 + (k * 97 % 400) as f64, words))).is_empty(), "twenty times continue");
        }
        // Natural intervals and lengths, including a run of short replies.
        let natural = prompts(200, |k| (20.0 + (k * 7919 % 600) as f64, if k % 5 == 0 { 1 } else { 2 + (k * 31 % 80) as i64 }));
        assert!(regular_prompts(UTC, &natural).is_empty());
        assert!(regular_prompts(UTC, &prompts(19, |_| (60.0, 4))).is_empty(), "too few");
        assert!(regular_prompts(UTC, &prompts(30, |_| (2.0 * H, 4))).is_empty(), "one a sitting");
    }

    #[test]
    fn other_programs_evidence_is_left_out_and_counted_apart() {
        let items = (0..20).map(|k| Item { program: Some(k % 2), ..Item::new("Submitted by another account") }).collect();
        let mut found = Found::default();
        found.ran("repo_elsewhere", items);
        let all = &found.checks[0];
        assert_eq!((all.shown(None)["evidence"].as_array().map(Vec::len), all.shown(None)["more"].as_u64()), (Some(12), Some(8)));
        let one = all.limited(Some(&[1])).unwrap().shown(None);
        assert_eq!((one["evidence"].as_array().map(Vec::len), one["more"].as_u64()), (Some(10), Some(0)));
        assert!(all.limited(Some(&[2])).is_none());
    }

    #[test]
    fn a_link_elsewhere_clears_nothing() {
        let other = RepoFacts { url: "https://gitlab.com/a/b".into(), error: Some(ELSEWHERE.into()), ..Default::default() };
        let mut found = Found::default();
        github(&mut found, std::slice::from_ref(&other), Some(0.0));
        github(&mut found, &[other, RepoFacts::default()], Some(0.0));
        assert!(found.checks.is_empty() && found.clear.is_empty());
    }

    #[test]
    fn a_day_without_a_three_hour_break() {
        let worked: Vec<Interval> = (0..10).map(|k| (k as f64 * 3.0 * H, k as f64 * 3.0 * H + H)).collect();
        assert_eq!(no_long_break(UTC, &worked).len(), 1, "28 hours with two hour gaps");
        let slept = [(0.0, 10.0 * H), (13.0 * H, 23.0 * H), (27.0 * H, 40.0 * H)];
        assert!(no_long_break(UTC, &slept).is_empty(), "a four hour night splits it");
        assert!(no_long_break(UTC, &[(0.0, 24.0 * H)]).is_empty(), "exactly a day is not more than one");
    }

    #[test]
    fn output_and_commit_sizes() {
        let p = |secs: f64, n| ("a/b".to_string(), secs, n);
        assert_eq!(little_output(&[p(11.0 * H, 2)]).len(), 1);
        assert!(little_output(&[p(11.0 * H, 3), p(20.0 * H, 0), p(4.0 * H, 1)]).is_empty());

        let c = |added| ("abcdef123".to_string(), "a/b".to_string(), 0.0, added);
        assert_eq!(large_commit(UTC, &[c(5000), c(1000)]).len(), 1);
        assert!(large_commit(UTC, &[c(3000)]).is_empty());
        assert!(large_commit(UTC, &[c(4000), c(4000)]).is_empty(), "neither has most");
    }

    #[test]
    fn github_facts_become_checks_only_when_something_was_read() {
        let mut found = Found::default();
        let unread = RepoFacts { url: "https://github.com/a/b".into(), error: Some("not found".into()), ..Default::default() };
        github(&mut found, std::slice::from_ref(&unread), Some(0.0));
        assert_eq!(found.checks.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["repo_unreadable"]);
        assert!(found.clear.is_empty());

        let mut found = Found::default();
        let team = RepoFacts { url: "u".into(), history: 10, unseen: 5, matched: 5, created_ms: Some(1_000_000_000_000), ..Default::default() };
        github(&mut found, &[team], Some(1_000_000_000.0 + 86_400.0));
        assert!(found.checks.is_empty(), "half by teammates, made a day before");
        assert_eq!(found.clear.len(), 5);
    }

    #[test]
    fn one_of_something_is_said_in_the_singular() {
        assert_eq!(little_output(&[("a/b".into(), 6.0 * H, 1)])[0].text, "a/b: 6 hr for 1 commit or saved file");
        assert!(little_output(&[("a/b".into(), 12.0 * H, 2)])[0].text.ends_with("for 2 commits and saved files"));
        let missing = |missing| RepoFacts { url: "u".into(), missing, ..Default::default() };
        let mut found = Found::default();
        github(&mut found, &[missing(1), missing(2)], None);
        let said: Vec<&str> = found.checks[0].evidence.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(said, ["u: 1 commit is not on GitHub", "u: 2 commits are not on GitHub"]);
        assert_eq!(plural(1, "commit is also in another account", "commits are also in another account"), "1 commit is also in another account");
    }

    #[test]
    fn every_check_has_words_and_names_are_kept_from_participants() {
        for c in CATALOGUE {
            assert!(!c.2.is_empty() && !c.3.is_empty() && !c.4.is_empty(), "{}", c.0);
        }
        let mut found = Found::default();
        let mut item = Item::new("12 stretches");
        item.who = Some(7);
        found.ran("copied_record", vec![item]);
        let check = found.checks[0].clone();
        let names = HashMap::from([(7, "eve".to_string())]);
        assert!(!check.shown(None).to_string().contains("@eve"));
        assert!(check.shown(Some(&names)).to_string().contains("(@eve)"));
        assert!(check.shown(Some(&HashMap::new())).to_string().contains("(a deleted account)"));
        assert!(!serde_json::to_string(&check.without_names()).unwrap().contains("who"));
    }
}
