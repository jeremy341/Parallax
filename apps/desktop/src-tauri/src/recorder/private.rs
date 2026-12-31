//! What is never to be captured: apps the user excluded, and browser windows that say they are private.
//! Nothing here reads the screen. `windows.rs`, `linux.rs` and `macos.rs` ask for every window that is in the way of a
//! picture.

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
/// The same elsewhere: the windows that ask for a password, and what keeps them.
const USUAL_HERE: &[&str] = if cfg!(target_os = "linux") {
    &[
        "gcr-prompter",
        "ksshaskpass",
        "kwalletd5",
        "kwalletd6",
        "lxpolkit",
        "lxqt-policykit-agent",
        "pinentry-curses",
        "pinentry-gnome3",
        "pinentry-gtk-2",
        "pinentry-qt",
        "polkit-gnome-authentication-agent-1",
        "polkit-kde-authentication-agent-1",
        "polkit-mate-authentication-agent-1",
        "seahorse",
        "ssh-askpass",
        "x11-ssh-askpass",
        "xfce-polkit",
    ]
} else if cfg!(target_os = "macos") {
    &["Keychain Access", "Passwords", "SecurityAgent"]
} else {
    &[]
};
const MOST: usize = 100;
const LONGEST: usize = 100;

/// Programs that can open private windows. Titles count for them alone, so an editor with a file called
/// "incognito.md" has none.
const BROWSERS: [&str; 14] = [
    "arc",
    "brave",
    "chrome",
    "chromium",
    "firefox",
    "floorp",
    "librewolf",
    "msedge",
    "mullvadbrowser",
    "opera",
    "opera_gx",
    "vivaldi",
    "waterfox",
    "zen",
];
/// Built on Firefox, which gives each private window an app id of its own, whatever language it is in.
const FIREFOX_KIND: [&str; 5] = ["firefox", "floorp", "librewolf", "waterfox", "zen"];
/// How that app id ends: `WinTaskbar::GenerateAppUserModelID` in Firefox's source. Not set on the windows of a
/// Firefox that is always in private mode, or with `browser.privateWindowSeparation.enabled` off.
const PRIVATE_APP_ID: &str = ";PrivateBrowsingAUMID";
/// Private in every window it opens, unless its owner changes that.
const ALWAYS_PRIVATE: [&str; 1] = ["mullvadbrowser"];
/// What the title of a private window has in it. Edge writes "InPrivate" in every language. Chrome and Brave write
/// nothing, checked with Chrome and Brave in December 2026, so their private windows are not recognized. The rest is
/// Firefox's wording of each language it is translated into that has one, from mozilla-l10n/firefox-l10n and
/// Firefox's own English (`browser-main-private-window-title`, December 2026), without the browser's name.
const PRIVATE_TITLES: [&str; 80] = [
    "inprivate",
    "incognito",
    "inkognito",
    "tor browser",
    "التصفح الخاص",
    "məxfi səyahət",
    "прыватнае агляданне",
    "поверително сърфиране",
    "ব্যক্তিগত ব্রাউজিং",
    "merdeiñ prevez",
    "privatno pregledanje",
    "privatno pretraživanje",
    "navegació privada",
    "ichinan okem pa k'amaya'l",
    "anonymní prohlížení",
    "pori preifat",
    "privat browsing",
    "privater modus",
    "priwatny modus",
    "ιδιωτική περιήγηση",
    "private browsing",
    "privata retumo",
    "navegación privada",
    "privaatne veebilehitsemine",
    "nabigatze pribatua",
    "مرور ناشناس",
    "yksityinen selaus",
    "navigation privée",
    "navigazion privade",
    "priveenavigaasje",
    "brabhsadh prìobhaideach",
    "kundaha ñemi",
    "גלישה פרטית",
    "privatno pregledavanje",
    "privát böngészés",
    "գաղտնի դիտարկում",
    "navigation private",
    "meramban privat",
    "penjelajahan pribadi",
    "huliðsvafur",
    "navigazione anonima",
    "プライベートブラウジング",
    "პირადი თვალიერება",
    "tunigin tusligt",
    "жекелік шолу",
    "사생활 보호 모드",
    "navegaçion privâ",
    "privātā pārlūkošana",
    "pelayaran peribadi",
    "privat nettlesing",
    "privénavigatie",
    "navegacion privada",
    "ਪ੍ਰਾਈਵੇਟ ਬਰਾਊਜ਼ਿੰਗ",
    "tryb prywatny",
    "navegação privativa",
    "navegação privada",
    "modus privat",
    "navigare privată",
    "приватный просмотр",
    "ᱯᱨᱟᱭᱣᱮᱴ ᱵᱽᱨᱟᱣᱩᱡᱤᱝ",
    "navigatzione privada",
    "පෞද්. පිරික්සුම",
    "පෞද්ගලික පිරික්සුම",
    "súkromné prehliadanie",
    "نجی براؤزنگ",
    "zasebno brskanje",
    "shfletim privat",
    "приватно прегледање",
    "privat surfning",
    "ఆంతరంగిక విహారణ",
    "అంతరంగిక విహరణ",
    "тамошобинии хусусии",
    "тамошобинии махфӣ",
    "การเรียกดูแบบส่วนตัว",
    "การท่องเว็บแบบส่วนตัว",
    "gizli gezinti",
    "приватний перегляд",
    "duyệt web riêng tư",
    "隐私浏览",
    "隱私瀏覽模式",
];

pub fn usual_apps() -> Vec<String> {
    let all = USUAL.iter().chain(USUAL_HERE);
    all.map(ToString::to_string).collect()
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

/// Whether the app id of a window says anything about it, so that it is worth reading.
pub fn has_private_app_id(programs: &[String]) -> bool {
    one_of(programs, &FIREFOX_KIND)
}

/// What to call a window that must not be captured, or nothing if it may be. `programs` are the names of the programs
/// that draw it. A window nobody can name a program for might be an excluded one, so it is treated as one. `app_id` is
/// the window's own app id, empty if it has none or was not asked for.
pub fn in_the_way(
    excluded: &[String],
    programs: &[String],
    title: &str,
    app_id: &str,
) -> Option<String> {
    let private = is_private(programs, title, app_id);
    if excluded.is_empty() && !private {
        return None;
    }
    if programs.is_empty() {
        return Some("An app that Windows does not name".to_string());
    }
    let found = |name: &&String| excluded.iter().any(|app| same(app, name));
    if let Some(name) = programs.iter().find(found) {
        return Some(name.clone());
    }
    private.then(|| format!("A private window of {}", programs[0]))
}

fn one_of(programs: &[String], known: &[&str]) -> bool {
    programs
        .iter()
        .any(|name| known.iter().any(|other| same(other, name)))
}

/// A title as it is compared: small letters, single spaces, and without the marks that do not show, which browsers put
/// around names and into right-to-left text.
fn plain(title: &str) -> String {
    let shows = |c: &char| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    let shown: String = title.to_lowercase().chars().filter(shows).collect();
    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_private(programs: &[String], title: &str, app_id: &str) -> bool {
    if !one_of(programs, &BROWSERS) {
        return false;
    }
    let title = plain(title);
    one_of(programs, &ALWAYS_PRIVATE)
        || (has_private_app_id(programs) && app_id.ends_with(PRIVATE_APP_ID))
        || PRIVATE_TITLES.iter().any(|mark| title.contains(mark))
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
        let hit = |programs: &[&str]| in_the_way(&excluded, &names(programs), "Some title", "");
        assert_eq!(hit(&["DISCORD"]).as_deref(), Some("DISCORD"));
        // A Store app is drawn by its own program inside a frame of Windows.
        let framed = hit(&["ApplicationFrameHost", "signal"]);
        assert_eq!(framed.as_deref(), Some("signal"));
        assert_eq!(hit(&["Code"]), None);
        assert_eq!(hit(&["Discord Helper"]), None);
    }

    #[test]
    fn a_window_of_an_unknown_program_is_not_captured() {
        assert!(in_the_way(&usual_apps(), &[], "", "").is_some());
        assert!(
            in_the_way(&[], &[], "", "").is_none(),
            "nothing is excluded"
        );
    }

    #[test]
    fn private_browser_windows_are_known_by_what_their_title_says() {
        let private =
            |program: &str, title: &str| in_the_way(&[], &names(&[program]), title, "").is_some();
        // As Edge writes it, with its invisible space.
        let edge = "Unbenannt - [InPrivate] – Microsoft\u{200b} Edge";
        assert!(private("msedge", edge));
        assert!(private("firefox", "Mozilla Firefox Private Browsing"));
        assert!(!private("msedge", "Unbenannt – Microsoft\u{200b} Edge"));
        assert!(!private("Code", "incognito.md - Visual Studio Code"));
        // The limit the app tells the user about.
        assert!(!private("chrome", "about:blank - Google Chrome"));
    }

    #[test]
    fn a_private_window_is_known_in_other_languages() {
        let private =
            |program: &str, title: &str| in_the_way(&[], &names(&[program]), title, "").is_some();
        // Firefox puts marks that do not show around its own name, and a title can have a space that does not break.
        assert!(private(
            "firefox",
            "Gizli\u{a0}Gezinti — \u{2068}Mozilla Firefox\u{2069}"
        ));
        assert!(private("firefox", "Приватный просмотр Mozilla Firefox"));
        assert!(private(
            "firefox",
            "Mozilla Firefox プライベートブラウジング"
        ));
        assert!(private("librewolf", "Page — LibreWolf Navigazione anonima"));
        assert!(private("floorp", "Floorp Private Browsing"));
        assert!(!private("firefox", "Mozilla Firefox"));
        assert!(!private("Code", "隐私浏览.md - Visual Studio Code"));
        assert!(private("mullvadbrowser", "about:blank"));
        // Titles are compared in small letters with single spaces, so the list has to be written like that.
        for mark in PRIVATE_TITLES {
            assert_eq!(mark, plain(mark));
        }
    }

    #[test]
    fn a_private_firefox_window_is_known_by_its_app_id_whatever_its_title_says() {
        let private_id = "308046B0AF4A39CB;PrivateBrowsingAUMID";
        let hit =
            |program: &str, app_id: &str| in_the_way(&[], &names(&[program]), "Any words", app_id);
        assert_eq!(
            hit("firefox", private_id).as_deref(),
            Some("A private window of firefox")
        );
        assert!(hit("waterfox", private_id).is_some());
        assert!(hit("firefox", "308046B0AF4A39CB").is_none());
        // Only Firefox and what is built on it write that.
        assert!(hit("Code", private_id).is_none());
        assert!(has_private_app_id(&names(&["Zen"])));
        assert!(!has_private_app_id(&names(&["chrome"])));
    }
}
