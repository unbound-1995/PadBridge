use super::*;

/// Your GitHub "username/repository". Leave empty to turn the check off.
const REPO: &str = "unbound-1995/PadBridge";

fn version_parts(v: &str) -> Option<Vec<u32>> {
    let mut parts = v
        .trim_start_matches('v')
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<Vec<u32>>>()?;
    parts.resize(3, 0); // so "1.0" and "1.0.0" compare as equal
    Some(parts)
}

/// Result of asking GitHub for the latest release.
#[derive(Clone, PartialEq)]
pub(super) enum UpdateCheck {
    /// A newer release exists; the string is its page.
    Newer(String),
    UpToDate,
    /// No network, no releases, or an unexpected reply.
    Failed,
}

/// Asks GitHub where "latest release" points and compares that version with this one.
/// Follows redirects so a renamed repository still yields the /tag/ URL.
/// Uses the curl.exe that ships with Windows, or curl on Linux, so no extra libraries are needed.
fn check_latest_release() -> UpdateCheck {
    if REPO.is_empty() {
        return UpdateCheck::Failed;
    }
    let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    cmd.args([
        "-sL",
        "-m",
        "10",
        "-o",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
        "-w",
        "%{url_effective}",
    ])
        .arg(format!("https://github.com/{REPO}/releases/latest"));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // no console window
    let Some(url) = cmd.output().ok().and_then(|o| String::from_utf8(o.stdout).ok()) else {
        return UpdateCheck::Failed;
    };
    let url = url.trim();
    let Some((_, tag)) = url.rsplit_once("/tag/") else {
        return UpdateCheck::Failed;
    };
    match (version_parts(tag), version_parts(env!("CARGO_PKG_VERSION"))) {
        (Some(latest), Some(current)) if latest > current => UpdateCheck::Newer(url.to_string()),
        (Some(_), Some(_)) => UpdateCheck::UpToDate,
        _ => UpdateCheck::Failed,
    }
}

impl HomeView {
    /// Runs once at startup, off the UI thread. Any failure just means no button.
    pub(super) fn check_for_update(&mut self, cx: &mut Context<Self>) {
        self.update_checked = true;
        let job = cx.background_executor().spawn(async { check_latest_release() });
        cx.spawn(async move |this, cx| {
            let found = job.await;
            let _ = this.update(cx, |this, cx| {
                if let UpdateCheck::Newer(url) = found {
                    this.update_url = Some(url);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The Settings "Check for updates" button. Unlike the startup check, it
    /// also reports "up to date" and failures.
    pub(super) fn check_for_update_manually(&mut self, cx: &mut Context<Self>) {
        if self.manual_update == ManualUpdate::Checking {
            return;
        }
        self.manual_update = ManualUpdate::Checking;
        cx.notify();
        let job = cx.background_executor().spawn(async { check_latest_release() });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                this.manual_update = match result {
                    UpdateCheck::Newer(url) => {
                        this.update_url = Some(url.clone());
                        ManualUpdate::Newer(url)
                    }
                    UpdateCheck::UpToDate => ManualUpdate::UpToDate,
                    UpdateCheck::Failed => ManualUpdate::Failed,
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Row at the bottom of Settings: version, a check button, and the result.
    pub(super) fn update_check_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let checking = self.manual_update == ManualUpdate::Checking;
        let (detail, is_error): (String, bool) = match &self.manual_update {
            ManualUpdate::Idle => (format!("You're using version {}.", env!("CARGO_PKG_VERSION")), false),
            ManualUpdate::Checking => ("Checking GitHub for a newer version…".into(), false),
            ManualUpdate::UpToDate => (format!("You're up to date (version {}).", env!("CARGO_PKG_VERSION")), false),
            ManualUpdate::Newer(_) => ("A newer version is available.".into(), false),
            ManualUpdate::Failed => ("Couldn't check for updates. Check your internet connection and try again.".into(), true),
        };
        let newer_url = match &self.manual_update {
            ManualUpdate::Newer(url) => Some(url.clone()),
            _ => None,
        };
        div()
            .w_full()
            .min_w(px(0.))
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .py(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child("Updates"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if is_error { t.danger_text } else { t.text_muted })
                            .child(detail),
                    ),
            )
            .children(newer_url.map(|url| {
                div()
                    .id("settings-update-available")
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(9.))
                    .cursor_pointer()
                    .bg(t.accent)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(0xffffff))
                    .hover(|s| s.opacity(0.92))
                    .child("Get update")
                    .on_click(move |_, _, cx| cx.open_url(&url))
            }))
            .child(
                div()
                    .id("settings-check-updates")
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(t.border_subtle)
                    .bg(t.card_bg)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if checking { t.text_muted } else { t.text_primary })
                    .when(!checking, |el| el.cursor_pointer().hover(|s| s.opacity(0.85)))
                    .child(if checking { "Checking…" } else { "Check for updates" })
                    .on_click(cx.listener(|this, _, _, cx| this.check_for_update_manually(cx))),
            )
    }
}
