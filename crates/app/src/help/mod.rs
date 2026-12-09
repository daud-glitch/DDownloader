//! The Help menu (D-020): the user guide and the home page on the website (docs/ made into
//! pages, in the interface language), problem reports on the website ([`report_problem`]),
//! update checks against the website's release feed ([`check`]: on demand, at every start and
//! once a day while running) and their window ([`panel`]), About, Keyboard shortcuts and Tell a
//! friend ([`about`]).

mod about;
mod check;
mod marks;
mod panel;

pub use about::{About, Shortcuts, TellFriend};
pub use check::{Found, Slot, check, newer};
pub use panel::Updates;

/// Where the update check asks for the newest release: the website's feed, in the release JSON
/// shape the check reads (`tag_name`, `html_url`, `body`, `assets`). A 404 there means "nothing
/// newer than this copy".
const LATEST: &str = "https://www.ddownloader.tech/updates/latest.json";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COMMIT: &str = env!("MDM_COMMIT");
/// While DDM runs, the automatic check comes again this often (it also checks at every start).
pub const CHECK_EVERY: i64 = 24 * 3600;
/// The check at start waits this long (the window, the list and the downloads first).
pub const CHECK_AFTER_START: std::time::Duration = std::time::Duration::from_secs(5);

/// The official website: the home page, the user guide (docs/*.md made into pages by
/// the separate ddownloader-site folder), the downloads, problem reports and the licence.
pub const SITE: &str = "https://www.ddownloader.tech";

/// The website's languages besides English, its folders (`/de/help/`): the site's
/// translation catalogs (`i18n/site/<code>.json` in this repository), one file per
/// language. `the_site_languages_are_the_websites` keeps this list equal to them.
/// English is at the root and has no catalog.
const SITE_LANGS: &[&str] = &[
    "es", "pt-br", "pt", "fr", "de", "ru", "ar", "zh-hans", "ja", "ko", "tr", "it", "id", "vi",
    "hi", "fa", "pl", "uk", "nl", "th", "bn",
];

/// The website's folder for the interface language `code` (a catalog's code: `de`, `pt-br`,
/// `es-mx`…): the language itself, else its base language (`es-mx` reads `/es/`, `fr-ca`
/// `/fr/`), else none, English. `zh-hant` stays English: the site has Simplified Chinese only.
fn site_lang(code: &str) -> Option<&'static str> {
    let code = code.to_ascii_lowercase();
    let base = code.split(['-', '_']).next().unwrap_or_default();
    SITE_LANGS
        .iter()
        .find(|l| **l == code)
        .or_else(|| SITE_LANGS.iter().find(|l| **l == base))
        .copied()
}

/// Where a user guide page opens, in the language `lang` (an interface language code): the
/// website's page ([`site_url`]). `doc` is the page's file in docs/ with an optional section
/// (`"video.md"`, `"README.md#tutorials"`; the guide's contents are README.md), `""` the home page.
pub fn page_url(doc: &str, lang: &str) -> String {
    site_url(doc, lang)
}

/// The home page: the website.
pub fn home() -> &'static str {
    SITE
}

/// The website's address of a user guide page in the language `lang`. The mapping is
/// the site's: docs/README.md is /help/, docs/<page>.md /help/<page>.html.
pub fn site_url(doc: &str, lang: &str) -> String {
    let (file, anchor) = match doc.split_once('#') {
        Some((file, anchor)) => (file, format!("#{anchor}")),
        None => (doc, String::new()),
    };
    let path = match file {
        "" => "/".to_owned(),
        "README.md" => "/help/".to_owned(),
        page => format!("/help/{}.html", page.strip_suffix(".md").unwrap_or(page)),
    };
    let folder = site_lang(lang).map(|l| format!("/{l}")).unwrap_or_default();
    format!("{SITE}{folder}{path}{anchor}")
}

/// Open a page of the user guide on the website, in the interface language when the site has
/// it (`doc` as page_url takes it: `"video.md"`, `"README.md#tutorials"`, `""` the home page).
/// Never in an off-screen test run (MDM_OFFSCREEN), whose clicks come from scripts, not from a
/// person at the browser.
pub fn open_page(doc: &str) {
    if !crate::offscreen() {
        crate::launch::open(page_url(doc, crate::i18n::code()));
    }
}

/// Help → Support DDM, and About's and Options' links: the website, in the browser. Asked for
/// only, never in an off-screen test run.
pub fn sponsor() {
    if !crate::offscreen() {
        crate::launch::open(SITE);
    }
}

/// Help → Report a problem: the website's user guide, whose first page says what to send and
/// where. Asked for only, never in an off-screen test run.
pub fn report_problem() {
    open_page("README.md");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_pages_open_on_the_website() {
        assert_eq!(page_url("video.md", "de"), site_url("video.md", "de"));
        assert_eq!(page_url("", "de"), site_url("", "de"));
        assert_eq!(home(), SITE);
        assert_eq!(page_url("", "en"), format!("{SITE}/"));
    }

    #[test]
    fn help_pages_are_the_websites_in_the_interface_language() {
        let at = |doc, lang| site_url(doc, lang);
        assert_eq!(at("README.md", "en"), "https://www.ddownloader.tech/help/");
        assert_eq!(
            at("README.md#tutorials", "en"),
            "https://www.ddownloader.tech/help/#tutorials"
        );
        assert_eq!(
            at("video.md", "de"),
            "https://www.ddownloader.tech/de/help/video.html"
        );
        assert_eq!(
            at("queues-and-scheduler.md#the-scheduler-window", "ar"),
            "https://www.ddownloader.tech/ar/help/queues-and-scheduler.html#the-scheduler-window"
        );
        assert_eq!(at("", "fr"), "https://www.ddownloader.tech/fr/");
        assert_eq!(at("", "en"), "https://www.ddownloader.tech/");
        // The site's folders: its own codes, a region read as its language, else English.
        for (lang, folder) in [
            ("pt-br", "/pt-br"),
            ("pt", "/pt"),
            ("zh-hans", "/zh-hans"),
            ("es-mx", "/es"),
            ("fr-ca", "/fr"),
            ("zh-hant", ""),
            ("sv", ""),
            ("ca-es-valencia", ""),
            ("he", ""),
            ("", ""),
        ] {
            assert_eq!(
                at("options.md", lang),
                format!("https://www.ddownloader.tech{folder}/help/options.html"),
                "{lang}"
            );
        }
    }

    /// The repository's root.
    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn the_site_languages_are_the_websites() {
        // The site's languages besides English: one translation catalog per language
        // in i18n/site/<code>.json. This list must equal those codes, so adding or
        // removing a language there fails here until SITE_LANGS is updated to match.
        let dir = root().join("i18n").join("site");
        let mut codes: Vec<String> = Vec::new();
        for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let path = e.unwrap().path();
            if path.extension().is_some_and(|x| x == "json") {
                codes.push(path.file_stem().unwrap().to_str().unwrap().to_owned());
            }
        }
        codes.sort();
        let mut langs: Vec<String> = SITE_LANGS.iter().map(|s| s.to_string()).collect();
        langs.sort();
        assert_eq!(
            langs, codes,
            "SITE_LANGS (help/mod.rs) != i18n/site/*.json codes"
        );
        assert!(
            !SITE_LANGS.contains(&"en"),
            "English is at the root, with no catalog"
        );
    }

    /// Every user guide page the program links to (`doc` as page_url takes it): the literal
    /// pages given to open_page and the Help menu (`Cmd::HelpPage`) in the app's source, the
    /// extension window's tutorial and help sections, and every website help address written in
    /// a crate or in the browser extension.
    fn linked_docs() -> Vec<String> {
        let mut docs = vec![mdm_ipc::extension::GUIDE_DOC.to_owned()];
        // The sections Options' Test browser integration opens (extension::checks' reasons).
        for why in ["options", "not-installed"] {
            docs.push(mdm_ipc::extension::help_doc(why));
        }
        let calls = regex::Regex::new(r#"(?:open_page|HelpPage)\(\s*"([^"]+)""#).unwrap();
        let site =
            regex::Regex::new(r"https://www\.ddownloader\.tech/help/([\w.-]*)(#[\w-]+)?").unwrap();
        let mut files = vec![];
        let mut dirs = vec![root().join("crates"), root().join("extension")];
        while let Some(dir) = dirs.pop() {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let path = e.path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|x| x == "rs" || x == "js") {
                    files.push(path);
                }
            }
        }
        let app = root().join("crates").join("app");
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            if f.starts_with(&app) {
                docs.extend(calls.captures_iter(&text).map(|c| c[1].to_owned()));
            }
            for c in site.captures_iter(&text) {
                let page = match &c[1] {
                    "" => "README.md".to_owned(),
                    p => format!("{}.md", p.strip_suffix(".html").unwrap_or(p)),
                };
                docs.push(format!("{page}{}", c.get(2).map_or("", |a| a.as_str())));
            }
        }
        docs.sort();
        docs.dedup();
        docs
    }

    /// A heading's section id as the website's Markdown (Python-Markdown's toc) makes it: its
    /// own `{#id}`, else its text in lower case, letters, digits, `_` and `-` kept, spaces `-`.
    fn heading_id(line: &str) -> Option<String> {
        let text = line.trim_start_matches('#');
        if text.len() == line.len() || !text.starts_with(' ') {
            return None;
        }
        if let Some((_, id)) = text.split_once("{#") {
            return Some(id.trim_end().trim_end_matches('}').to_owned());
        }
        let link = regex::Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap();
        let kept: String = link
            .replace_all(text, "$1")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' '))
            .collect::<String>()
            .trim()
            .to_lowercase();
        let dashes = regex::Regex::new(r"[-\s]+").unwrap();
        Some(dashes.replace_all(&kept, "-").into())
    }

    #[test]
    fn every_linked_help_page_and_section_is_in_the_guide() {
        let docs = linked_docs();
        assert!(docs.len() >= 8, "{docs:?}");
        for doc in &docs {
            let (file, anchor) = doc.split_once('#').unwrap_or((doc, ""));
            let Ok(text) = std::fs::read_to_string(root().join("docs").join(file)) else {
                panic!("{doc}: docs/{file} isn't there: the website has no such page");
            };
            if !anchor.is_empty() {
                let ids: Vec<String> = text.lines().filter_map(heading_id).collect();
                assert!(
                    ids.iter().any(|id| id == anchor),
                    "{doc}: no section #{anchor} in docs/{file} ({ids:?})"
                );
            }
        }
    }

    /// The same pages on a built website: upload the separate ddownloader-site folder
    /// (or build it locally), then `MDM_SITE_DIR=<site folder> cargo test -p mdm-app --
    /// --ignored linked_help_pages_are_on_the_built_site`: each page is a file there, with its
    /// section's id.
    #[test]
    #[ignore = "needs the website built, in MDM_SITE_DIR"]
    fn linked_help_pages_are_on_the_built_site() {
        let out = std::path::PathBuf::from(std::env::var("MDM_SITE_DIR").expect("MDM_SITE_DIR"));
        for doc in linked_docs() {
            let url = site_url(&doc, "en");
            let path = url.strip_prefix(SITE).unwrap();
            let (path, anchor) = path.split_once('#').unwrap_or((path, ""));
            let mut file = out.join(path.trim_start_matches('/'));
            if path.ends_with('/') {
                file.push("index.html");
            }
            let Ok(html) = std::fs::read_to_string(&file) else {
                panic!("{doc}: {url} isn't built ({})", file.display());
            };
            if !anchor.is_empty() {
                let id = format!("id=\"{anchor}\"");
                assert!(html.contains(&id), "{doc}: {url} has no #{anchor}");
            }
            println!("{doc} -> {url}: ok");
        }
    }
}
