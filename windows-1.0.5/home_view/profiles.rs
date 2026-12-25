use super::*;

impl HomeView {
    /// Writes the profile off the UI thread so saving never stalls the window.
    pub(super) fn save_named_profile(&mut self, raw: &str, cx: &mut Context<Self>) {
        let name = raw.trim().to_string();
        if name.is_empty() {
            self.feedback = Some(("Enter a profile name first.".into(), true));
            return;
        }
        if self.saving_profile {
            return;
        }
        self.saving_profile = true;
        self.feedback = Some((format!("Saving profile \"{name}\"…"), false));
        let snapshot = self.bridge.config();
        let typed = name.clone();
        let job = cx.background_executor().spawn(async move {
            save_profile(&name, &snapshot).map(|saved| (saved, list_profiles()))
        });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                this.saving_profile = false;
                match result {
                    Ok((saved, profiles)) => {
                        this.cfg = this.bridge.update_config(|c| c.active_profile = saved.clone());
                        this.profiles = profiles;
                        if this.profile_name.trim() == typed {
                            this.profile_name.clear();
                        }
                        this.feedback = Some((format!("Saved profile \"{saved}\""), false));
                    }
                    Err(e) => this.feedback = Some((e, true)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_profiles_card(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let focused = self.profile_focus.is_focused(window);
        let active_name = self.cfg.active_profile.clone();
        let saved_list = self.profiles.clone();
        let draft = self.profile_name.clone();

        div()
            .w_full()
            .flex_shrink_0()
            .rounded(px(14.))
            .bg(t.card_bg)
            .border_1()
            .border_color(t.border_subtle)
            .flex()
            .flex_col()
            .child(div().w_full().h(px(1.)).rounded_t(px(14.)).bg(t.specular_top))
            .child(
                div()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text_secondary)
                                            .child("PROFILES"),
                                    )
                                    .child(
                                        div()
                                            .px(px(8.))
                                            .py(px(2.))
                                            .rounded(px(6.))
                                            .bg(t.accent_subtle)
                                            .border_1()
                                            .border_color(t.accent_border)
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.accent)
                                            .child(format!("Active: {active_name}")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id("copy-profile-json")
                                            .px(px(9.))
                                            .py(px(4.))
                                            .rounded(px(6.))
                                            .bg(t.card_elevated)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .hover(|s| s.bg(t.hover_bg).border_color(t.border_strong))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child("Copy JSON")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                match this.cfg.export_json() {
                                                    Ok(json) => {
                                                        cx.write_to_clipboard(ClipboardItem::new_string(json));
                                                        this.feedback = Some(("Copied profile JSON to clipboard".into(), false));
                                                    }
                                                    Err(e) => this.feedback = Some((e, true)),
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("import-profile-json")
                                            .px(px(9.))
                                            .py(px(4.))
                                            .rounded(px(6.))
                                            .bg(t.card_elevated)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .hover(|s| s.bg(t.hover_bg).border_color(t.border_strong))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child("Import JSON")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(raw) = cx.read_from_clipboard().and_then(|item| item.text()) {
                                                    match Config::from_json(&raw) {
                                                        Ok(imported) => {
                                                            // Keep the one-time hiding upgrade flag, which older exports don't have.
                                                            this.cfg = this.bridge.update_config(|c| {
                                                                let applied = c.hidhide_default_applied;
                                                                *c = imported.clone();
                                                                c.hidhide_default_applied = applied;
                                                            });
                                                            this.picker_hsv = [
                                                                rgb_to_hsv(this.cfg.light_color),
                                                                rgb_to_hsv(this.cfg.light_color2),
                                                            ];
                                                            this.feedback = Some(("Imported settings from clipboard JSON".into(), false));
                                                        }
                                                        Err(e) => this.feedback = Some((e, true)),
                                                    }
                                                } else {
                                                    this.feedback = Some(("Clipboard has no JSON text to import.".into(), true));
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("open-profiles-folder")
                                            .px(px(9.))
                                            .py(px(4.))
                                            .rounded(px(6.))
                                            .bg(t.card_elevated)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .hover(|s| s.bg(t.hover_bg).border_color(t.border_strong))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child("Open folder")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let dir = profiles_dir();
                                                let _ = std::fs::create_dir_all(&dir);
                                                #[cfg(windows)]
                                                {
                                                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                                                }
                                                this.feedback = Some((format!("Profiles: {}", dir.display()), false));
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    // Profile selector dropdown + Save button
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child({
                                let is_open = self.open_dropdown == OpenDropdown::Profile;
                                let dd_list = saved_list.clone();
                                let cur_active = active_name.clone();
                                div()
                                    .relative()
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .id("profile-dropdown-trigger")
                                            .h(px(32.))
                                            .min_w(px(148.))
                                            .px(px(10.))
                                            .rounded(px(8.))
                                            .bg(t.sidebar_bg)
                                            .border_1()
                                            .border_color(if is_open { t.accent } else { t.border_subtle })
                                            .hover(|s| s.border_color(t.border_strong))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(t.text_primary)
                                                    .child(active_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_muted)
                                                    .child(if is_open { "▴" } else { "▾" }),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.dd_closed_at.is_some_and(|at| at.elapsed() < Duration::from_millis(120)) {
                                                    return;
                                                }
                                                this.open_dropdown = if this.open_dropdown == OpenDropdown::Profile {
                                                    OpenDropdown::None
                                                } else {
                                                    this.profiles = list_profiles();
                                                    OpenDropdown::Profile
                                                };
                                                cx.notify();
                                            })),
                                    )
                                    .when(is_open, |el| {
                                        el.child(
                                            deferred(
                                                div()
                                                    .absolute()
                                                    .top(px(36.))
                                                    .left_0()
                                                    .w(px(210.))
                                                    .rounded(px(10.))
                                                    .bg(rgb(0x111722))
                                                    .border_1()
                                                    .border_color(t.border_strong)
                                                    .p_1()
                                                    .occlude()
                                                    .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                                        this.open_dropdown = OpenDropdown::None;
                                                        this.dd_closed_at = Some(std::time::Instant::now());
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div()
                                                            .id("profile-dd-scroll")
                                                            .w_full()
                                                            .max_h(px(220.))
                                                            .overflow_y_scroll()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.))
                                                            .when(dd_list.is_empty(), |menu| {
                                                                menu.child(
                                                                    div()
                                                                        .px(px(9.))
                                                                        .py(px(6.))
                                                                        .text_xs()
                                                                        .text_color(t.text_muted)
                                                                        .child("No saved profiles yet"),
                                                                )
                                                            })
                                                            .children(dd_list.into_iter().enumerate().map(|(idx, pname)| {
                                                                let selected = pname.eq_ignore_ascii_case(&cur_active);
                                                                let p_load = pname.clone();
                                                                div()
                                                                    .id(("prof-dd-item", idx))
                                                                    .w_full()
                                                                    .px(px(9.))
                                                                    .py(px(6.))
                                                                    .rounded(px(6.))
                                                                    .cursor_pointer()
                                                                    .bg(if selected { t.accent_subtle } else { rgba(0x000000_00) })
                                                                    .hover(|s| s.bg(if selected { t.accent_subtle } else { t.hover_bg }))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_between()
                                                                    .gap_2()
                                                                    .child(
                                                                        div()
                                                                            .text_xs()
                                                                            .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                                                            .text_color(if selected { t.text_primary } else { t.text_secondary })
                                                                            .child(pname),
                                                                    )
                                                                    .when(selected, |r| {
                                                                        r.child(div().text_xs().text_color(t.accent).child("✓"))
                                                                    })
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        match this.bridge.apply_profile(&p_load) {
                                                                            Ok(loaded) => {
                                                                                this.cfg = loaded;
                                                                                this.picker_hsv = [
                                                                                    rgb_to_hsv(this.cfg.light_color),
                                                                                    rgb_to_hsv(this.cfg.light_color2),
                                                                                ];
                                                                                this.feedback_seen = None;
this.feedback = Some((format!("Loaded profile \"{p_load}\""), false));
                                                                            }
                                                                            Err(e) => this.feedback = Some((e, true)),
                                                                        }
                                                                        this.open_dropdown = OpenDropdown::None;
                                                                        cx.notify();
                                                                    }))
                                                            })),
                                                    ),
                                            )
                                            .with_priority(1),
                                        )
                                    })
                            })
                            .child(
                                div()
                                    .id("profile-name-input")
                                    .track_focus(&self.profile_focus)
                                    .flex_1()
                                    .min_w(px(150.))
                                    .h(px(32.))
                                    .px(px(10.))
                                    .rounded(px(8.))
                                    .bg(t.sidebar_bg)
                                    .border_1()
                                    .border_color(if focused { t.accent } else { t.border_subtle })
                                    .flex()
                                    .items_center()
                                    .cursor_text()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            window.focus(&this.profile_focus, cx);
                                            cx.notify();
                                        }),
                                    )
                                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                                        let key = ev.keystroke.key.as_str();
                                        let mods = ev.keystroke.modifiers;
                                        if key == "backspace" {
                                            this.profile_name.pop();
                                            cx.stop_propagation();
                                            cx.notify();
                                        } else if key == "enter" {
                                            let name = this.profile_name.clone();
                                            this.save_named_profile(&name, cx);
                                            cx.stop_propagation();
                                            cx.notify();
                                        } else if !mods.control && !mods.alt && !mods.platform {
                                            if this.profile_name.len() < 40 {
                                                if let Some(ch) = ev.keystroke.key_char.as_deref() {
                                                    for c in ch.chars() {
                                                        if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                                                            this.profile_name.push(c);
                                                        }
                                                    }
                                                } else if key == "space" {
                                                    this.profile_name.push(' ');
                                                }
                                            }
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    }))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if draft.is_empty() { t.text_muted } else { t.text_primary })
                                            .child(if draft.is_empty() {
                                                if focused { "Type profile name…".into() } else { "New profile name (e.g. FPS, Racing)…".into() }
                                            } else if focused {
                                                format!("{draft}|")
                                            } else {
                                                draft
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .id("save-profile-btn")
                                    .flex_shrink_0()
                                    .px(px(12.))
                                    .py(px(7.))
                                    .rounded(px(8.))
                                    .bg(t.accent)
                                    .hover(|s| s.opacity(0.92))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .child("Save profile")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let name = this.profile_name.clone();
                                        this.save_named_profile(&name, cx);
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Saved profiles list
                    .when(!saved_list.is_empty(), |el| {
                        el.child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .pt_1()
                                .children(saved_list.into_iter().enumerate().map(|(idx, name)| {
                                    let is_active = name.eq_ignore_ascii_case(&active_name);
                                    let n_load = name.clone();
                                    let n_upd = name.clone();
                                    let confirming = self.confirm_delete.as_ref().is_some_and(|(n, _)| *n == name);
                                    let n_del = name.clone();
                                    div()
                                        .w_full()
                                        .px_3()
                                        .py(px(7.))
                                        .rounded(px(8.))
                                        .bg(if is_active { t.accent_subtle } else { t.sidebar_bg })
                                        .border_1()
                                        .border_color(if is_active { t.accent_border } else { t.border_subtle })
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id(("load-prof", idx))
                                                .flex_1()
                                                .min_w(px(120.))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(if is_active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                        .text_color(if is_active { t.text_primary } else { t.text_secondary })
                                                        .child(name),
                                                )
                                                .when(is_active, |r| {
                                                    r.child(div().text_xs().text_color(t.accent).child("Loaded"))
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    match this.bridge.apply_profile(&n_load) {
                                                        Ok(loaded) => {
                                                            this.cfg = loaded;
                                                            this.picker_hsv = [
                                                                rgb_to_hsv(this.cfg.light_color),
                                                                rgb_to_hsv(this.cfg.light_color2),
                                                            ];
                                                            this.feedback_seen = None;
this.feedback = Some((format!("Loaded profile \"{n_load}\""), false));
                                                        }
                                                        Err(e) => this.feedback = Some((e, true)),
                                                    }
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .child(
                                                    div()
                                                        .id(("upd-prof", idx))
                                                        .px(px(8.))
                                                        .py(px(3.))
                                                        .rounded(px(6.))
                                                        .bg(t.card_elevated)
                                                        .border_1()
                                                        .border_color(t.border_subtle)
                                                        .hover(|s| s.bg(t.hover_bg))
                                                        .cursor_pointer()
                                                        .text_xs()
                                                        .text_color(t.text_secondary)
                                                        .child("Update")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.save_named_profile(&n_upd, cx);
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(
                                                    div()
                                                        .id(("del-prof", idx))
                                                        .px(px(7.))
                                                        .py(px(3.))
                                                        .rounded(px(6.))
                                                        .bg(t.card_elevated)
                                                        .border_1()
                                                        .border_color(t.border_subtle)
                                                        .hover(|s| s.bg(t.danger_subtle))
                                                        .cursor_pointer()
                                                        .text_xs()
                                                        .text_color(if confirming { t.danger_text } else { t.text_muted })
                                                        .child(if confirming { "Confirm?" } else { "Delete" })
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            let armed = this.confirm_delete.as_ref().is_some_and(|(n, _)| *n == n_del);
                                                            if !armed {
                                                                this.confirm_delete = Some((n_del.clone(), std::time::Instant::now()));
                                                                cx.notify();
                                                                return;
                                                            }
                                                            this.confirm_delete = None;
                                                            match delete_profile(&n_del) {
                                                                Ok(()) => {
                                                                    this.profiles = list_profiles();
                                                                    this.feedback = Some((format!("Deleted profile \"{n_del}\""), false));
                                                                }
                                                                Err(e) => this.feedback = Some((e, true)),
                                                            }
                                                            cx.notify();
                                                        })),
                                                ),
                                        )
                                })),
                        )
                    }),
            )
    }
}
