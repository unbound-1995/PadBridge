use gpui::{rgba, Rgba};

#[derive(Clone, Copy)]
pub struct Theme {
    pub sidebar_bg: Rgba,
    pub canvas_bg: Rgba,
    pub card_bg: Rgba,
    pub card_elevated: Rgba,
    pub hero_bg: Rgba,
    pub hover_bg: Rgba,
    pub active_bg: Rgba,
    pub track_bg: Rgba,
    pub border_subtle: Rgba,
    pub border_strong: Rgba,
    pub specular_top: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_subtle: Rgba,
    pub accent_border: Rgba,
    pub success: Rgba,
    pub success_subtle: Rgba,
    pub warning: Rgba,
    pub warning_subtle: Rgba,
    pub warning_border: Rgba,
    pub danger_subtle: Rgba,
    pub danger_border: Rgba,
    pub danger_text: Rgba,
}

impl Theme {
    pub fn slate_dark() -> Self {
        Self {
            // Layered obsidian surfaces with a cool blue tint for a premium, calm feel.
            sidebar_bg: rgba(0x0a0d14_ff),
            canvas_bg: rgba(0x0d111a_ff),
            card_bg: rgba(0x141a26_ff),
            card_elevated: rgba(0x1a2232_ff),
            hero_bg: rgba(0x121826_ff),
            hover_bg: rgba(0x1f2a3d_ff),
            active_bg: rgba(0x1c2a44_ff),
            track_bg: rgba(0x232d42_ff),
            border_subtle: rgba(0xffffff_10),
            border_strong: rgba(0xffffff_26),
            specular_top: rgba(0xffffff_1a),
            text_primary: rgba(0xf6f8fc_ff),
            text_secondary: rgba(0xa7b4cc_ff),
            text_muted: rgba(0x6f7f99_ff),
            accent: rgba(0x4f8cff_ff),
            accent_subtle: rgba(0x4f8cff_1f),
            accent_border: rgba(0x4f8cff_59),
            success: rgba(0x3ddc97_ff),
            success_subtle: rgba(0x3ddc97_18),
            warning: rgba(0xffc14a_ff),
            warning_subtle: rgba(0xffc14a_18),
            warning_border: rgba(0xffc14a_4d),
            danger_subtle: rgba(0xff5d6c_1a),
            danger_border: rgba(0xff5d6c_52),
            danger_text: rgba(0xffa3ab_ff),
        }
    }
}
