//! The Help menu (D-020): the user guide and the home page on the website (docs/ made into
//! pages by the separate ddownloader-site folder, English only), problem reports on the
//! website ([`report_problem`]),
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
/// While DDownloader runs, the automatic check comes again this often (it also checks at every start).
pub const CHECK_EVERY: i64 = 24 * 3600;
/// The check at start waits this long (the window, the list and the downloads first).
pub const CHECK_AFTER_START: std::time::Duration = std::time::Duration::from_secs(5);

/// The official website: the home page, the user guide (docs/*.md made into pages by
/// the separate ddownloader-site folder), the downloads, problem reports and the licence.
pub const SITE: &str = "https://www.ddownloader.tech";

/// The website's help pages (English only: the separate ddownloader-site folder has no
/// `/de/`, `/fr/` … folders, so a language folder in the address gave a 404).
/// [`site_url`] maps a docs/ file to one of these, or to the manual index (`/help`)
/// when the site has no page for it yet.
///
/// Where a user guide page opens: the website's English page ([`site_url`]), whatever the
/// interface language. `doc` is the page's file in docs/ with an optional section
/// (`"video.md"`, `"README.md#tutorials"`; the guide's contents are README.md), `""` the home page.
/// `lang` is kept for the callers that pass the interface language; the site is English only.
pub fn page_url(doc: &str, _lang: &str) -> String {
    site_url(doc)
}

/// The home page: the website.
pub fn home() -> &'static str {
    SITE
}

/// The website's address of a user guide page. The mapping is the site's (English only, no
/// language folder): docs/README.md is /help, and the four docs pages the site has are
/// /help/<page> (video, queues-and-scheduler, guide-catch-browser-downloads,
/// guide-download-overnight); any other docs page goes to /help, which exists. A section
/// anchor is kept only when the page it lands on has that heading id (`SITE_ANCHORS`,
/// from the site's pages.json heading texts); otherwise it is dropped, so the link does
/// not point at a section that is not there.
pub fn site_url(doc: &str) -> String {
    let (file, anchor) = match doc.split_once('#') {
        Some((file, anchor)) => (file, anchor),
        None => (doc, ""),
    };
    let path = match file {
        "" => "/",
        "README.md" => "/help",
        "video.md" => "/help/video",
        "queues-and-scheduler.md" => "/help/queues-and-scheduler",
        "guide-catch-browser-downloads.md" => "/help/guide-catch-browser-downloads",
        "guide-download-overnight.md" => "/help/guide-download-overnight",
        // No site page for this docs file yet: the manual index, which exists.
        _ => "/help",
    };
    let keep = !anchor.is_empty()
        && SITE_ANCHORS
            .iter()
            .any(|(page, anchors)| *page == path && anchors.contains(&anchor));
    if keep {
        format!("{SITE}{path}#{anchor}")
    } else {
        format!("{SITE}{path}")
    }
}

/// The section ids the site's help pages actually have, for the pages the app links to
/// with a section. The site makes an id from a heading's text (lower case, each run of
/// non-letters to `-`), or takes the block's own `id` when it has one
/// (ddownloader-site/inc/blocks.php). Update this when pages.json headings change.
const SITE_ANCHORS: &[(&str, &[&str])] = &[
    ("/help", &["tutorials"]),
    ("/help/queues-and-scheduler", &["the-scheduler-window"]),
    ("/help/video", &["start-a-video-download"]),
];

/// Open a page of the user guide on the website (`doc` as page_url takes it:
/// `"video.md"`, `"README.md#tutorials"`, `""` the home page). The site is English only,
/// so the interface language does not change the address.
/// Never in an off-screen test run (MDM_OFFSCREEN), whose clicks come from scripts, not from a
/// person at the browser.
pub fn open_page(doc: &str) {
    if !crate::offscreen() {
        crate::launch::open(page_url(doc, crate::i18n::code()));
    }
}

/// Help → Support DDownloader, and About's and Options' links: the website, in the browser. Asked for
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
        assert_eq!(page_url("video.md", "de"), site_url("video.md"));
        assert_eq!(page_url("", "de"), site_url(""));
        assert_eq!(home(), SITE);
        assert_eq!(page_url("", "en"), format!("{SITE}/"));
    }

    #[test]
    fn help_pages_are_the_websites_in_the_interface_language() {
        // The site is English only (no /de/, /fr/ … folders): every interface
        // language gets the same English address, and a docs page with no site
        // page yet goes to /help, which exists.
        for lang in ["de", "fr", "ar", "pt-br", "es-mx", "zh-hans", "en", ""] {
            assert_eq!(
                page_url("video.md", lang),
                "https://www.ddownloader.tech/help/video",
                "{lang}"
            );
        }
        let at = site_url;
        assert_eq!(at("README.md"), "https://www.ddownloader.tech/help");
        assert_eq!(
            at("README.md#tutorials"),
            "https://www.ddownloader.tech/help#tutorials"
        );
        assert_eq!(at("video.md"), "https://www.ddownloader.tech/help/video");
        assert_eq!(
            at("queues-and-scheduler.md#the-scheduler-window"),
            "https://www.ddownloader.tech/help/queues-and-scheduler#the-scheduler-window"
        );
        assert_eq!(
            at("guide-catch-browser-downloads.md"),
            "https://www.ddownloader.tech/help/guide-catch-browser-downloads"
        );
        assert_eq!(at(""), "https://www.ddownloader.tech/");
        // Docs pages with no site page yet: the manual index, and no dead section.
        for doc in [
            "options.md",
            "browser-help.md#options",
            "browser-help.md#not-installed",
            "getting-started.md",
        ] {
            assert_eq!(at(doc), "https://www.ddownloader.tech/help", "{doc}");
        }
    }

    /// The repository's root.
    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn help_links_have_no_language_folder() {
        // The live site is English only (no /de/, /fr/ … folders), so no
        // interface language may be put in a help address. The old i18n/site/
        // catalogs and the SITE_LANGS list behind them were deleted with the
        // old website builder. If the site gets language pages later, restore
        // a language list here and check it against the site's folders.
        for lang in ["de", "fr", "ar", "pt-br", "es-mx", "zh-hans", "zh-hant"] {
            let url = page_url("video.md", lang);
            assert!(
                !url.contains("/de/") && !url.contains("/fr/"),
                "{lang}: {url}"
            );
            assert_eq!(url, "https://www.ddownloader.tech/help/video", "{lang}");
        }
        for doc in ["", "README.md", "queues-and-scheduler.md", "options.md"] {
            let url = page_url(doc, "de");
            assert!(!url.contains("/de/"), "{doc}: {url}");
        }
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
            let url = site_url(&doc);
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
