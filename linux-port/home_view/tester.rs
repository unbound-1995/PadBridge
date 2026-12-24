use super::*;

/// Crisp mini circular analog stick scope showing live position vector & deadzone.
pub(super) fn stick_scope(x: f32, y: f32, dz: f32, pressed: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let c = b.center();
            let r = (f32::from(b.size.width).min(f32::from(b.size.height)) * 0.5) - 2.;
            let ring = Bounds::new(point(c.x - px(r), c.y - px(r)), size(px(r * 2.), px(r * 2.)));
            window.paint_quad(quad(
                ring,
                px(r),
                rgb(0x0b0e14),
                px(1.0),
                rgba(if pressed { 0x4f8cff_aa } else { 0xffffff_1e }),
                BorderStyle::default(),
            ));
            // Subtle crosshairs
            let h_line = Bounds::new(point(c.x - px(r - 2.), c.y - px(0.5)), size(px((r - 2.) * 2.), px(1.)));
            let v_line = Bounds::new(point(c.x - px(0.5), c.y - px(r - 2.)), size(px(1.), px((r - 2.) * 2.)));
            window.paint_quad(fill(h_line, rgba(0xffffff_12)));
            window.paint_quad(fill(v_line, rgba(0xffffff_12)));
            // Deadzone circle
            if dz > 0.005 {
                let dr = (r * dz.clamp(0.0, 0.4)).max(2.);
                let dz_b = Bounds::new(point(c.x - px(dr), c.y - px(dr)), size(px(dr * 2.), px(dr * 2.)));
                window.paint_quad(quad(
                    dz_b,
                    px(dr),
                    rgba(0x4f8cff_18),
                    px(1.0),
                    rgba(0x4f8cff_4a),
                    BorderStyle::default(),
                ));
            }
            // Live dot
            let moved = x * x + y * y > 0.01;
            let px_x = c.x + px(x.clamp(-1., 1.) * (r - 4.));
            let px_y = c.y - px(y.clamp(-1., 1.) * (r - 4.));
            let dot = Bounds::new(point(px_x - px(3.2), px_y - px(3.2)), size(px(6.4), px(6.4)));
            window.paint_quad(
                fill(
                    dot,
                    rgb(if pressed {
                        0xffffff
                    } else if moved {
                        0x60a5fa
                    } else {
                        0x475569
                    }),
                )
                .corner_radii(px(3.2)),
            );
        },
    )
    .size(px(44.))
    .flex_shrink_0()
}

impl HomeView {
    pub(super) fn render_test(&self, pad: &PadState, status: &Status) -> impl IntoElement {
        let t = self.theme;
        let light = light_color(&self.cfg, now_secs());
        let dz_l = self.cfg.left_deadzone as f32 / 100.0;
        let dz_r = self.cfg.right_deadzone as f32 / 100.0;
        let pressed: Vec<(&str, &str)> = BUTTON_LABELS
            .iter()
            .filter(|(bit, _, _)| pad.buttons & *bit != 0)
            .map(|(bit, ps, _xb)| {
                let key = match *bit {
                    btn::CROSS => "cross",
                    btn::CIRCLE => "circle",
                    btn::SQUARE => "square",
                    btn::TRIANGLE => "triangle",
                    btn::L1 => "l1",
                    btn::R1 => "r1",
                    btn::L3 => "l3",
                    btn::R3 => "r3",
                    btn::SHARE => "share",
                    btn::OPTIONS => "options",
                    btn::PS => "ps",
                    btn::TOUCHPAD => "touchpad",
                    btn::UP => "up",
                    btn::DOWN => "down",
                    btn::LEFT => "left",
                    btn::RIGHT => "right",
                    _ => "",
                };
                let mapped = self.cfg.resolved_target(key);
                (*ps, if mapped == "None" { "Unmapped" } else { mapped })
            })
            .collect();

        div()
            .id("test-scroll")
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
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
                                    .child("Controller test"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(t.text_muted)
                                    .child("Verify DualShock 4 buttons, sticks, triggers, and lightbar."),
                            ),
                    )
                    .child(
                        div()
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(999.))
                            .bg(if pad.connected {
                                t.success_subtle
                            } else {
                                t.card_bg
                            })
                            .border_1()
                            .border_color(t.border_subtle)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if pad.connected {
                                t.success
                            } else {
                                t.text_muted
                            })
                            .child(if pad.connected {
                                "LIVE INPUT"
                            } else {
                                "NO INPUT"
                            }),
                    ),
            )
            // Full DualShock 4 interactive stage with ambient lightbar glow
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .h(px(300.))
                    .rounded(px(16.))
                    .bg(t.hero_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(div().w_full().h(px(1.)).bg(t.specular_top))
                    .child(
                        div()
                            .flex_1()
                            .p_4()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .pb_1()
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w(px(0.))
                                            .text_xs()
                                            .text_color(t.text_muted)
                                            .whitespace_normal()
                                            .child(status.label()),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w(px(0.))
                                            .text_xs()
                                            .text_color(t.text_muted)
                                            .whitespace_normal()
                                            .child(format!(
                                            "DZ  L {}%  ·  R {}%  ·  {}",
                                            self.cfg.left_deadzone,
                                            self.cfg.right_deadzone,
                                            if self.cfg.swap_ab_xy {
                                                "Swapped AB/XY"
                                            } else {
                                                "Standard AB/XY"
                                            }
                                        )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h(px(0.))
                                    .child(pad_view(pad.clone(), light, dz_l, dz_r)),
                            ),
                    ),
            )
            // Trigger bars + Report rate
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(self.metric_card(
                        "Left trigger",
                        format!("{:.0}%", pad.l2 * 100.),
                        "L2 / LT".into(),
                        Some((pad.l2, t.accent)),
                        None,
                    ))
                    .child(self.metric_card(
                        "Right trigger",
                        format!("{:.0}%", pad.r2 * 100.),
                        "R2 / RT".into(),
                        Some((pad.r2, t.accent)),
                        None,
                    ))
                    .child(self.metric_card(
                        "App delay",
                        format!("{:.2} ms", pad.delay_us as f32 / 1000.0),
                        "Peak processing".into(),
                        None,
                        None,
                    ))
                    .child(self.metric_card(
                        "Report rate",
                        format!("{} Hz", pad.rate_hz),
                        if pad.usb {
                            "USB"
                        } else if pad.connected {
                            "BT"
                        } else {
                            "Idle"
                        }
                        .into(),
                        None,
                        None,
                    )),
            )
            // Mini analog stick scopes + active button mapping pills
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .rounded(px(12.))
                    .bg(t.card_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .px_4()
                    .py(px(10.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(stick_scope(
                                        pad.lx,
                                        pad.ly,
                                        dz_l,
                                        pad.buttons & btn::L3 != 0,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(t.text_secondary)
                                                    .child("Left stick"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_muted)
                                                    .child(format!("{:+.2}, {:+.2}", pad.lx, pad.ly)),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(stick_scope(
                                        pad.rx,
                                        pad.ry,
                                        dz_r,
                                        pad.buttons & btn::R3 != 0,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(t.text_secondary)
                                                    .child("Right stick"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_muted)
                                                    .child(format!("{:+.2}, {:+.2}", pad.rx, pad.ry)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(5.))
                            .when(pressed.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(t.text_muted)
                                        .child("No buttons pressed"),
                                )
                            })
                            .children(pressed.into_iter().take(5).map(|(ps, xb)| {
                                div()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(6.))
                                    .bg(t.accent_subtle)
                                    .border_1()
                                    .border_color(t.accent_border)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .child(format!("{ps}  →  {xb}"))
                            })),
                    ),
            )
    }
}
