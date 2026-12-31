use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use parallax_core::event::{Category, Class};

const FRESH: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub class: Class,
    pub project: Option<String>,
}

#[derive(Default)]
pub struct BrowserState {
    tabs: Mutex<HashMap<&'static str, (Tab, Instant)>>,
    categories: Mutex<HashMap<&'static str, Reported>>,
}

/// What the extension last said the tab is for. It stays with the window title it was first seen beside, held in memory
/// only: the extension says nothing for a private window, so another title must not get another tab's answer.
struct Reported {
    category: Option<Category>,
    at: Instant,
    title: Option<String>,
}

pub fn family(app: &str) -> Option<&'static str> {
    let app = app.to_ascii_lowercase();
    let is = |prefix: &str| app == prefix || app.starts_with(&format!("{prefix}-"));
    Some(match () {
        _ if is("msedge") || is("microsoft-edge") => "edge",
        _ if is("brave") || is("brave-browser") => "brave",
        _ if is("vivaldi") || is("vivaldi-bin") => "vivaldi",
        _ if is("opera") => "opera",
        _ if is("chrome") || is("google-chrome") || is("chromium") || is("chromium-browser") => "chrome",
        _ if is("firefox") || is("firefox-esr") || is("librewolf") || is("zen") || is("waterfox") => "firefox",
        _ if is("arc") => "arc",
        _ => return None,
    })
}

impl BrowserState {
    pub fn report(&self, family: &'static str, tab: Tab) {
        if let Ok(mut tabs) = self.tabs.lock() {
            tabs.insert(family, (tab, Instant::now()));
        }
    }

    pub fn clear(&self) {
        if let Ok(mut tabs) = self.tabs.lock() {
            tabs.clear();
        }
        if let Ok(mut categories) = self.categories.lock() {
            categories.clear();
        }
    }

    pub fn report_category(&self, family: &'static str, category: Option<Category>) {
        if let Ok(mut categories) = self.categories.lock() {
            categories.insert(family, Reported { category, at: Instant::now(), title: None });
        }
    }

    /// The category of the tab this browser shows, for the window titled `title`.
    pub fn category(&self, app: &str, title: &str) -> Option<Category> {
        let family = family(app)?;
        let mut categories = self.categories.lock().ok()?;
        let key = [Some(family), matches!(family, "brave" | "vivaldi" | "arc").then_some("chrome")]
            .into_iter()
            .flatten()
            .find(|f| categories.get(f).is_some_and(|r| r.at.elapsed() < FRESH))?;
        let reported = categories.get_mut(key)?;
        (reported.title.get_or_insert_with(|| title.to_string()) == title).then_some(reported.category).flatten()
    }

    /// Whether this family's own latest report, still fresh, was a docs page.
    pub fn docs(&self, family: &str) -> bool {
        self.tabs.lock().is_ok_and(|tabs| tabs.get(family).is_some_and(|(tab, at)| tab.class == Class::Docs && at.elapsed() < FRESH))
    }

    pub fn current(&self, app: &str) -> Option<Tab> {
        let family = family(app)?;
        let tabs = self.tabs.lock().ok()?;
        let fresh = |f: &str| tabs.get(f).filter(|(_, at)| at.elapsed() < FRESH).map(|(tab, _)| tab.clone());
        // Brave, Vivaldi and Arc can't be told apart from Chrome by the extension, so it reports them as chrome.
        fresh(family).or_else(|| matches!(family, "brave" | "vivaldi" | "arc").then(|| fresh("chrome")).flatten())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_match_process_names() {
        assert_eq!(family("chrome"), Some("chrome"));
        assert_eq!(family("google-chrome-stable"), Some("chrome"));
        assert_eq!(family("msedge"), Some("edge"));
        assert_eq!(family("firefox"), Some("firefox"));
        assert_eq!(family("code"), None);
    }

    #[test]
    fn reports_go_stale() {
        let s = BrowserState::default();
        assert_eq!(s.current("chrome"), None);
        s.report("chrome", Tab { class: Class::Testing, project: Some("o/app".into()) });
        assert_eq!(s.current("chrome").map(|t| t.class), Some(Class::Testing));
        assert_eq!(s.current("firefox"), None);
    }

    #[test]
    fn chromium_forks_fall_back_to_chrome_reports() {
        let s = BrowserState::default();
        s.report("chrome", Tab { class: Class::Testing, project: Some("o/app".into()) });
        for app in ["brave", "vivaldi", "arc"] {
            assert_eq!(s.current(app).map(|t| t.class), Some(Class::Testing), "{app}");
        }
        assert_eq!(s.current("msedge"), None);
        s.report("brave", Tab { class: Class::Other, project: None });
        assert_eq!(s.current("brave").map(|t| t.class), Some(Class::Other));
    }
}
