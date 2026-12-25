use super::*;

impl HomeView {
    pub(super) fn render_lightbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let mode = self.cfg.light_mode;
        let live_rgb = light_color(&self.cfg, now_secs()).unwrap_or([79, 140, 255]);
        let active_slot = if mode == LightMode::Fade {
            self.editing_slot.min(1)
        } else {
            0
        };
        let slot_rgb = if active_slot == 0 {
            self.cfg.light_color
        } else {
            self.cfg.light_color2
        };
        let (h, s, v) = self.picker_hsv[active_slot];
        let show_color_controls = matches!(
            mode,
            LightMode::Solid | LightMode::Breathe | LightMode::Fade | LightMode::Stock
        );
        let show_speed = mode.animated();

        div()
            .id("lightbar-scroll")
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
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child("Lightbar studio"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(t.text_muted)
                            .child("Live DualShock 4 LED strip preview. Drag bars to tune."),
                    ),
            )
            // Zoomed-in DualShock 4 top-edge lightbar preview + mode pills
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
                            .gap_3()
                            .child(
                                div()
                                    .w_full()
                                    .rounded(px(11.))
                                    .bg(t.sidebar_bg)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .overflow_hidden()
                                    .child(ds4_lightbar_closeup(live_rgb)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .p(px(3.))
                                            .rounded(px(8.))
                                            .bg(t.sidebar_bg)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .gap(px(2.))
                                            .children(LightMode::ALL.into_iter().enumerate().map(
                                                |(idx, m)| {
                                                    let selected = mode == m;
                                                    div()
                                                        .id(("light-mode", idx))
                                                        .px(px(11.))
                                                        .py(px(5.))
                                                        .rounded(px(6.))
                                                        .cursor_pointer()
                                                        .bg(if selected {
                                                            t.accent
                                                        } else {
                                                            rgba(0x000000_00)
                                                        })
                                                        .hover(|el| {
                                                            el.bg(if selected {
                                                                t.accent
                                                            } else {
                                                                t.hover_bg
                                                            })
                                                        })
                                                        .text_xs()
                                                        .font_weight(if selected {
                                                            FontWeight::MEDIUM
                                                        } else {
                                                            FontWeight::NORMAL
                                                        })
                                                        .text_color(if selected {
                                                            rgb(0xffffff)
                                                        } else {
                                                            t.text_secondary
                                                        })
                                                        .child(m.label())
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.mutate_cfg(true, |c| {
                                                                    c.light_mode = m
                                                                });
                                                                cx.notify();
                                                            },
                                                        ))
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .px(px(8.))
                                            .py(px(3.))
                                            .rounded(px(6.))
                                            .bg(t.card_elevated)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child(format!(
                                                "#{:02X}{:02X}{:02X}",
                                                live_rgb[0], live_rgb[1], live_rgb[2]
                                            )),
                                    ),
                            )
                            .child(div().text_xs().text_color(t.text_muted).child(mode.blurb())),
                    ),
            )
            // Color picker card
            .when(show_color_controls, |el| {
                el.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .rounded(px(14.))
                        .bg(t.card_bg)
                        .border_1()
                        .border_color(t.border_subtle)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(div().w_full().h(px(1.)).bg(t.specular_top))
                        .child(
                            div()
                                .p_4()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    div()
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
                                                        .child(if mode == LightMode::Fade {
                                                            "FADE COLORS"
                                                        } else {
                                                            "COLOR PALETTE"
                                                        }),
                                                )
                                                .when(mode == LightMode::Fade, |row| {
                                                    row.child(
                                                        div()
                                                            .id("slot-0")
                                                            .px(px(8.))
                                                            .py(px(3.))
                                                            .rounded(px(6.))
                                                            .cursor_pointer()
                                                            .bg(if active_slot == 0 {
                                                                t.active_bg
                                                            } else {
                                                                t.sidebar_bg
                                                            })
                                                            .border_1()
                                                            .border_color(if active_slot == 0 {
                                                                t.border_strong
                                                            } else {
                                                                t.border_subtle
                                                            })
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.))
                                                            .child(
                                                                div()
                                                                    .size(px(10.))
                                                                    .rounded(px(999.))
                                                                    .bg(rgb(color_u32(
                                                                        self.cfg.light_color,
                                                                    ))),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(t.text_primary)
                                                                    .child("Color A"),
                                                            )
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.editing_slot = 0;
                                                                    cx.notify();
                                                                },
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("slot-1")
                                                            .px(px(8.))
                                                            .py(px(3.))
                                                            .rounded(px(6.))
                                                            .cursor_pointer()
                                                            .bg(if active_slot == 1 {
                                                                t.active_bg
                                                            } else {
                                                                t.sidebar_bg
                                                            })
                                                            .border_1()
                                                            .border_color(if active_slot == 1 {
                                                                t.border_strong
                                                            } else {
                                                                t.border_subtle
                                                            })
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.))
                                                            .child(
                                                                div()
                                                                    .size(px(10.))
                                                                    .rounded(px(999.))
                                                                    .bg(rgb(color_u32(
                                                                        self.cfg.light_color2,
                                                                    ))),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(t.text_primary)
                                                                    .child("Color B"),
                                                            )
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.editing_slot = 1;
                                                                    cx.notify();
                                                                },
                                                            )),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div().text_xs().text_color(t.text_muted).child(format!(
                                                "RGB {}, {}, {}  ·  #{:02X}{:02X}{:02X}",
                                                slot_rgb[0],
                                                slot_rgb[1],
                                                slot_rgb[2],
                                                slot_rgb[0],
                                                slot_rgb[1],
                                                slot_rgb[2]
                                            )),
                                        ),
                                )
                                .child(
                                    div().flex().flex_wrap().gap_2().children(
                                        PRESETS.into_iter().enumerate().map(
                                            |(idx, (_name, preset))| {
                                                let selected = slot_rgb == preset;
                                                div()
                                                    .id(("swatch", idx))
                                                    .flex_1()
                                                    .min_w(px(64.))
                                                    .h(px(30.))
                                                    .rounded(px(8.))
                                                    .bg(rgb(color_u32(preset)))
                                                    .border_2()
                                                    .border_color(if selected {
                                                        rgb(0xffffff)
                                                    } else {
                                                        rgba(0xffffff_1c)
                                                    })
                                                    .hover(|s| s.opacity(0.9))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        let slot = if this.cfg.light_mode
                                                            == LightMode::Fade
                                                        {
                                                            this.editing_slot.min(1)
                                                        } else {
                                                            0
                                                        };
                                                        this.picker_hsv[slot] = rgb_to_hsv(preset);
                                                        this.mutate_cfg(true, |c| {
                                                            if slot == 0 {
                                                                c.light_color = preset;
                                                            } else {
                                                                c.light_color2 = preset;
                                                            }
                                                            if c.light_mode == LightMode::Stock {
                                                                c.light_mode = LightMode::Solid;
                                                            }
                                                        });
                                                        cx.notify();
                                                    }))
                                            },
                                        ),
                                    ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_4()
                                        .pt_1()
                                        .child(self.color_wheel(h, s, v, cx))
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .gap_3()
                                                .min_w(px(200.))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.text_muted)
                                                        .child("Drag the wheel for hue & saturation."),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_3()
                                                        .child(
                                                            div()
                                                                .w(px(68.))
                                                                .text_xs()
                                                                .text_color(t.text_muted)
                                                                .child("Intensity"),
                                                        )
                                                        .child(div().flex_1().min_w(px(0.)).child(
                                                            self.spectrum_bar(SliderId::Val, v, 2, h, cx),
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_3()
                                                        .child(
                                                            div()
                                                                .w(px(68.))
                                                                .text_xs()
                                                                .text_color(t.text_muted)
                                                                .child("Hue"),
                                                        )
                                                        .child(div().flex_1().min_w(px(0.)).child(
                                                            self.spectrum_bar(SliderId::Hue, h, 0, h, cx),
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_3()
                                                        .child(
                                                            div()
                                                                .w(px(68.))
                                                                .text_xs()
                                                                .text_color(t.text_muted)
                                                                .child("Saturation"),
                                                        )
                                                        .child(div().flex_1().min_w(px(0.)).child(
                                                            self.spectrum_bar(SliderId::Sat, s, 1, h, cx),
                                                        )),
                                                ),
                                        ),
                                ),
                        ),
                )
            })
            // Brightness & Speed sliders
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .flex_shrink_0()
                            .min_w(px(240.))
                            .rounded(px(14.))
                            .bg(t.card_bg)
                            .border_1()
                            .border_color(t.border_subtle)
                            .px_4()
                            .py_3()
                            .child(self.setting_slider_row(
                                SliderId::Brightness,
                                "bright-dec",
                                "bright-inc",
                                "Brightness",
                                if mode == LightMode::Stock { "Switch off Default mode to adjust LED brightness." } else { "Overall LED output level." },
                                format!("{}%", self.cfg.light_brightness),
                                self.cfg.light_brightness as f32 / 100.0,
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.light_brightness = c.light_brightness.saturating_sub(5);
                                    });
                                },
                                |this, _| {
                                    this.mutate_cfg(true, |c| {
                                        c.light_brightness =
                                            c.light_brightness.saturating_add(5).min(100);
                                    });
                                },
                                cx,
                            )),
                    )
                    .when(show_speed, |el| {
                        el.child(
                            div()
                                .flex_1()
                                .min_w(px(250.))
                                .rounded(px(14.))
                                .bg(t.card_bg)
                                .border_1()
                                .border_color(t.border_subtle)
                                .px_4()
                                .py_3()
                                .child(self.setting_slider_row(
                                    SliderId::Speed,
                                    "speed-dec",
                                    "speed-inc",
                                    "Animation speed",
                                    "How fast the effect cycles.",
                                    format!("{}", self.cfg.light_speed),
                                    (self.cfg.light_speed.saturating_sub(1)) as f32 / 99.0,
                                    |this, _| {
                                        this.mutate_cfg(true, |c| {
                                            c.light_speed = c.light_speed.saturating_sub(5).max(1);
                                        });
                                    },
                                    |this, _| {
                                        this.mutate_cfg(true, |c| {
                                            c.light_speed =
                                                c.light_speed.saturating_add(5).min(100);
                                        });
                                    },
                                    cx,
                                )),
                        )
                    }),
            )
    }
}
