//! What is never to be captured: apps the user excluded, and browser windows that say they are private.
//! Nothing here reads the screen. `windows.rs` asks for every window that is in the way of a picture.

/// Excluded until the user says otherwise: apps that show passwords, and the prompt of Windows that asks for one.
const USUAL: [&str; 12] = [
    "1Password",
    "Bitwarden",
    "CredentialUIBroker",
    "Dashlane",
    "Enpass",
    "KeePass",
    "KeePassXC",
    "keeperpasswordmanager",
    "LastPass",
    "NordPass",
    "ProtonPass",
    "RoboForm",
];
const MOST: usize = 100;
const LONGEST: usize = 100;

/// Programs that can open private windows. Only their titles are looked at, so an editor with a file called
/// "incognito.md" is none.
const BROWSERS: [&str; 12] = [
    "arc",
    "brave",
    "chrome",
    "chromium",
    "firefox",
    "librewolf",
    "msedge",
    "opera",
    "opera_gx",
    "vivaldi",
    "waterfox",
    "zen",
];
/// What the title of a private window has in it. Edge writes "InPrivate" in every language. Chrome and Brave write
/// nothing, checked with Chrome and Brave in December 2026, so their private windows are not recognized.
const PRIVATE_TITLES: [&str; 8] = [
    "inprivate",
    "incognito",
    "inkognito",
    "private browsing",
    "privater modus",
    "navigation privée",
    "navegación privada",
    "tor browser",
];

pub fn usual_apps() -> Vec<String> {
    USUAL.iter().map(ToString::to_string).collect()
}

/// `Code.exe ` → `Code`
fn program(name: &str) -> &str {
    let name = name.trim();
    let split = name.len().saturating_sub(4);
    match name.get(split..) {
        Some(end) if end.eq_ignore_ascii_case(".exe") => name[..split].trim_end(),
        _ => name,
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The list as it is used: no endings, no blanks and nothing twice.
pub fn checked(apps: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for app in apps {
        let app = program(&app);
        let fits = !app.is_empty() && app.chars().count() <= LONGEST && out.len() < MOST;
        if fits && !out.iter().any(|known| same(known, app)) {
            out.push(app.to_string());
        }
    }
    out
}

/// What to call a window that must not be captured, or nothing if it may be. `programs` are the names of the programs
/// that draw it. A window nobody can name a program for might be an excluded one, so it is treated as one.
pub fn in_the_way(excluded: &[String], programs: &[String], title: &str) -> Option<String> {
    if excluded.is_empty() && !is_private(programs, title) {
        return None;
    }
    if programs.is_empty() {
        return Some("An app that Windows does not name".to_string());
    }
    let found = |name: &&String| excluded.iter().any(|app| same(app, name));
    if let Some(name) = programs.iter().find(found) {
        return Some(name.clone());
    }
    is_private(programs, title).then(|| format!("A private window of {}", programs[0]))
}

fn is_private(programs: &[String], title: &str) -> bool {
    let is_browser = |name: &String| BROWSERS.iter().any(|browser| same(browser, name));
    let title = title.to_lowercase();
    programs.iter().any(is_browser) && PRIVATE_TITLES.iter().any(|mark| title.contains(mark))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn an_excluded_app_is_found_however_it_is_written() {
        let excluded = checked(names(&[
            " Discord.EXE ",
            "discord",
            "",
            ".exe",
            "Signal",
            "é.x",
        ]));
        assert_eq!(excluded, ["Discord", "Signal", "é.x"]);
        let hit = |programs: &[&str]| in_the_way(&excluded, &names(programs), "Some title");
        assert_eq!(hit(&["DISCORD"]).as_deref(), Some("DISCORD"));
        // A Store app is drawn by its own program inside a frame of Windows.
        let framed = hit(&["ApplicationFrameHost", "signal"]);
        assert_eq!(framed.as_deref(), Some("signal"));
        assert_eq!(hit(&["Code"]), None);
        assert_eq!(hit(&["Discord Helper"]), None);
    }

    #[test]
    fn a_window_of_an_unknown_program_is_not_captured() {
        assert!(in_the_way(&usual_apps(), &[], "").is_some());
        assert!(in_the_way(&[], &[], "").is_none(), "nothing is excluded");
    }

    #[test]
    fn private_browser_windows_are_known_by_what_their_title_says() {
        let private =
            |program: &str, title: &str| in_the_way(&[], &names(&[program]), title).is_some();
        // As Edge writes it, with its invisible space.
        let edge = "Unbenannt - [InPrivate] – Microsoft\u{200b} Edge";
        assert!(private("msedge", edge));
        assert!(private("firefox", "Mozilla Firefox Private Browsing"));
        assert!(!private("msedge", "Unbenannt – Microsoft\u{200b} Edge"));
        assert!(!private("Code", "incognito.md - Visual Studio Code"));
        // The limit the app tells the user about.
        assert!(!private("chrome", "about:blank - Google Chrome"));
    }
}
