//! Is there a newer DDownloader? Check the official signed release feed through DDownloader's own
//! connection settings, with clear errors ([`CheckError`]).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{LATEST, VERSION};

/// The longest a check may take, all its questions together.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// Its tag as published (`v2.0.1`): its files' and its CHANGELOG's addresses have it.
    pub tag: String,
    /// `YYYY-MM-DD`, or empty when not known.
    pub date: String,
    /// What's new: Markdown, the release's notes or every version's since this one.
    pub notes: String,
    /// The release's page (its files are there too).
    pub page: String,
    /// Its files: (name, download address); Update now takes this copy's from them.
    pub assets: Vec<(String, String)>,
    /// Their sizes in bytes, where the feed gave them: (name, bytes).
    pub sizes: Vec<(String, u64)>,
}

impl Release {
    pub(super) fn size_of(&self, name: &str) -> Option<u64> {
        self.sizes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, s)| *s)
            .filter(|s| *s > 0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Latest,
    Newer(Release),
}

/// Why a check got no answer, as the window words it ([`CheckError::words`]).
#[derive(Clone, Debug, PartialEq)]
pub enum CheckError {
    /// No connection to the server; the system's words.
    Offline(String),
    /// No answer in time ([`CHECK_TIMEOUT`]).
    TimedOut,
    /// The feed turned DDownloader away for now (403, 429).
    Limited,
    /// The proxy asked for a login, or refused (407).
    Proxy,
    /// The server answered with another error: its status.
    Server(u16),
    /// The answer wasn't a release; the detail.
    BadAnswer(String),
}

impl CheckError {
    fn from_http(e: &reqwest::Error) -> Self {
        if e.is_timeout() {
            CheckError::TimedOut
        } else if let Some(s) = e.status() {
            CheckError::from_status(s.as_u16())
        } else {
            CheckError::Offline(e.to_string())
        }
    }

    pub fn from_status(status: u16) -> Self {
        match status {
            403 | 429 => CheckError::Limited,
            407 => CheckError::Proxy,
            s => CheckError::Server(s),
        }
    }

    /// The reason, and what to do, in plain words.
    pub fn words(&self) -> String {
        use crate::i18n::{fmt, t};
        match self {
            CheckError::Offline(_) => t(
                // i18n: Check for updates: why it couldn't check: no connection to the update server
                "No connection to the update server.",
            )
            .to_owned(),
            CheckError::TimedOut => t(
                // i18n: Check for updates: why it couldn't check: the server took too long
                "The update server didn't answer. Try again shortly.",
            )
            .to_owned(),
            CheckError::Limited => t(
                // i18n: Check for updates: why it couldn't check: the update server refuses too many checks from one network for a while
                "The update server is limiting checks right now. Try again in an hour.",
            )
            .to_owned(),
            CheckError::Proxy => t(
                // i18n: Check for updates: why it couldn't check: the proxy refused; "Options → Proxy / Socks" names the Options page as it is called
                "The proxy blocked the check (Options → Proxy / Socks).",
            )
            .to_owned(),
            CheckError::Server(status) => fmt(
                // i18n: Check for updates: why it couldn't check: the server answered with an error; {status} its number, like 502
                t("Update server error ({status}). Try again later."),
                &[("status", &crate::i18n::ltr(&status.to_string()))],
            ),
            CheckError::BadAnswer(_) => t(
                // i18n: Check for updates: why it couldn't check: the server's answer wasn't what DDownloader expects
                "Couldn't read the update server's answer.",
            )
            .to_owned(),
        }
    }

    /// The technical detail, shown on hover (and in the log).
    pub(super) fn detail(&self) -> Option<&str> {
        match self {
            CheckError::Offline(d) | CheckError::BadAnswer(d) => Some(d),
            _ => None,
        }
    }
}

pub type Slot = Arc<Mutex<Option<Result<Found, CheckError>>>>;

/// Ask the release feed for the latest release in the background; the answer lands in the slot.
pub fn check(rt: &tokio::runtime::Handle, ctx: &egui::Context) -> Slot {
    let slot: Slot = Arc::new(Mutex::new(None));
    let (out, ctx) = (slot.clone(), ctx.clone());
    rt.spawn(async move {
        let res = latest().await;
        match &res {
            Ok(Found::Newer(rel)) => tracing::info!("update check: {} is out", rel.version),
            Ok(Found::Latest) => tracing::info!("update check: this is the latest"),
            Err(e) => tracing::warn!("update check failed: {e:?}"),
        }
        *out.lock().unwrap() = Some(res);
        ctx.request_repaint();
    });
    slot
}

async fn latest() -> Result<Found, CheckError> {
    // MDM_UPDATE_FEED: another address for the latest release (tests of Update now, as
    // MDM_DATA_DIR is for a separate list).
    let feed = std::env::var("MDM_UPDATE_FEED").unwrap_or_else(|_| LATEST.to_owned());
    let net = crate::settings::own_net();
    tokio::time::timeout(CHECK_TIMEOUT, ask(&net, &feed))
        .await
        .unwrap_or(Err(CheckError::TimedOut))
}

/// A client for `url` with DDownloader's connection: Options' proxy, DNS and network adapter, as
/// downloads have them (#36, #35; the check went around the proxy before).
fn client_for(net: &mdm_engine::Options, url: &str) -> Result<reqwest::Client, CheckError> {
    let at = url::Url::parse(url).map_err(|e| CheckError::BadAnswer(e.to_string()))?;
    mdm_engine::http_client(net, &at).map_err(|e| CheckError::Offline(e.to_string()))
}

async fn ask(net: &mdm_engine::Options, feed: &str) -> Result<Found, CheckError> {
    let ours = feed == LATEST;
    let answer = client_for(net, feed)?
        .get(feed)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| CheckError::from_http(&e))?;
    let status = answer.status().as_u16();
    // No release published yet: nothing newer than this.
    if status == 404 && !ours {
        return Ok(Found::Latest);
    }
    if !(200..300).contains(&status) {
        return Err(CheckError::from_status(status));
    }
    let raw = answer
        .bytes()
        .await
        .map_err(|e| CheckError::from_http(&e))?;
    if ours {
        // The release feed itself is signed, not just its downloadable files.
        let sig_url = format!("{feed}.sig");
        let sig = client_for(net, &sig_url)?
            .get(&sig_url)
            .send()
            .await
            .map_err(|e| CheckError::from_http(&e))?
            .error_for_status()
            .map_err(|e| CheckError::from_http(&e))?
            .bytes()
            .await
            .map_err(|e| CheckError::from_http(&e))?;
        if !mdm_tools::signed_by_mdm(&raw, &sig) {
            return Err(CheckError::BadAnswer(
                "invalid release feed signature".into(),
            ));
        }
    }
    let text = std::str::from_utf8(&raw).map_err(|e| CheckError::BadAnswer(e.to_string()))?;
    let Found::Newer(mut rel) = parse_release(text, VERSION)? else {
        return Ok(Found::Latest);
    };
    if ours {
        // The signed feed contains the release notes and same-origin asset URLs.
        if !official_release(&rel) {
            return Err(CheckError::BadAnswer("invalid official asset URL".into()));
        }
        return Ok(Found::Newer(rel));
    }
    // Lab and explicit alternate feeds can still supply their own changelog.
    let changelog = url::Url::parse(feed)
        .and_then(|u| u.join("CHANGELOG.md"))
        .map(String::from)
        .unwrap_or_default();
    if let Some(log) = changelog_of(net, &changelog).await {
        if rel.date.is_empty() {
            rel.date = crate::notes::section_date(&log, &rel.version).unwrap_or_default();
        }
        if let Some(notes) =
            crate::notes::joined_notes(&crate::notes::sections_between(&log, VERSION, &rel.version))
        {
            rel.notes = notes;
        }
    }
    Ok(Found::Newer(rel))
}

/// The CHANGELOG at `url`, when it comes in time.
async fn changelog_of(net: &mdm_engine::Options, url: &str) -> Option<String> {
    let get = async {
        let answer = client_for(net, url).ok()?.get(url).send().await.ok()?;
        answer.error_for_status().ok()?.text().await.ok()
    };
    tokio::time::timeout(Duration::from_secs(15), get)
        .await
        .ok()
        .flatten()
}

/// Production updates never direct the app to an external release server.
fn official_release(rel: &Release) -> bool {
    let origin = super::SITE;
    let base = format!("{origin}/files/{}/", rel.tag);
    let valid = !rel.version.is_empty()
        && rel.version.split('.').count() == 3
        && rel
            .version
            .split('.')
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        && rel.tag == format!("v{}", rel.version);
    valid
        && rel.page == format!("{origin}/releases/tag/{}/", rel.tag)
        && rel.assets.iter().all(|(name, url)| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
                && url == &format!("{base}{name}")
        })
}

/// The feed's release JSON against the running `current` version.
fn parse_release(json: &str, current: &str) -> Result<Found, CheckError> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| CheckError::BadAnswer(e.to_string()))?;
    let tag = v["tag_name"].as_str().unwrap_or("").trim();
    let version = tag.trim_start_matches(['v', 'V']);
    if version.is_empty() {
        return Err(CheckError::BadAnswer("the release has no version".into()));
    }
    if !newer(version, current) {
        return Ok(Found::Latest);
    }
    let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
    let files = v["assets"].as_array().cloned().unwrap_or_default();
    Ok(Found::Newer(Release {
        version: version.to_owned(),
        tag: tag.to_owned(),
        date: s("published_at").chars().take(10).collect(),
        notes: s("body"),
        page: s("html_url"),
        assets: files
            .iter()
            .filter_map(|x| {
                Some((
                    x["name"].as_str()?.to_owned(),
                    x["browser_download_url"].as_str()?.to_owned(),
                ))
            })
            .collect(),
        sizes: files
            .iter()
            .filter_map(|x| Some((x["name"].as_str()?.to_owned(), x["size"].as_u64()?)))
            .collect(),
    }))
}

/// `a` is a later version than `b` (numeric parts; a pre-release `-…` counts before its
/// release).
pub fn newer(a: &str, b: &str) -> bool {
    fn key(v: &str) -> (Vec<u64>, bool) {
        let (main, pre) = v.split_once('-').map_or((v, false), |(m, _)| (m, true));
        (
            main.split('.')
                .map(|p| p.trim().parse().unwrap_or(0))
                .collect(),
            !pre,
        )
    }
    let (mut ka, mut kb) = (key(a), key(b));
    let n = ka.0.len().max(kb.0.len());
    ka.0.resize(n, 0);
    kb.0.resize(n, 0);
    ka > kb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0", "0.9.9"));
        assert!(
            newer("1.0.0", "1.0.0-rc.1"),
            "a release is newer than its pre-release"
        );
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0-beta", "0.1.0"));
        assert!(!newer("0.0.9", "0.1.0"));
    }

    #[test]
    fn a_release_is_read_from_the_feed() {
        let json = r###"{"tag_name":"v0.2.0","published_at":"2026-11-05T10:00:00Z",
            "html_url":"https://www.ddownloader.tech/releases/tag/v0.2.0","body":"## New\n- Faster",
            "assets":[{"name":"SHA256SUMS.txt","browser_download_url":"https://x/SHA256SUMS.txt","size":312}]}"###;
        let found = parse_release(json, "0.1.0").unwrap();
        assert_eq!(
            found,
            Found::Newer(Release {
                version: "0.2.0".into(),
                tag: "v0.2.0".into(),
                date: "2026-11-05".into(),
                notes: "## New\n- Faster".into(),
                page: "https://www.ddownloader.tech/releases/tag/v0.2.0".into(),
                assets: vec![("SHA256SUMS.txt".into(), "https://x/SHA256SUMS.txt".into())],
                sizes: vec![("SHA256SUMS.txt".into(), 312)],
            })
        );
        let Found::Newer(rel) = found else {
            unreachable!()
        };
        assert_eq!(rel.size_of("SHA256SUMS.txt"), Some(312));
        assert_eq!(rel.size_of("other"), None);
        assert_eq!(parse_release(json, "0.2.0").unwrap(), Found::Latest);
        assert!(matches!(
            parse_release("{}", "0.1.0"),
            Err(CheckError::BadAnswer(_))
        ));
        assert!(matches!(
            parse_release("not json", "0.1.0"),
            Err(CheckError::BadAnswer(_))
        ));
    }

    #[test]
    fn official_release_stays_on_the_official_domain() {
        let json = r#"{"tag_name":"v2.2.0",
            "html_url":"https://www.ddownloader.tech/releases/tag/v2.2.0/",
            "assets":[{"name":"DDownloader-2.2.0-setup.exe","browser_download_url":"https://www.ddownloader.tech/files/v2.2.0/DDownloader-2.2.0-setup.exe"}]}"#;
        let Found::Newer(mut rel) = parse_release(json, "2.1.0").unwrap() else {
            panic!("expected a new release");
        };
        assert!(official_release(&rel));
        rel.assets[0].1 = "https://example.com/file.exe".into();
        assert!(!official_release(&rel));
    }

    /// Why a check failed, by what the server answered: its limit, the proxy, else its status.
    #[test]
    fn a_failed_check_says_why_in_plain_words() {
        assert_eq!(CheckError::from_status(403), CheckError::Limited);
        assert_eq!(CheckError::from_status(429), CheckError::Limited);
        assert_eq!(CheckError::from_status(407), CheckError::Proxy);
        assert_eq!(CheckError::from_status(502), CheckError::Server(502));
        for e in [
            CheckError::Offline("x".into()),
            CheckError::TimedOut,
            CheckError::Limited,
            CheckError::Proxy,
            CheckError::Server(502),
            CheckError::BadAnswer("y".into()),
        ] {
            let words = e.words();
            assert!(!words.is_empty());
            // Plain words: no developer's terms in what the window says.
            for jargon in ["reqwest", "error sending request", "HTTP", "os error"] {
                assert!(!words.contains(jargon), "{words}");
            }
        }
        assert!(CheckError::Server(502).words().contains("502"));
    }
}
