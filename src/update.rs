//! Looks for a newer Whisker among the project's GitHub releases.
//!
//! This is the only part of Whisker that uses the network. It runs when the user
//! asks for it, or at start if the user turned that on. It asks GitHub for the
//! latest release and sends nothing about the user or their files. It never
//! downloads or installs anything: the user gets the release page.

use std::process::Stdio;

use serde::Deserialize;

const LATEST: &str = "https://api.github.com/repos/znraznra/whisker/releases/latest";
/// Only a page under this address is ever opened.
const PAGES: &str = "https://github.com/znraznra/whisker/releases/";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    /// A newer release: its version and its page.
    Newer(String, String),
    /// The project has no release yet.
    None,
    Failed(String),
}

impl State {
    pub fn text(&self) -> String {
        match self {
            State::Idle => "Whisker has not looked for updates since it started.".into(),
            State::Checking => "Looking for updates...".into(),
            State::Current => format!("Whisker {VERSION} is the latest release."),
            State::Newer(v, _) => format!("Whisker {v} is available. You have {VERSION}."),
            State::None => "No release of Whisker has been published on GitHub yet.".into(),
            State::Failed(why) => format!("Whisker could not look for updates: {why}"),
        }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    html_url: String,
}

/// Ask GitHub for the latest release.
pub async fn check() -> State {
    // `-q` first keeps a personal curl configuration (and any login in it) out.
    let out = tokio::process::Command::new("curl")
        .args(["-q", "--silent", "--show-error", "--location", "--proto", "=https", "--max-time", "20", "--max-filesize", "1000000"])
        .args(["--user-agent", "whisker-update-check", "--header", "Accept: application/vnd.github+json"])
        .args(["--write-out", "\n%{http_code}", LATEST])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await;
    match out {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => State::Failed("the program curl is not installed.".into()),
        Err(e) => State::Failed(format!("{e}.")),
        Ok(o) if !o.status.success() => {
            tracing::warn!("update check: {}", String::from_utf8_lossy(&o.stderr).trim());
            State::Failed("GitHub did not answer. Check the network connection.".into())
        }
        Ok(o) => read(&String::from_utf8_lossy(&o.stdout), VERSION),
    }
}

/// Read curl's output: the answer, then the HTTP status on the last line.
fn read(out: &str, current: &str) -> State {
    let (body, code) = out.rsplit_once('\n').unwrap_or(("", out));
    match code.trim() {
        "200" => {}
        "404" => return State::None,
        "403" | "429" => return State::Failed("GitHub has had too many requests from this network. Try again later.".into()),
        c => return State::Failed(format!("GitHub answered with status {c}.")),
    }
    let Ok(r) = serde_json::from_str::<Release>(body) else {
        return State::Failed("the answer from GitHub was not understood.".into());
    };
    let (Some(new), Some(cur)) = (version(&r.tag_name), version(current)) else {
        return State::Failed("the latest release has no version number.".into());
    };
    if new <= cur {
        return State::Current;
    }
    let url = if is_release_page(&r.html_url) { r.html_url } else { format!("{PAGES}latest") };
    let [a, b, c] = new;
    State::Newer(format!("{a}.{b}.{c}"), url)
}

/// "v1.2.3" or "1.2" as numbers. A suffix such as "-1" is left out.
fn version(tag: &str) -> Option<[u64; 3]> {
    let t = tag.trim().trim_start_matches(['v', 'V']);
    let t = t.split(['-', '+']).next()?;
    let mut out = [0; 3];
    let mut parts = t.split('.');
    for (i, slot) in out.iter_mut().enumerate() {
        match parts.next() {
            Some(p) => *slot = p.parse().ok()?,
            None if i > 0 => break,
            None => return None,
        }
    }
    parts.next().is_none().then_some(out)
}

pub fn is_release_page(url: &str) -> bool {
    url.starts_with(PAGES) && url.chars().all(|c| c.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, url: &str) -> String {
        format!("{{\"tag_name\":\"{tag}\",\"html_url\":\"{url}\",\"body\":\"line\\nline\"}}\n200")
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("v0.10.0") > version("0.9.9"));
        assert_eq!(version("1.2"), Some([1, 2, 0]));
        assert_eq!(version("v1.2.3-1"), Some([1, 2, 3]));
        for bad in ["", "v", "nightly", "1.2.3.4", "1.x"] {
            assert_eq!(version(bad), None, "{bad}");
        }
    }

    #[test]
    fn answers_are_read() {
        let page = "https://github.com/znraznra/whisker/releases/tag/v0.2.0";
        assert_eq!(read(&answer("v0.2.0", page), "0.1.0"), State::Newer("0.2.0".into(), page.into()));
        assert_eq!(read(&answer("v0.1.0", page), "0.1.0"), State::Current);
        assert_eq!(read(&answer("v0.0.9", page), "0.1.0"), State::Current);
        assert_eq!(read("{\"message\":\"Not Found\"}\n404", "0.1.0"), State::None);
        for bad in ["", "\n500", "oops\n200", "{}\n403"] {
            assert!(matches!(read(bad, "0.1.0"), State::Failed(_)), "{bad:?}");
        }
    }

    #[test]
    fn only_the_projects_own_release_page_is_opened() {
        let State::Newer(_, url) = read(&answer("v9.0.0", "https://example.com/x"), "0.1.0") else { panic!() };
        assert!(is_release_page(&url));
        assert!(!is_release_page("https://github.com/znraznra/whisker/releases.evil/"));
        assert!(!is_release_page("file:///etc/passwd"));
    }
}
