use super::*;

impl HomeView {
    pub(super) fn render_home(
        &self,
        pad: &PadState,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let running = self.bridge.is_running();
        let fault = matches!(status, Status::Fault(_));
        let (dot_color, pill_bg, pill_text) = if pad.connected {
            (t.success, t.success_subtle, t.success)
        } else if fault {
            (t.warning, t.warning_subtle, t.warning)
        } else if running {
            (t.accent, t.accent_subtle, t.accent)
        } else {
            (t.text_muted, t.card_elevated, t.text_secondary)
        };
        let headline = if pad.connected {
            "DualShock 4 ready"
        } else if fault {
            "Driver check needed"
        } else if running {
            "Waiting for controller"
        } else {
            "Bridge paused"
        };
        let needs_driver = matches!(status, Status::Fault(m) if m.starts_with(crate::virtual_pad::unavailable_prefix()));
        let subline = if pad.connected {
            "Your controller is mapped live as an Xbox 360 gamepad."
        } else if fault {
            if needs_driver {
                if cfg!(windows) {
                    "Install the ViGEmBus driver, then press Start."
                } else {
                    "Give this user access to /dev/uinput, then press Start."
                }
            } else if cfg!(windows) {
                "Verify ViGEmBus is installed, then start the bridge again."
            } else {
                "Check that uinput is available, then start the bridge again."
            }
        } else if running {
            "Connect by USB, or hold Share + PS to pair over Bluetooth."
        } else {
            "Start the bridge when you're ready to play."
        };
        let battery_text = pad
            .battery
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "—".into());
        let battery_bar = pad.battery.map(|v| {
            let col = if v <= 20 && !pad.charging {
                t.warning
            } else {
                t.success
            };
            (v as f32 / 100.0, col)
        });
        let conn_text = if !pad.connected {
            "Not connected"
        } else if pad.usb {
            "USB"
        } else {
            "Bluetooth"
        };
        let conn_detail = if pad.connected && pad.rate_hz > 0 {
            format!("{} Hz report rate", pad.rate_hz)
        } else if pad.connected {
            "Live HID link".into()
        } else {
            "No controller detected".into()
        };
        let light_opt = light_color(&self.cfg, now_secs());
        let light_swatch = light_opt.unwrap_or([79, 140, 255]);

        div()
            .id("home-scroll")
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
                    .w_full()
                    .flex_shrink_0()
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
                                    .child("Dashboard"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.text_muted)
                                    .child("DualShock 4 → Xbox 360 companion"),
                            ),
                    )
                    .child(
                        div()
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(999.))
                            .bg(t.card_bg)
                            .border_1()
                            .border_color(t.border_subtle)
                            .text_xs()
                            .text_color(t.text_muted)
                            .child(concat!("Version ", env!("CARGO_PKG_VERSION"))),
                    )
                    .children(self.update_url.clone().map(|url| {
                        div()
                            .id("update-available")
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(999.))
                            .cursor_pointer()
                            .bg(t.accent)
                            .text_xs()
                            .text_color(rgb(0xffffff))
                            .child("Update available")
                            .on_click(move |_, _, cx| cx.open_url(&url))
                    }),
                    ),
            )
            .children({
                let mut notes: Vec<&str> = Vec::new();
                if crate::OTHER_VIRTUAL.load(Ordering::Acquire) {
                    notes.push("Another virtual controller (VIIPER) is running. Close its app to avoid double input.");
                }
                if pad.connected && !pad.charging && pad.battery.is_some_and(|b| b <= 15) {
                    notes.push("Controller battery is low. Plug it in soon.");
                }
                if crate::hidhide::HIDING.load(Ordering::Acquire) {
                    notes.push("Your PS4 controller is hidden from games. It comes back when you stop or quit.");
                }
                notes.into_iter().map(|n| {
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .text_sm()
                        .text_color(t.text_secondary)
                        .whitespace_normal()
                        .child(n)
                })
            })
            .children((cfg!(windows) && !crate::hidhide::installed()).then(|| {
                div()
                    .id("get-hidhide")
                    .text_sm()
                    .text_color(t.accent)
                    .cursor_pointer()
                    .child("Games seeing two controllers? Get HidHide")
                    .on_click(|_, _, cx| cx.open_url("https://github.com/nefarius/HidHide/releases/latest"))
            }))
            // Clean status-focused hero card (no duplicate live controller test)
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .rounded(px(16.))
                    .bg(t.hero_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(px(2.))
                            .bg(rgba(color_rgba(light_swatch, if pad.connected { 0xc8 } else { 0x55 }))),
                    )
                    .child(
                        div()
                            .w_full()
                            .p_5()
                            .flex()
                            .flex_col()
                            .gap_5()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(
                                        div().flex().items_start().w_full().min_w(px(0.)).child(
                                            div()
                                                .max_w_full()
                                                .min_w(px(0.))
                                                .px(px(9.))
                                                .py(px(3.))
                                                .rounded(px(999.))
                                                .bg(pill_bg)
                                                .flex()
                                                .items_start()
                                                .gap(px(6.))
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .mt(px(3.))
                                                        .size(px(6.5))
                                                        .rounded(px(999.))
                                                        .bg(dot_color),
                                                )
                                                .child(
                                                    div()
                                                        .min_w(px(0.))
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(pill_text)
                                                        .whitespace_normal()
                                                        .child(status.label()),
                                                ),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.text_primary)
                                            .child(headline),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w(px(0.))
                                            .text_sm()
                                            .text_color(t.text_secondary)
                                            .whitespace_normal()
                                            .child(subline),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(self.action_button(running, cx))
                                    .when(needs_driver && cfg!(windows), |el| {
                                        el.child(
                                            div()
                                                .id("get-vigembus")
                                                .px_3()
                                                .py(px(8.))
                                                .rounded(px(8.))
                                                .cursor_pointer()
                                                .bg(t.accent)
                                                .text_xs()
                                                .text_color(rgb(0xffffff))
                                                .child("Download ViGEmBus")
                                                .on_click(|_, _, cx| {
                                                    cx.open_url("https://github.com/nefarius/ViGEmBus/releases/latest");
                                                }),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("open-test")
                                            .px_3()
                                            .py(px(8.))
                                            .rounded(px(8.))
                                            .cursor_pointer()
                                            .bg(t.card_elevated)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .hover(|el| {
                                                el.bg(t.hover_bg)
                                                    .border_color(t.border_strong)
                                            })
                                            .text_sm()
                                            .text_color(t.text_secondary)
                                            .child("Controller test")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.tab = ActiveTab::ControllerTest;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("open-settings")
                                            .px_3()
                                            .py(px(8.))
                                            .rounded(px(8.))
                                            .cursor_pointer()
                                            .bg(t.card_elevated)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .hover(|el| {
                                                el.bg(t.hover_bg)
                                                    .border_color(t.border_strong)
                                            })
                                            .text_sm()
                                            .text_color(t.text_secondary)
                                            .child("Settings")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.tab = ActiveTab::Settings;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("open-lightbar")
                                            .px_3()
                                            .py(px(8.))
                                            .rounded(px(8.))
                                            .cursor_pointer()
                                            .bg(t.card_elevated)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .hover(|el| {
                                                el.bg(t.hover_bg)
                                                    .border_color(t.border_strong)
                                            })
                                            .text_sm()
                                            .text_color(t.text_secondary)
                                            .child("Lightbar")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.tab = ActiveTab::Lightbar;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .px_5()
                            .py(px(12.))
                            .border_t_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(self.chip(
                                "Deadzone",
                                format!("{}% / {}%", self.cfg.left_deadzone, self.cfg.right_deadzone),
                            ))
                            .child(self.chip(
                                "Startup",
                                if self.cfg.run_at_startup {
                                    "On".into()
                                } else {
                                    "Off".into()
                                },
                            )),
                    ),
            )
            // Metrics row
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(self.metric_card(
                        "Battery",
                        battery_text,
                        if pad.charging {
                            "Charging".into()
                        } else {
                            "Controller".into()
                        },
                        battery_bar,
                        None,
                    ))
                    .child(self.metric_card(
                        "Connection",
                        conn_text.into(),
                        conn_detail,
                        None,
                        None,
                    ))
                    .child(self.metric_card(
                        "Lightbar",
                        self.cfg.light_mode.label().into(),
                        format!("{}%", self.cfg.light_brightness),
                        None,
                        Some(light_swatch),
                    )),
            )
            .when(!pad.connected, |el| {
                el.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .rounded(px(12.))
                        .bg(if fault {
                            t.warning_subtle
                        } else {
                            t.card_bg
                        })
                        .border_1()
                        .border_color(if fault {
                            t.warning_border
                        } else {
                            t.border_subtle
                        })
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if fault { t.warning } else { t.text_secondary })
                                .child(if fault {
                                    "Troubleshooting"
                                } else {
                                    "Quick connect"
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_muted)
                                .w_full()
                                .min_w(px(0.))
                                .whitespace_normal()
                                .child(if fault {
                                    if cfg!(windows) {
                                        "Install or restart the ViGEmBus driver, then click Start bridge above."
                                    } else {
                                        "Load the uinput module and grant this user access to /dev/uinput, then click Start bridge above."
                                    }
                                } else {
                                    "Plug in via micro-USB, or hold Share + PS for 3 seconds to pair your DualShock 4 over Bluetooth."
                                }),
                        ),
                )
            })
    }
}
