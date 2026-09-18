use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct AppConfig {
    pub book_path: Option<PathBuf>,
    pub scroll_y: f32,
    pub block_index: usize,
    pub block_offset: f32,
    pub window_x: i32,
    pub window_y: i32,
    pub window_width: i32,
    pub window_height: i32,
    pub show_toc: bool,
    pub frameless: bool,
    pub escape_hides: bool,
    pub font_face: String,
    pub font_size: f32,
    pub font_weight: i32,
    pub font_italic: bool,
    pub text_color: u32,
    pub background_color: u32,
    pub line_gap: f32,
    pub paragraph_gap: f32,
    pub margin_left: f32,
    pub margin_top: f32,
    pub margin_right: f32,
    pub margin_bottom: f32,
    pub first_line_indent: bool,
    pub wheel_scale: f32,
    pub both_buttons_hide: bool,
    pub hide_taskbar_icon: bool,
    pub word_wrap: bool,
    pub compress_blank_lines: bool,
    pub progress_bar_reserved: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            book_path: None,
            scroll_y: 0.0,
            block_index: 0,
            block_offset: 0.0,
            window_x: i32::MIN,
            window_y: i32::MIN,
            window_width: 1150,
            window_height: 780,
            show_toc: true,
            frameless: false,
            escape_hides: true,
            font_face: "宋体".into(),
            font_size: 20.0,
            font_weight: 400,
            font_italic: false,
            text_color: 0x2b2926,
            background_color: 0xf7f2e8,
            line_gap: 2.0,
            paragraph_gap: 4.0,
            margin_left: 36.0,
            margin_top: 30.0,
            margin_right: 36.0,
            margin_bottom: 30.0,
            first_line_indent: true,
            wheel_scale: 0.42,
            both_buttons_hide: true,
            hide_taskbar_icon: false,
            word_wrap: true,
            compress_blank_lines: true,
            progress_bar_reserved: false,
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let mut config = Self::default();
        let Ok(text) = fs::read_to_string(config_path()) else {
            return config;
        };
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "book_path" => {
                    if !value.is_empty() {
                        config.book_path = Some(PathBuf::from(value));
                    }
                }
                "scroll_y" => config.scroll_y = value.parse().unwrap_or(config.scroll_y),
                "block_index" => config.block_index = value.parse().unwrap_or(config.block_index),
                "block_offset" => {
                    config.block_offset = value.parse().unwrap_or(config.block_offset)
                }
                "window_x" => config.window_x = value.parse().unwrap_or(config.window_x),
                "window_y" => config.window_y = value.parse().unwrap_or(config.window_y),
                "window_width" => {
                    config.window_width = value.parse().unwrap_or(config.window_width)
                }
                "window_height" => {
                    config.window_height = value.parse().unwrap_or(config.window_height)
                }
                "show_toc" => config.show_toc = parse_bool(value, config.show_toc),
                "frameless" => config.frameless = parse_bool(value, config.frameless),
                "escape_hides" => config.escape_hides = parse_bool(value, config.escape_hides),
                "font_face" => {
                    if !value.trim().is_empty() {
                        config.font_face = value.to_owned();
                    }
                }
                "font_size" => config.font_size = value.parse().unwrap_or(config.font_size),
                "font_weight" => config.font_weight = value.parse().unwrap_or(config.font_weight),
                "font_italic" => config.font_italic = parse_bool(value, config.font_italic),
                "text_color" => config.text_color = parse_hex(value, config.text_color),
                "background_color" => {
                    config.background_color = parse_hex(value, config.background_color)
                }
                "line_gap" => config.line_gap = value.parse().unwrap_or(config.line_gap),
                "paragraph_gap" => {
                    config.paragraph_gap = value.parse().unwrap_or(config.paragraph_gap)
                }
                "margin_left" => config.margin_left = value.parse().unwrap_or(config.margin_left),
                "margin_top" => config.margin_top = value.parse().unwrap_or(config.margin_top),
                "margin_right" => {
                    config.margin_right = value.parse().unwrap_or(config.margin_right)
                }
                "margin_bottom" => {
                    config.margin_bottom = value.parse().unwrap_or(config.margin_bottom)
                }
                "first_line_indent" => {
                    config.first_line_indent = parse_bool(value, config.first_line_indent)
                }
                "wheel_scale" => config.wheel_scale = value.parse().unwrap_or(config.wheel_scale),
                "both_buttons_hide" => {
                    config.both_buttons_hide = parse_bool(value, config.both_buttons_hide)
                }
                "double_click_hides" => {
                    config.both_buttons_hide = parse_bool(value, config.both_buttons_hide)
                }
                "hide_taskbar_icon" => {
                    config.hide_taskbar_icon = parse_bool(value, config.hide_taskbar_icon)
                }
                "word_wrap" => config.word_wrap = parse_bool(value, config.word_wrap),
                "compress_blank_lines" => {
                    config.compress_blank_lines = parse_bool(value, config.compress_blank_lines)
                }
                "progress_bar_reserved" => {
                    config.progress_bar_reserved = parse_bool(value, config.progress_bar_reserved)
                }
                _ => {}
            }
        }
        config.window_width = config.window_width.clamp(200, 7680);
        config.window_height = config.window_height.clamp(120, 4320);
        config.font_size = config.font_size.clamp(9.0, 72.0);
        config.font_weight = config.font_weight.clamp(100, 900);
        config.line_gap = config.line_gap.clamp(-8.0, 40.0);
        config.paragraph_gap = config.paragraph_gap.clamp(0.0, 80.0);
        config.margin_left = config.margin_left.clamp(0.0, 500.0);
        config.margin_top = config.margin_top.clamp(0.0, 500.0);
        config.margin_right = config.margin_right.clamp(0.0, 500.0);
        config.margin_bottom = config.margin_bottom.clamp(0.0, 500.0);
        config.wheel_scale = config.wheel_scale.clamp(0.05, 4.0);
        config
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path();
        let book = self
            .book_path
            .as_deref()
            .and_then(Path::to_str)
            .unwrap_or("");
        let text = format!(
            "book_path={book}\nscroll_y={}\nblock_index={}\nblock_offset={}\nwindow_x={}\nwindow_y={}\nwindow_width={}\nwindow_height={}\nshow_toc={}\nframeless={}\nescape_hides={}\nfont_face={}\nfont_size={}\nfont_weight={}\nfont_italic={}\ntext_color={:06x}\nbackground_color={:06x}\nline_gap={}\nparagraph_gap={}\nmargin_left={}\nmargin_top={}\nmargin_right={}\nmargin_bottom={}\nfirst_line_indent={}\nwheel_scale={}\nboth_buttons_hide={}\nhide_taskbar_icon={}\nword_wrap={}\ncompress_blank_lines={}\nprogress_bar_reserved={}\n",
            self.scroll_y,
            self.block_index,
            self.block_offset,
            self.window_x,
            self.window_y,
            self.window_width,
            self.window_height,
            self.show_toc,
            self.frameless,
            self.escape_hides,
            self.font_face,
            self.font_size,
            self.font_weight,
            self.font_italic,
            self.text_color,
            self.background_color,
            self.line_gap,
            self.paragraph_gap,
            self.margin_left,
            self.margin_top,
            self.margin_right,
            self.margin_bottom,
            self.first_line_indent,
            self.wheel_scale,
            self.both_buttons_hide,
            self.hide_taskbar_icon,
            self.word_wrap,
            self.compress_blank_lines,
            self.progress_bar_reserved,
        );
        fs::write(path, text)
    }
}

fn parse_bool(value: &str, fallback: bool) -> bool {
    match value.trim() {
        "1" | "true" | "yes" => true,
        "0" | "false" | "no" => false,
        _ => fallback,
    }
}

fn parse_hex(value: &str, fallback: u32) -> u32 {
    u32::from_str_radix(value.trim().trim_start_matches('#'), 16)
        .ok()
        .filter(|value| *value <= 0x00ff_ffff)
        .unwrap_or(fallback)
}

pub fn config_path() -> PathBuf {
    crate::storage::backend_file("moread-settings.ini")
}
