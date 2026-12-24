use super::*;

/// Your GitHub "username/repository". Leave empty to turn the check off.
const REPO: &str = "unbound-1995/PS4-to-Xbox-Controller-Wrapper";

fn version_parts(v: &str) -> Option<Vec<u32>> {
    let mut parts = v
        .trim_start_matches('v')
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<Vec<u32>>>()?;
    parts.resize(3, 0); // so "1.0" and "1.0.0" compare as equal
    Some(parts)
}

/// Asks GitHub where "latest release" points and returns that page if it is newer.
/// Uses the curl.exe that ships with Windows, so no extra libraries are needed.
fn newer_release() -> Option<String> {
    if REPO.is_empty() {
        return None;
    }
    let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    cmd.args([
        "-s",
        "-m",
        "10",
        "-o",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
        "-w",
        "%{redirect_url}",
    ])
        .arg(format!("https://github.com/{REPO}/releases/latest"));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // no console window
    let url = String::from_utf8(cmd.output().ok()?.stdout).ok()?;
    let (_, tag) = url.trim().rsplit_once("/tag/")?;
    let newer = version_parts(tag)? > version_parts(env!("CARGO_PKG_VERSION"))?;
    newer.then(|| url.trim().to_string())
}

impl HomeView {
    /// Runs once, off the UI thread. Any failure just means no button.
    pub(super) fn check_for_update(&mut self, cx: &mut Context<Self>) {
        self.update_checked = true;
        let job = cx.background_executor().spawn(async { newer_release() });
        cx.spawn(async move |this, cx| {
            let found = job.await;
            let _ = this.update(cx, |this, cx| {
                this.update_url = found;
                cx.notify();
            });
        })
        .detach();
    }
}
