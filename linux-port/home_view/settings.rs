use super::*;

impl HomeView {
    pub(super) fn ds4_display_name(key: &str) -> &'static str {
        match key {
            "cross" => "Cross",
            "circle" => "Circle",
            "square" => "Square",
            "triangle" => "Triangle",
            "l1" => "L1",
            "r1" => "R1",
            "l3" => "L3",
            "r3" => "R3",
            "share" => "Share",
            "options" => "Options",
            "ps" => "PS",
            "touchpad" => "Touchpad",
            "up" => "D-Up",
            "down" => "D-Down",
            "left" => "D-Left",
            "right" => "D-Right",
            _ => "Button",
        }
    }

    pub(super) fn render_button_remap_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let override_count = self.cfg.button_map.len();
        let open_dd = self.open_dropdown;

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
                                            .child("PER-BUTTON REMAPPING"),
                                    )
                                    .child(
                                        div()
                                            .px(px(7.))
                                            .py(px(2.))
                                            .rounded(px(6.))
                                            .bg(if override_count > 0 { t.accent_subtle } else { t.sidebar_bg })
                                            .border_1()
                                            .border_color(if override_count > 0 { t.accent_border } else { t.border_subtle })
                                            .text_xs()
                                            .text_color(if override_count > 0 { t.accent } else { t.text_muted })
                                            .child(if override_count == 0 {
                                                "All default".into()
                                            } else {
                                                format!("{override_count} custom")
                                            }),
                                    ),
                            )
                            .when(override_count > 0, |el| {
                                el.child(
                                    div()
                                        .id("reset-all-remaps")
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
                                        .child("Reset all")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.mutate_cfg(true, |c| c.clear_button_overrides());
                                            this.open_dropdown = OpenDropdown::None;
                                            this.feedback = Some(("Cleared custom button remaps".into(), false));
                                            cx.notify();
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.text_muted)
                            .child("Use the dropdown menus to remap any DualShock 4 button to a different Xbox 360 output."),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(Config::DS4_KEYS.into_iter().enumerate().map(|(idx, key)| {
                                let label = Self::ds4_display_name(key);
                                let def_target = self.cfg.default_target(key).to_string();
                                let current_override = self.cfg.button_map.get(key).map(String::as_str);
                                let is_custom = current_override.is_some();
                                let trigger_label = match current_override {
                                    Some("None") => "Disabled".to_string(),
                                    Some(val) => val.to_string(),
                                    None => format!("{def_target} (Default)"),
                                };
                                let is_open = open_dd == OpenDropdown::Remap(key);
                                let targets: Vec<&'static str> = std::iter::once("Default")
                                    .chain(Config::XBOX_TARGETS.into_iter())
                                    .collect();
                                let cur_ov_owned = current_override.map(String::from);

                                div()
                                    .min_w(px(268.))
                                    .flex_1()
                                    .px(px(10.))
                                    .py(px(7.))
                                    .rounded(px(8.))
                                    .bg(if is_custom { t.accent_subtle } else { t.sidebar_bg })
                                    .border_1()
                                    .border_color(if is_open {
                                        t.accent
                                    } else if is_custom {
                                        t.accent_border
                                    } else {
                                        t.border_subtle
                                    })
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(88.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(t.text_primary)
                                                    .whitespace_normal()
                                                    .child(label),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_muted)
                                                    .whitespace_normal()
                                                    .child(format!("Default: {def_target}")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .id(("remap-dd-btn", idx))
                                                    .h(px(30.))
                                                    .min_w(px(148.))
                                                    .px(px(9.))
                                                    .rounded(px(7.))
                                                    .bg(if is_custom { rgb(0x16243d) } else { t.card_bg })
                                                    .border_1()
                                                    .border_color(if is_open {
                                                        t.accent
                                                    } else if is_custom {
                                                        t.accent_border
                                                    } else {
                                                        t.border_subtle
                                                    })
                                                    .hover(|s| s.border_color(t.border_strong))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(if is_custom { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                                            .text_color(if is_custom { t.text_primary } else { t.text_secondary })
                                                            .child(trigger_label),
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
                                                        this.open_dropdown = if this.open_dropdown == OpenDropdown::Remap(key) {
                                                            OpenDropdown::None
                                                        } else {
                                                            OpenDropdown::Remap(key)
                                                        };
                                                        cx.notify();
                                                    })),
                                            )
                                            .when(is_open, |el| {
                                                let def_label = format!("Default ({def_target})");
                                                el.child(
                                                    deferred(
                                                        div()
                                                            .absolute()
                                                            .top(px(34.))
                                                            .right_0()
                                                            .w(px(176.))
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
                                                                    .id(("remap-dd-list", idx))
                                                                    .w_full()
                                                                    .max_h(px(232.))
                                                                    .overflow_y_scroll()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap(px(2.))
                                                                    .children(targets.into_iter().enumerate().map(|(t_idx, target)| {
                                                                        let selected = if target == "Default" {
                                                                            cur_ov_owned.is_none()
                                                                        } else {
                                                                            cur_ov_owned.as_deref() == Some(target)
                                                                        };
                                                                        let opt_label = if target == "Default" {
                                                                            def_label.clone()
                                                                        } else if target == "None" {
                                                                            "Disabled (None)".to_string()
                                                                        } else {
                                                                            target.to_string()
                                                                        };
                                                                        div()
                                                                            .id(("remap-opt", idx * 32 + t_idx))
                                                                            .w_full()
                                                                            .px(px(9.))
                                                                            .py(px(5.))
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
                                                                                    .child(opt_label),
                                                                            )
                                                                            .when(selected, |r| {
                                                                                r.child(div().text_xs().text_color(t.accent).child("✓"))
                                                                            })
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                this.mutate_cfg(true, |c| {
                                                                                    c.set_button_override(key, target);
                                                                                });
                                                                                this.open_dropdown = OpenDropdown::None;
                                                                                cx.notify();
                                                                            }))
                                                                    })),
                                                            ),
                                                    )
                                                    .with_priority(1),
                                                )
                                            }),
                                    )
                            })),
                    ),
            )
    }

    pub(super) fn render_settings(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let tp_options = Config::TOUCHPAD_OPTIONS;

        div()
            .id("settings-scroll")
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child("Settings"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.text_muted)
                                    .child("Drag sliders or flip toggles. Changes save automatically."),
                            ),
                    )
                    .child(
                        div()
                            .id("reset-defaults")
                            .px_3()
                            .py(px(6.))
                            .rounded(px(7.))
                            .bg(t.card_bg)
                            .border_1()
                            .border_color(t.border_subtle)
                            .hover(|s| s.bg(t.hover_bg).border_color(t.border_strong))
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_secondary)
                            .child("Reset defaults")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cfg = this.bridge.reset_config();
                                this.picker_hsv = [
                                    rgb_to_hsv(this.cfg.light_color),
                                    rgb_to_hsv(this.cfg.light_color2),
                                ];
                                let _ = set_startup(this.cfg.run_at_startup);
                                this.open_dropdown = OpenDropdown::None;
                                this.feedback = Some(("Defaults restored".into(), false));
                                cx.notify();
                            })),
                    ),
            )
            .when_some(self.feedback.clone(), |el, (msg, is_err)| {
                el.child(
                    div()
                        .px_3()
                        .py(px(7.))
                        .rounded(px(8.))
                        .bg(if is_err {
                            t.warning_subtle
                        } else {
                            t.success_subtle
                        })
                        .border_1()
                        .border_color(if is_err {
                            t.warning_border
                        } else {
                            t.border_subtle
                        })
                        .text_xs()
                        .text_color(if is_err { t.warning } else { t.success })
                        .child(msg),
                )
            })
            // Profiles
            .child(self.render_profiles_card(window, cx))
            // Sticks & Triggers
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .rounded(px(14.))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .child(div().w_full().h(px(1.)).bg(t.specular_top))
                    .child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .pb_1()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_secondary)
                                    .child("STICKS & TRIGGERS"),
                            )
                            .child(self.setting_slider_row(
                                SliderId::LeftDz,
                                "ldz-dec",
                                "ldz-inc",
                                "Left stick deadzone",
                                "Filters drift near center on the left analog stick.",
                                format!("{}%", self.cfg.left_deadzone),
                                self.cfg.left_deadzone as f32 / MAX_DEADZONE as f32,
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.left_deadzone = c.left_deadzone.saturating_sub(1)
                                    });
                                },
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.left_deadzone = (c.left_deadzone + 1).min(MAX_DEADZONE)
                                    });
                                },
                                cx,
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_slider_row(
                                SliderId::RightDz,
                                "rdz-dec",
                                "rdz-inc",
                                "Right stick deadzone",
                                "Independent deadzone for camera / aim stick.",
                                format!("{}%", self.cfg.right_deadzone),
                                self.cfg.right_deadzone as f32 / MAX_DEADZONE as f32,
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.right_deadzone = c.right_deadzone.saturating_sub(1)
                                    });
                                },
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.right_deadzone = (c.right_deadzone + 1).min(MAX_DEADZONE)
                                    });
                                },
                                cx,
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_slider_row(
                                SliderId::TriggerDz,
                                "tdz-dec",
                                "tdz-inc",
                                "Trigger deadzone",
                                "Ignores light resting pressure on L2 and R2.",
                                format!("{}%", self.cfg.trigger_deadzone),
                                self.cfg.trigger_deadzone as f32 / MAX_DEADZONE as f32,
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.trigger_deadzone = c.trigger_deadzone.saturating_sub(1)
                                    });
                                },
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.trigger_deadzone =
                                            (c.trigger_deadzone + 1).min(MAX_DEADZONE)
                                    });
                                },
                                cx,
                            )),
                    ),
            )
            // Button Mapping
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .rounded(px(14.))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .child(div().w_full().h(px(1.)).bg(t.specular_top))
                    .child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .pb_1()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_secondary)
                                    .child("BUTTON MAPPING"),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .py(px(10.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(190.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(t.text_primary)
                                                    .child("Touchpad click"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_muted)
                                                    .child("Map pressing the DualShock 4 touchpad to an Xbox button."),
                                            ),
                                    )
                                    .child({
                                        let is_open = self.open_dropdown == OpenDropdown::Touchpad;
                                        let cur_tp = self.cfg.touchpad.clone();
                                        div()
                                            .relative()
                                            .flex_shrink_0()
                                            .child(
                                                div()
                                                    .id("tp-dd-trigger")
                                                    .h(px(30.))
                                                    .min_w(px(124.))
                                                    .px(px(10.))
                                                    .rounded(px(7.))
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
                                                            .child(cur_tp.clone()),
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
                                                        this.open_dropdown = if this.open_dropdown == OpenDropdown::Touchpad {
                                                            OpenDropdown::None
                                                        } else {
                                                            OpenDropdown::Touchpad
                                                        };
                                                        cx.notify();
                                                    })),
                                            )
                                            .when(is_open, |el| {
                                                el.child(
                                                    deferred(
                                                        div()
                                                            .absolute()
                                                            .top(px(34.))
                                                            .right_0()
                                                            .w(px(150.))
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
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap(px(2.))
                                                                    .children(tp_options.into_iter().enumerate().map(|(idx, opt)| {
                                                                        let active = cur_tp == opt;
                                                                        div()
                                                                            .id(("tp-opt", idx))
                                                                            .w_full()
                                                                            .px(px(9.))
                                                                            .py(px(5.))
                                                                            .rounded(px(6.))
                                                                            .cursor_pointer()
                                                                            .bg(if active { t.accent_subtle } else { rgba(0x000000_00) })
                                                                            .hover(|s| s.bg(if active { t.accent_subtle } else { t.hover_bg }))
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(
                                                                                div()
                                                                                    .text_xs()
                                                                                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                                                                    .text_color(if active { t.text_primary } else { t.text_secondary })
                                                                                    .child(opt),
                                                                            )
                                                                            .when(active, |r| {
                                                                                r.child(div().text_xs().text_color(t.accent).child("✓"))
                                                                            })
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                this.mutate_cfg(true, |c| {
                                                                                    c.touchpad = opt.into();
                                                                                });
                                                                                this.open_dropdown = OpenDropdown::None;
                                                                                cx.notify();
                                                                            }))
                                                                    })),
                                                            ),
                                                    )
                                                    .with_priority(1),
                                                )
                                            })
                                    }),
                            )
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_toggle_row(
                                "toggle-swap-face",
                                "Swap A/B and X/Y layout",
                                "Nintendo-style face button swap for games that prefer it.",
                                self.cfg.swap_ab_xy,
                                cx,
                                |this| this.mutate_cfg(true, |c| c.swap_ab_xy = !c.swap_ab_xy),
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_toggle_row(
                                "toggle-swap-sticks",
                                "Swap left and right sticks",
                                "Exchanges movement and camera sticks (southpaw).",
                                self.cfg.swap_sticks,
                                cx,
                                |this| this.mutate_cfg(true, |c| c.swap_sticks = !c.swap_sticks),
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_toggle_row(
                                "toggle-inv-ly",
                                "Invert left stick Y-axis",
                                "Flips up and down on the left analog stick.",
                                self.cfg.invert_left_y,
                                cx,
                                |this| {
                                    this.mutate_cfg(true, |c| c.invert_left_y = !c.invert_left_y)
                                },
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_toggle_row(
                                "toggle-inv-ry",
                                "Invert right stick Y-axis",
                                "Flips up and down on the right analog stick.",
                                self.cfg.invert_right_y,
                                cx,
                                |this| {
                                    this.mutate_cfg(true, |c| c.invert_right_y = !c.invert_right_y)
                                },
                            )),
                    ),
            )
            // Per-button remapping
            .child(self.render_button_remap_card(cx))
            // System & Startup
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .rounded(px(14.))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .child(div().w_full().h(px(1.)).bg(t.specular_top))
                    .child(
                        div()
                            .p_4()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .pb_1()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_secondary)
                                    .child("SYSTEM & STARTUP"),
                            )
                            .child(self.setting_toggle_row(
                                "toggle-auto-start",
                                "Auto-start bridge on launch",
                                "Immediately connect and emulate when PadBridge opens.",
                                self.cfg.auto_start,
                                cx,
                                |this| this.mutate_cfg(true, |c| c.auto_start = !c.auto_start),
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_toggle_row(
                                "toggle-win-startup",
                                if cfg!(windows) { "Launch at Windows startup" } else { "Launch at login" },
                                if cfg!(windows) {
                                    "Starts quietly in the background when you sign in to Windows."
                                } else {
                                    "Starts quietly in the background when you sign in."
                                },
                                self.cfg.run_at_startup,
                                cx,
                                |this| {
                                    let next = !this.cfg.run_at_startup;
                                    match set_startup(next) {
                                        Ok(()) => {
                                            this.mutate_cfg(true, |c| c.run_at_startup = next);
                                            this.feedback = Some((
                                                if next {
                                                    if cfg!(windows) { "Added to Windows startup".into() } else { "Added to login startup".into() }
                                                } else if cfg!(windows) {
                                                    "Removed from Windows startup".into()
                                                } else {
                                                    "Removed from login startup".into()
                                                },
                                                false,
                                            ));
                                        }
                                        Err(e) => {
                                            this.feedback = Some((
                                                format!("Could not update startup: {e}"),
                                                true,
                                            ));
                                        }
                                    }
                                },
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_toggle_row(
                                "toggle-hidhide",
                                "Hide PS4 controller from games",
                                if cfg!(windows) {
                                    "Needs HidHide installed. Restart your game after changing this."
                                } else {
                                    "Grabs the PS4 controller so games do not see it. Restart your game after changing this."
                                },
                                self.cfg.hide_controller,
                                cx,
                                |this| this.mutate_cfg(true, |c| c.hide_controller = !c.hide_controller),
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.setting_toggle_row(
                                "toggle-tray",
                                "Minimize & close to system tray",
                                "Keeps the bridge running silently. Restart required to apply.",
                                self.cfg.to_tray,
                                cx,
                                |this| {
                                    this.mutate_cfg(true, |c| c.to_tray = !c.to_tray);
                                    this.feedback = Some((
                                        "Restart the app to apply tray change".into(),
                                        false,
                                    ));
                                },
                            ))
                            .child(div().h(px(1.)).bg(t.border_subtle))
                            .child(self.update_check_row(cx)),
                    ),
            )
    }
}
