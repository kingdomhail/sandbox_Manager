use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Shadow, Stroke,     TextStyle,
};

pub const SPACE_4: f32 = 4.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_24: f32 = 24.0;
pub const RADIUS: f32 = 8.0;
pub const TEXT_TITLE: f32 = 20.0;
pub const TEXT_BODY: f32 = 14.0;
pub const TEXT_SMALL: f32 = 12.0;

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

const PALETTE_ID: &str = "sandbox-manager-palette";

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub sunken: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub danger_fill: Color32,
    pub danger_soft: Color32,
    pub on_accent: Color32,
    pub line: Color32,
}

const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xF7, 0xF7, 0xF5),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    sunken: Color32::from_rgb(0xF1, 0xF2, 0xF0),
    text: Color32::from_rgb(0x1C, 0x1F, 0x1C),
    muted: Color32::from_rgb(0x5E, 0x65, 0x60),
    accent: Color32::from_rgb(0x1F, 0x6B, 0x3A),
    accent_hover: Color32::from_rgb(0x18, 0x56, 0x2E),
    accent_soft: Color32::from_rgb(0xE7, 0xF3, 0xEA),
    danger: Color32::from_rgb(0x9B, 0x2C, 0x2C),
    danger_fill: Color32::from_rgb(0x9B, 0x2C, 0x2C),
    danger_soft: Color32::from_rgb(0xF8, 0xEA, 0xEA),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    line: Color32::from_rgb(0xE4, 0xE6, 0xE3),
};

const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x12, 0x14, 0x12),
    surface: Color32::from_rgb(0x1C, 0x1F, 0x1C),
    sunken: Color32::from_rgb(0x17, 0x19, 0x17),
    text: Color32::from_rgb(0xF3, 0xF4, 0xF2),
    muted: Color32::from_rgb(0xA7, 0xAF, 0xA9),
    accent: Color32::from_rgb(0x1F, 0x6B, 0x3A),
    accent_hover: Color32::from_rgb(0x2A, 0x86, 0x49),
    accent_soft: Color32::from_rgb(0x1A, 0x2E, 0x22),
    danger: Color32::from_rgb(0xE0, 0x8A, 0x8A),
    danger_fill: Color32::from_rgb(0x8E, 0x2F, 0x2F),
    danger_soft: Color32::from_rgb(0x3A, 0x22, 0x22),
    on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    line: Color32::from_rgb(0x2C, 0x31, 0x2E),
};

pub fn palette(dark: bool) -> Palette {
    if dark { DARK } else { LIGHT }
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        FontData::from_static(INTER_REGULAR),
    );
    fonts.font_data.insert(
        "Inter-SemiBold".to_owned(),
        FontData::from_static(INTER_SEMIBOLD),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "Inter".to_owned());
    fonts.families.insert(
        FontFamily::Name("Bold".into()),
        vec!["Inter-SemiBold".to_owned(), "Inter".to_owned()],
    );
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    if let Some(bold) = fonts.families.get_mut(&FontFamily::Name("Bold".into())) {
        bold.push("phosphor".into());
    }
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let colors = palette(dark);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(PALETTE_ID), colors));
    let mut style = (*ctx.style()).clone();
    style.visuals = visuals(colors);
    style.spacing.item_spacing = egui::vec2(SPACE_8, SPACE_8);
    style.spacing.button_padding = egui::vec2(SPACE_12, SPACE_8);
    style.spacing.interact_size = egui::vec2(36.0, 32.0);
    style.spacing.window_margin = egui::Margin::same(SPACE_16);
    style.spacing.indent = SPACE_16;
    style.text_styles = [
        (TextStyle::Heading, FontId::new(TEXT_TITLE, bold())),
        (TextStyle::Body, FontId::new(TEXT_BODY, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(TEXT_BODY, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(TEXT_SMALL, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);
}

pub fn colors(ui: &egui::Ui) -> Palette {
    ui.ctx()
        .data(|data| data.get_temp(egui::Id::new(PALETTE_ID)))
        .unwrap_or(LIGHT)
}

pub fn bold() -> FontFamily {
    FontFamily::Name("Bold".into())
}

pub fn title(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).size(TEXT_TITLE).family(bold())
}

pub fn section(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).size(TEXT_BODY).family(bold())
}

pub fn body(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).size(TEXT_BODY)
}

pub fn small(ui: &egui::Ui, text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).size(TEXT_SMALL).color(colors(ui).muted)
}

pub fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        mix_channel(from.r(), to.r(), t),
        mix_channel(from.g(), to.g(), t),
        mix_channel(from.b(), to.b(), t),
        mix_channel(from.a(), to.a(), t),
    )
}

fn mix_channel(from: u8, to: u8, t: f32) -> u8 {
    (f32::from(from) + (f32::from(to) - f32::from(from)) * t).round() as u8
}

pub fn icon_text(icon: &str, label: &str) -> String {
    format!("{icon}  {label}")
}

pub fn card_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::none()
        .fill(colors(ui).surface)
        .rounding(Rounding::same(RADIUS))
        .inner_margin(egui::Margin::same(SPACE_16))
}

pub fn panel_frame(fill: Color32) -> egui::Frame {
    egui::Frame::none()
        .fill(fill)
        .inner_margin(egui::Margin::same(SPACE_16))
}

pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
    DangerStrong,
}

pub fn button(ui: &mut egui::Ui, label: impl Into<String>, kind: ButtonKind) -> egui::Response {
    let palette = colors(ui);
    let (rest, hover, foreground) = match kind {
        ButtonKind::Primary => (palette.accent, palette.accent_hover, palette.on_accent),
        ButtonKind::Secondary => (palette.sunken, palette.line, palette.text),
        ButtonKind::Danger => (
            palette.danger_soft,
            mix(palette.danger_soft, palette.danger, 0.16),
            palette.danger,
        ),
        ButtonKind::DangerStrong => (
            palette.danger_fill,
            mix(palette.danger_fill, Color32::BLACK, 0.12),
            palette.on_accent,
        ),
    };
    ui.scope(|ui| {
        paint_button(ui, rest, hover, foreground);
        ui.add(egui::Button::new(label.into()).min_size(egui::vec2(0.0, 32.0)))
    })
    .inner
}

fn paint_button(ui: &mut egui::Ui, rest: Color32, hover: Color32, foreground: Color32) {
    let widgets = &mut ui.style_mut().visuals.widgets;
    tone(&mut widgets.noninteractive, rest, foreground);
    tone(&mut widgets.inactive, rest, foreground);
    tone(&mut widgets.open, rest, foreground);
    tone(&mut widgets.hovered, hover, foreground);
    tone(&mut widgets.active, hover, foreground);
}

fn tone(visuals: &mut egui::style::WidgetVisuals, fill: Color32, foreground: Color32) {
    visuals.weak_bg_fill = fill;
    visuals.fg_stroke.color = foreground;
    visuals.bg_stroke = Stroke::NONE;
    visuals.rounding = Rounding::same(RADIUS);
    visuals.expansion = 0.0;
}

fn visuals(palette: Palette) -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    visuals.dark_mode = palette.bg.r() < 40;
    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.bg;
    visuals.extreme_bg_color = palette.sunken;
    visuals.faint_bg_color = palette.sunken;
    visuals.code_bg_color = palette.sunken;
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.danger;
    visuals.error_fg_color = palette.danger;
    visuals.selection.bg_fill = palette.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.window_rounding = Rounding::same(10.0);
    visuals.menu_rounding = Rounding::same(RADIUS);
    let shadow = Color32::from_black_alpha(if visuals.dark_mode { 48 } else { 16 });
    visuals.window_shadow = Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 16.0,
        spread: 0.0,
        color: shadow,
    };
    visuals.popup_shadow = Shadow {
        offset: egui::vec2(0.0, 2.0),
        blur: 10.0,
        spread: 0.0,
        color: shadow,
    };
    visuals.widgets.noninteractive = widget(palette.sunken, palette.bg, Color32::TRANSPARENT, palette.muted, 0.0);
    visuals.widgets.inactive = widget(palette.sunken, palette.sunken, Color32::TRANSPARENT, palette.text, 0.0);
    visuals.widgets.hovered = widget(palette.line, palette.line, Color32::TRANSPARENT, palette.text, 0.0);
    visuals.widgets.active = widget(palette.line, palette.line, palette.accent, palette.text, 0.0);
    visuals.widgets.open = widget(palette.surface, palette.surface, Color32::TRANSPARENT, palette.text, 0.0);
    visuals
}

fn widget(fill: Color32, weak: Color32, stroke: Color32, text: Color32, expansion: f32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: weak,
        bg_stroke: Stroke::new(1.0_f32, stroke),
        rounding: Rounding::same(RADIUS),
        fg_stroke: Stroke::new(1.0_f32, text),
        expansion,
    }
}
