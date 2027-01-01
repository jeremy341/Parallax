//! What the window in front is for (tracker/docs/window-kinds.md): the setting, off until the person turns it on, and the
//! fixed lists. A title is only looked at in memory: nothing here keeps, logs or formats one.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use parallax_core::account::atomic_write_private;
use parallax_core::event::{Category, Class};
use parallax_core::window_rules::{self, Rule};

use crate::browser::BrowserState;
use crate::classify::Classified;

const FILE: &str = "window-kinds.json";

/// A switch kept in its own file, off by default. Device-local, like Off. A file that can't be read is off.
pub struct Setting {
    path: PathBuf,
    on: AtomicBool,
    /// The person's own rules, with the file's stamp when they were read.
    rules: Mutex<(Option<SystemTime>, Arc<Vec<Rule>>)>,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct Stored {
    on: bool,
}

impl Setting {
    pub fn open(dir: &Path) -> Setting {
        Setting::named(dir, FILE)
    }

    pub fn named(dir: &Path, file: &str) -> Setting {
        let path = dir.join(file);
        let on = fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Stored>(&b).ok()).is_some_and(|s| s.on);
        Setting { path, on: AtomicBool::new(on), rules: Mutex::default() }
    }

    /// The person's own rules (`parallax_core::window_rules`), read again when the file changes. A file that can't be
    /// read is no rules.
    pub fn rules(&self) -> Arc<Vec<Rule>> {
        let Some(dir) = self.path.parent() else { return Arc::default() };
        let stamp = fs::metadata(dir.join(window_rules::FILE)).and_then(|m| m.modified()).ok();
        let Ok(mut read) = self.rules.lock() else { return Arc::default() };
        if read.0 != stamp {
            *read = (stamp, Arc::new(window_rules::load(dir).unwrap_or_default()));
        }
        read.1.clone()
    }

    pub fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Stored before it takes effect.
    pub fn set(&self, on: bool) -> io::Result<()> {
        atomic_write_private(&self.path, &serde_json::to_vec(&Stored { on })?)?;
        self.on.store(on, Ordering::Relaxed);
        Ok(())
    }
}

/// Program names as `classify::normalize` gives them, and Linux window classes in lower case. Only programs that are for
/// one thing. A debugger is one whose window is the debugger itself, never a program run in a terminal or an editor.
const PROGRAMS: &[(Category, &[&str])] = &[
    (Category::Video, &["vlc", "mpv", "iina"]),
    (Category::Game, &["steam", "steamwebhelper", "epicgameslauncher"]),
    (Category::Chat, &[
        "discord", "discordcanary", "discordptb", "slack", "telegram", "telegram-desktop", "org.telegram.desktop", "whatsapp",
        "whatsapp.root", "signal", "signal-desktop", "element", "element-desktop", "teams", "ms-teams",
    ]),
    (Category::Debugging, &["windbg", "windbgx", "dbgx.shell", "x64dbg", "x32dbg", "ollydbg"]),
    (Category::Planning, &["linear"]),
    (Category::Design, &["figma", "sketch"]),
    (Category::Meeting, &["zoom", "zoom.us"]),
    (Category::Mail, &["outlook", "olk", "thunderbird", "mail", "mailspring", "evolution", "geary"]),
];

/// Linux gives a game started by Steam the class `steam_app_<id>`.
const STEAM_GAME: &str = "steam_app_";

/// What a browser adds after the page's title, checked in Chromium's, Brave's and Firefox's own strings. Edge, Opera,
/// Vivaldi and the Firefox forks are left out, so their titles match nothing below. On a Mac there is nothing to remove.
const BROWSER_SUFFIXES: &[&str] = &[" - Google Chrome", " - Chromium", " - Brave", " — Mozilla Firefox"];

/// Words a browser puts in a private window's title. Chrome's and Chromium's window titles say nothing of the sort.
const PRIVATE: &[&str] = &["Private Browsing", "InPrivate", "(Private", "(Incognito)"];

/// The ends of page titles, each seen on the site's own public pages.
const PAGE_ENDINGS: &[(Category, &str)] = &[
    (Category::Video, " - YouTube"),
    (Category::Video, " - Twitch"),
    (Category::Video, " - video Dailymotion"),
    (Category::Social, " | Hacker News"),
];

/// A program's category, by its name or its window class.
pub fn of_program(app: &str, wclass: &str) -> Option<Category> {
    let wclass = wclass.to_ascii_lowercase();
    if wclass.starts_with(STEAM_GAME) {
        return Some(Category::Game);
    }
    PROGRAMS.iter().find(|(_, names)| names.iter().any(|&n| n == app || n == wclass)).map(|&(category, _)| category)
}

fn private(title: &str) -> bool {
    PRIVATE.iter().any(|mark| title.contains(mark))
}

fn number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// A browser window's category by its title alone. Only the end of the title is matched.
pub fn of_title(title: &str) -> Option<Category> {
    if private(title) {
        return None;
    }
    let page = BROWSER_SUFFIXES.iter().find_map(|s| title.strip_suffix(s)).unwrap_or(title);
    if page == "YouTube" {
        return Some(Category::Video);
    }
    if let Some(&(category, _)) = PAGE_ENDINGS.iter().find(|(_, end)| page.ends_with(end)) {
        return Some(category);
    }
    // GitHub: "<title> by <who> · Pull Request #7 · owner/repo · GitHub".
    // GitLab: "<title> (!7) · Merge requests · Group / Project · GitLab".
    let mut parts = page.rsplit(" · ");
    let review = match (parts.next()?, parts.next()?, parts.next()?) {
        ("GitHub", _, pull) => pull.strip_prefix("Pull Request #").is_some_and(number) && parts.next().is_some(),
        ("GitLab", _, "Merge requests") => {
            parts.next().and_then(|t| t.strip_suffix(')')?.rsplit_once("(!")).is_some_and(|(_, n)| number(n))
        }
        _ => false,
    };
    review.then_some(Category::CodeReview)
}

/// What the window in front is for. `title` is its whole title, empty when the system gives none. For a browser the
/// extension's answer, from the site's host, comes before the title.
pub fn of(window: &Classified, wclass: &str, title: &str, browser: &BrowserState) -> Option<Category> {
    if window.excluded {
        return None;
    }
    if window.class != Class::BrowserUnknown {
        return of_program(&window.app, wclass);
    }
    of_browser(&window.app, title, browser)
}

/// The person's rule for a program in front, ahead of the fixed lists. Never for an excluded folder's window, nor for a
/// browser: a site's rule is the extension's to apply, which alone sees the site.
pub fn by_rule(rules: &[Rule], window: &Classified, wclass: &str) -> Option<Category> {
    if window.excluded || window.class == Class::BrowserUnknown {
        return None;
    }
    window_rules::for_program(rules, &window.app, wclass)
}

pub fn of_browser(app: &str, title: &str, browser: &BrowserState) -> Option<Category> {
    if private(title) {
        return None;
    }
    browser.category(app, title).or_else(|| of_title(title))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Category::*;

    fn window(app: &str, class: Class) -> Classified {
        Classified { class, project: None, app: app.into(), excluded: false }
    }

    #[test]
    fn every_program_on_the_list_has_its_category() {
        for (category, names) in PROGRAMS {
            for name in *names {
                assert_eq!(of_program(name, ""), Some(*category), "{name}");
                assert_eq!(of_program("", &name.to_uppercase()), Some(*category), "{name} as a window class");
            }
        }
        assert_eq!(of_program("wine64-preloader", "steam_app_440"), Some(Game));
        for other in ["code", "chrome", "windowsterminal", "gdb", "discord-bot", "myslack", "explorer", ""] {
            assert_eq!(of_program(other, other), None, "{other}");
        }
    }

    #[test]
    fn every_page_ending_is_matched_at_the_end_only() {
        let browsers = BROWSER_SUFFIXES.iter().copied().chain([""]);
        for browser in browsers {
            for (category, end) in PAGE_ENDINGS {
                assert_eq!(of_title(&format!("A thing{end}{browser}")), Some(*category), "{end}{browser}");
                assert_eq!(of_title(&format!("A thing{end} explained{browser}")), None, "{end} in the middle");
            }
            assert_eq!(of_title(&format!("YouTube{browser}")), Some(Video));
            let pull = format!("Fix it by ada · Pull Request #12 · o/r · GitHub{browser}");
            assert_eq!(of_title(&pull), Some(CodeReview), "{pull}");
            let merge = format!("Fix it. (!12) · Merge requests · Group / project · GitLab{browser}");
            assert_eq!(of_title(&merge), Some(CodeReview), "{merge}");
        }
        for title in [
            "How to embed YouTube - Google Chrome",
            "How to embed YouTube — Mozilla Firefox",
            "YouTube API reference - Google Chrome",
            "Talk about - YouTube - Docs - Google Chrome",
            "A thing - YouTube - Personal - Microsoft\u{200b} Edge",
            "Crash on start · Issue #12 · o/r · GitHub - Google Chrome",
            "Pull requests · o/r · GitHub - Google Chrome",
            "What is a Pull Request #12 · GitHub",
            "Merge requests · Group / project · GitLab",
            "Fix (!x) · Merge requests · g / p · GitLab",
            "Fix by ada · Pull Request #12 · o/r · GitHub notes - Google Chrome",
            "",
        ] {
            assert_eq!(of_title(title), None, "{title}");
        }
    }

    #[test]
    fn a_private_window_has_none_even_with_a_report_from_the_extension() {
        for title in [
            "A thing - YouTube — Mozilla Firefox Private Browsing",
            "A thing - YouTube — Private Browsing",
            "A thing - YouTube - [InPrivate] - Microsoft Edge",
            "A thing - YouTube - Brave (Private)",
            "A thing - YouTube (Incognito)",
        ] {
            let browser = BrowserState::default();
            browser.report_category("chrome", Some(Video));
            assert_eq!(of(&window("chrome", Class::BrowserUnknown), "", title, &browser), None, "{title}");
        }
    }

    #[test]
    fn a_known_host_wins_and_its_answer_stays_with_the_title_it_was_given_for() {
        let browser = BrowserState::default();
        let chrome = window("chrome", Class::BrowserUnknown);
        let at = |title: &str| of(&chrome, "", title, &browser);
        browser.report_category("chrome", Some(Mail));
        assert_eq!(at("Clip - YouTube - Google Chrome"), Some(Mail), "the host over the title");
        assert_eq!(at("Clip - YouTube - Google Chrome"), Some(Mail));
        // Another tab, or a window the extension never reports: only its own title is left.
        assert_eq!(at("New Incognito tab - Google Chrome"), None);
        assert_eq!(at("Other - YouTube - Google Chrome"), Some(Video));
        browser.report_category("chrome", Some(Social));
        assert_eq!(at("Other - YouTube - Google Chrome"), Some(Social), "reported again");
        browser.report_category("chrome", None);
        assert_eq!(at("Other - YouTube - Google Chrome"), Some(Video), "an unknown host leaves the title to say");
        // An extension report says nothing about a program that isn't a browser.
        browser.report_category("chrome", Some(Video));
        assert_eq!(of(&window("code", Class::Editor), "", "a.rs - YouTube", &browser), None);
    }

    #[test]
    fn the_persons_rule_comes_first_and_is_read_again_when_it_changes() {
        let dir = std::env::temp_dir().join(format!("parallax-window-rules-agent-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let setting = Setting::open(&dir);
        let mut slack = window("slack", Class::Other);
        assert_eq!(by_rule(&setting.rules(), &slack, ""), None);
        window_rules::add(&dir, window_rules::Match::Program, "slack", "planning").unwrap();
        assert_eq!(by_rule(&setting.rules(), &slack, ""), Some(Planning));
        assert_eq!(by_rule(&setting.rules(), &window("slack", Class::BrowserUnknown), ""), None);
        slack.excluded = true;
        assert_eq!(by_rule(&setting.rules(), &slack, ""), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_excluded_folders_window_has_none() {
        let browser = BrowserState::default();
        let mut chat = window("slack", Class::Other);
        assert_eq!(of(&chat, "", "", &browser), Some(Chat));
        chat.excluded = true;
        assert_eq!(of(&chat, "", "", &browser), None);
    }

    #[test]
    fn off_until_turned_on_and_off_when_the_file_is_bad() {
        let dir = std::env::temp_dir().join(format!("parallax-window-kinds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let setting = Setting::open(&dir);
        assert!(!setting.on());
        setting.set(true).unwrap();
        assert!(setting.on() && Setting::open(&dir).on(), "kept over a restart");
        setting.set(false).unwrap();
        assert!(!Setting::open(&dir).on());
        fs::write(dir.join(FILE), "{ on").unwrap();
        assert!(!Setting::open(&dir).on());
        let _ = fs::remove_dir_all(dir);
    }
}
