//! Where a crash report goes: the website's user guide, which says what to send and where, and
//! where a release's files (its symbols included) are served from.

/// The website: home page, user guide, downloads.
pub const SITE: &str = "https://www.ddownloader.tech";

/// A release's files at its version (`<DOWNLOADS>/v<version>/<file>`).
pub const DOWNLOADS: &str = "https://www.ddownloader.tech/files";

/// The page Report the problem opens: the guide, whose first page says how to send a report.
pub fn report_page() -> String {
    format!("{SITE}/help/")
}
