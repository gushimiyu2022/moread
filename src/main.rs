#![windows_subsystem = "windows"]

mod book;
mod config;
mod layout_cache;
mod notes;
mod positions;
mod report;
mod stats;
mod storage;

use book::{BookBlock, BookDocument, Chapter, InlineStyleSpan, LinkSpan, TextRole, load_book};
use config::AppConfig;
use notes::{Annotation, AnnotationSpan, Bookmark, NotesStore};
use positions::{PositionStore, ReadingPosition};
use stats::ReadingStats;
use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    ptr::null_mut,
    sync::OnceLock,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{
            COLORREF, ERROR_ALREADY_EXISTS, GetLastError, GlobalFree, HANDLE, HINSTANCE, HWND,
            LPARAM, LRESULT, POINT, RECT, WPARAM,
        },
        Graphics::{
            Direct2D::{
                Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_COLOR_F},
                D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
                D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE,
                D2D1_RENDER_TARGET_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                D2D1CreateFactory, ID2D1Bitmap, ID2D1Factory, ID2D1HwndRenderTarget,
                ID2D1SolidColorBrush,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_WEIGHT_NORMAL, DWRITE_HIT_TEST_METRICS,
                DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE,
                DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory,
                IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
            },
            Dwm::{
                DWMNCRP_DISABLED, DWMNCRP_USEWINDOWSTYLE, DWMWA_NCRENDERING_POLICY,
                DWMWA_TRANSITIONS_FORCEDISABLED, DwmFlush, DwmSetWindowAttribute,
            },
            Gdi::{
                BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, ClientToScreen, CreateFontW,
                DC_BRUSH, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CALCRECT, DT_CENTER, DT_VCENTER,
                DT_WORDBREAK, DrawTextW, EndPaint, FF_DONTCARE, FW_NORMAL, GetDC, GetDeviceCaps,
                GetMonitorInfoW, GetPixel, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect,
                LOGFONTW, LOGPIXELSY, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
                OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC, ScreenToClient, SelectObject,
                SetBkColor, SetBkMode, SetDCBrushColor, SetTextColor, TRANSPARENT, WHITE_BRUSH,
            },
            Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
                WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
            },
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            },
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            LibraryLoader::GetModuleHandleW,
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Threading::CreateMutexW,
        },
        UI::Controls::Dialogs::{
            CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CF_FORCEFONTEXIST, CF_INITTOLOGFONTSTRUCT,
            CF_LIMITSIZE, CF_SCREENFONTS, CHOOSECOLORW, CHOOSEFONTW, ChooseColorW, ChooseFontW,
            GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        },
        UI::Controls::{
            BST_CHECKED, CheckDlgButton, IsDlgButtonChecked, ShowScrollBar, WM_MOUSELEAVE,
        },
        UI::Input::KeyboardAndMouse::{
            GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT,
            TrackMouseEvent,
        },
        UI::Shell::{
            DefSubclassProc, ITaskbarList, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
            NOTIFYICONDATAW, RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
            TaskbarList,
        },
        UI::WindowsAndMessaging::{
            AppendMenuW, BS_AUTOCHECKBOX, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateMenu,
            CreatePopupMenu, CreateWindowExW, DefWindowProcW, DeleteMenu, DestroyMenu,
            DestroyWindow, DispatchMessageW, DrawMenuBar, ES_AUTOHSCROLL, ES_AUTOVSCROLL,
            ES_MULTILINE, ES_READONLY, ES_WANTRETURN, FindWindowW, GWL_EXSTYLE, GWL_STYLE,
            GetClientRect, GetCursorPos, GetDlgCtrlID, GetDlgItem, GetForegroundWindow,
            GetMenuItemCount, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect,
            GetWindowTextLengthW, GetWindowTextW, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION,
            HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, IDC_ARROW,
            IDC_CROSS, IDC_HAND, IDC_IBEAM, IDI_APPLICATION, IsIconic, IsWindowVisible, KillTimer,
            LB_ADDSTRING, LB_GETCOUNT, LB_GETCURSEL, LB_GETTOPINDEX, LB_RESETCONTENT, LB_SETCURSEL,
            LB_SETTOPINDEX, LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LWA_ALPHA,
            LoadCursorW, LoadIconW, MB_ICONERROR, MB_OK, MF_BYPOSITION, MF_GRAYED, MF_POPUP,
            MF_SEPARATOR, MF_STRING, MSG, MessageBoxW, PostMessageW, PostQuitMessage,
            RegisterClassW, SB_VERT, SC_MINIMIZE, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
            SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE,
            SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            SendMessageW, SetCursor, SetForegroundWindow, SetLayeredWindowAttributes, SetMenu,
            SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TPM_NONOTIFY,
            TPM_RECURSE, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
            WINDOW_EX_STYLE, WM_ACTIVATEAPP, WM_APP, WM_CANCELMODE, WM_CAPTURECHANGED, WM_CLOSE,
            WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_EXITSIZEMOVE, WM_KEYDOWN, WM_KILLFOCUS,
            WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
            WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCPAINT, WM_PAINT, WM_RBUTTONDOWN,
            WM_RBUTTONUP, WM_SETCURSOR, WM_SETFONT, WM_SIZE, WM_SYSCOMMAND, WM_SYSKEYDOWN,
            WM_TIMER, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_APPWINDOW, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPED, WS_OVERLAPPEDWINDOW,
            WS_POPUP, WS_SYSMENU, WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{BOOL, PCWSTR, PWSTR, Result, w},
};
use windows_numerics::Vector2;

const ESTIMATED_HEIGHT: f32 = 58.0;
const TOC_WIDTH: f32 = 276.0;
const TOC_ROW_HEIGHT: f32 = 30.0;
const PROGRESS_BAR_HEIGHT: f32 = 26.0;
const CMD_OPEN: usize = 100;
const CMD_EXIT: usize = 101;
const CMD_TOGGLE_TOC: usize = 200;
const CMD_SHOW_DIRECTORY: usize = 201;
const CMD_ADD_BOOKMARK: usize = 600;
const CMD_REPORT: usize = 301;
const CMD_ANNOTATION_MANAGER: usize = 302;
const CMD_TRAY_SHOW: usize = 901;
const CMD_TRAY_EXIT: usize = 902;
const CMD_TOC_BASE: usize = 10_000;
const CMD_TOC_LIMIT: usize = 60_000;
const CMD_BOOKMARK_BASE: usize = 60_000;
const CMD_BOOKMARK_LIMIT: usize = 65_000;
const WM_BOOK_READY: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_SINGLE_INSTANCE: u32 = WM_APP + 3;
const WM_LAYOUT_READY: u32 = WM_APP + 4;
const TRAY_ID: u32 = 1;

struct Paragraph {
    source: String,
    text: Vec<u16>,
    role: TextRole,
    styles: Vec<InlineStyleSpan>,
    links: Vec<LinkSpan>,
    layout: Option<IDWriteTextLayout>,
    height: f32,
    width: f32,
    image: Option<Vec<u8>>,
    bitmap: Option<ID2D1Bitmap>,
    blank: bool,
}

#[derive(Clone, Copy, Debug)]
struct TextSelection {
    anchor_paragraph: usize,
    anchor: usize,
    focus_paragraph: usize,
    focus: usize,
}

impl TextSelection {
    /// 选择起点（按段落优先排序），返回 (段落, 段内偏移)。
    fn start(self) -> (usize, usize) {
        if self.focus_paragraph < self.anchor_paragraph
            || (self.focus_paragraph == self.anchor_paragraph && self.focus < self.anchor)
        {
            (self.focus_paragraph, self.focus)
        } else {
            (self.anchor_paragraph, self.anchor)
        }
    }

    /// 选择终点（按段落优先排序）。
    fn end(self) -> (usize, usize) {
        if self.focus_paragraph < self.anchor_paragraph
            || (self.focus_paragraph == self.anchor_paragraph && self.focus < self.anchor)
        {
            (self.anchor_paragraph, self.anchor)
        } else {
            (self.focus_paragraph, self.focus)
        }
    }

    fn is_empty(self) -> bool {
        self.start() == self.end()
    }

    /// 选择在指定段落内的源码区间（不含首行缩进前缀）。
    /// 区间终点为 usize::MAX 表示一直延伸到该段末尾。
    fn range_in(self, paragraph: usize) -> Option<(usize, usize)> {
        let (start_paragraph, start) = self.start();
        let (end_paragraph, end) = self.end();
        if paragraph < start_paragraph || paragraph > end_paragraph {
            return None;
        }
        if start_paragraph == end_paragraph {
            return Some((start, end));
        }
        if paragraph == start_paragraph {
            return Some((start, usize::MAX));
        }
        if paragraph == end_paragraph {
            return Some((0, end));
        }
        Some((0, usize::MAX))
    }
}

/// 将（可能跨段的）选择展开为逐段落的源码区间；终点 usize::MAX 表示该段全部选中。
/// 起点与终点落在同一偏移（空选择）时不产生区间。
fn selection_spans(
    selection: TextSelection,
    paragraph_len: impl Fn(usize) -> usize,
) -> Vec<(usize, usize, usize)> {
    let (start_paragraph, start) = selection.start();
    let (end_paragraph, end) = selection.end();
    let mut spans = Vec::new();
    if start_paragraph == end_paragraph {
        if start != end {
            spans.push((start_paragraph, start, end));
        }
        return spans;
    }
    spans.push((start_paragraph, start, paragraph_len(start_paragraph)));
    for paragraph in start_paragraph + 1..end_paragraph {
        spans.push((paragraph, 0, paragraph_len(paragraph)));
    }
    if end > 0 {
        spans.push((end_paragraph, 0, end));
    }
    spans
}

struct ReaderState {
    d2d_factory: ID2D1Factory,
    dwrite_factory: IDWriteFactory,
    wic_factory: IWICImagingFactory,
    text_format: IDWriteTextFormat,
    toc_format: IDWriteTextFormat,
    progress_format: IDWriteTextFormat,
    target: Option<ID2D1HwndRenderTarget>,
    brush: Option<ID2D1SolidColorBrush>,
    toc_brush: Option<ID2D1SolidColorBrush>,
    selection_brush: Option<ID2D1SolidColorBrush>,
    annotation_brush: Option<ID2D1SolidColorBrush>,
    link_brush: Option<ID2D1SolidColorBrush>,
    paragraphs: Vec<Paragraph>,
    offsets: Vec<f32>,
    offsets_dirty: bool,
    text_prefix_chars: Vec<usize>,
    total_text_chars: usize,
    title: String,
    path: Option<PathBuf>,
    chapters: Vec<Chapter>,
    link_targets: HashMap<String, usize>,
    toc_layouts: Vec<Option<IDWriteTextLayout>>,
    show_toc: bool,
    toc_scroll: usize,
    scroll_y: f32,
    layout_anchor: Option<(usize, f32)>,
    pending_chapter_paragraph: Option<usize>,
    layout_cache_key: Option<String>,
    viewport_height: f32,
    config: AppConfig,
    menu: Option<windows::Win32::UI::WindowsAndMessaging::HMENU>,
    toc_menu: Option<windows::Win32::UI::WindowsAndMessaging::HMENU>,
    bookmark_menu: Option<windows::Win32::UI::WindowsAndMessaging::HMENU>,
    notes: NotesStore,
    positions: PositionStore,
    book_identity: Option<String>,
    annotation_mode: bool,
    selection: Option<TextSelection>,
    selecting: bool,
    hover_annotation: Option<usize>,
    hover_footnote: Option<(usize, usize)>,
    footnote_return: Option<(usize, f32)>,
    tooltip: Option<HWND>,
    toc_popup: Option<HWND>,
    stats: ReadingStats,
    last_reading_activity: Option<Instant>,
    mouse_left_down: bool,
    mouse_right_down: bool,
    mouse_chord_triggered: bool,
    search_query: String,
    search_paragraph: usize,
    search_offset: usize,
    fullscreen: bool,
    fullscreen_rect: RECT,
    fullscreen_was_frameless: bool,
}

thread_local! {
    static STATE: RefCell<Option<ReaderState>> = const { RefCell::new(None) };
    static SETTINGS_CONTEXT: RefCell<Option<SettingsContext>> = const { RefCell::new(None) };
    static PICKER_CONTEXT: RefCell<Option<PickerContext>> = const { RefCell::new(None) };
    static ANNOTATION_CONTEXT: RefCell<Option<AnnotationDialogContext>> = const { RefCell::new(None) };
    static INPUT_CONTEXT: RefCell<Option<InputDialogContext>> = const { RefCell::new(None) };
    static STATS_CONTEXT: RefCell<Option<String>> = const { RefCell::new(None) };
    static FOOTNOTE_CONTEXT: RefCell<Option<FootnoteContext>> = const { RefCell::new(None) };
    static ANNOTATION_MANAGER_CONTEXT: RefCell<Option<AnnotationManagerContext>> = const { RefCell::new(None) };
}

struct SettingsContext {
    main: HWND,
    window: HWND,
    kind: usize,
    preview_text_color: u32,
    preview_bg_color: u32,
    preview_font_weight: i32,
    preview_font_italic: bool,
}

struct PickerContext {
    settings: HWND,
    edit_id: i32,
    cursor: windows::Win32::UI::WindowsAndMessaging::HCURSOR,
}

struct AnnotationDialogContext {
    main: HWND,
    selection: TextSelection,
    edit_index: Option<usize>,
}

#[derive(Clone, Copy)]
enum InputDialogKind {
    Search,
    Progress,
}

struct InputDialogContext {
    main: HWND,
    kind: InputDialogKind,
}

fn make_paragraphs(
    values: impl IntoIterator<Item = BookBlock>,
    first_line_indent: bool,
) -> Vec<Paragraph> {
    values
        .into_iter()
        .map(|block| match block {
            BookBlock::Text {
                value: text,
                role,
                styles,
                links,
            } => {
                let source = text.clone();
                let blank = source.is_empty();
                let display =
                    if first_line_indent && role == TextRole::Normal && !probable_heading(&text) {
                        format!("　　{text}")
                    } else {
                        text
                    };
                Paragraph {
                    source,
                    text: display.encode_utf16().collect(),
                    role,
                    styles,
                    links,
                    layout: None,
                    height: ESTIMATED_HEIGHT,
                    width: 0.0,
                    image: None,
                    bitmap: None,
                    blank,
                }
            }
            BookBlock::Image { bytes, alt } => Paragraph {
                source: alt.clone(),
                text: alt.encode_utf16().collect(),
                role: TextRole::Normal,
                styles: Vec::new(),
                links: Vec::new(),
                layout: None,
                height: 320.0,
                width: 0.0,
                image: Some(bytes),
                bitmap: None,
                blank: false,
            },
        })
        .collect()
}

fn probable_heading(value: &str) -> bool {
    let value = value.trim();
    let length = value.chars().count();
    length <= 40
        && (value.starts_with('第')
            || matches!(
                value,
                "序" | "序言" | "前言" | "引言" | "楔子" | "后记" | "尾声" | "附录"
            ))
}

fn rebuild_offsets(state: &mut ReaderState) {
    state.offsets.clear();
    state.offsets.reserve(state.paragraphs.len() + 1);
    state.offsets.push(0.0);
    let mut total = 0.0;
    for paragraph in &state.paragraphs {
        total += paragraph.height;
        state.offsets.push(total);
    }
    state.offsets_dirty = false;
}

struct AnnotationManagerContext {
    main: HWND,
    indices: Vec<usize>,
}

struct FootnoteContext {
    text: String,
}

fn align_to_chapter_paragraph(state: &mut ReaderState, paragraph: usize) {
    if state.offsets_dirty {
        rebuild_offsets(state);
    }
    let paragraph = paragraph.min(state.paragraphs.len().saturating_sub(1));
    state.scroll_y = state.offsets.get(paragraph).copied().unwrap_or(0.0);
    state.pending_chapter_paragraph = Some(paragraph);
    state.layout_anchor = None;
    mark_reading_activity(state);
}

fn rebuild_text_counts(state: &mut ReaderState) {
    state.text_prefix_chars.clear();
    state.text_prefix_chars.reserve(state.paragraphs.len() + 1);
    state.text_prefix_chars.push(0);
    let mut total = 0usize;
    for paragraph in &state.paragraphs {
        if paragraph.image.is_none() {
            total += paragraph
                .source
                .chars()
                .filter(|character| !character.is_whitespace())
                .count();
        }
        state.text_prefix_chars.push(total);
    }
    state.total_text_chars = total;
}

fn reading_progress(state: &ReaderState) -> (usize, usize, f32) {
    let total = state.total_text_chars;
    if total == 0 || state.paragraphs.is_empty() {
        return (0, total, 0.0);
    }
    let reading_y = (state.scroll_y + state.viewport_height - state.config.margin_top).max(0.0);
    let index = state
        .offsets
        .partition_point(|offset| *offset <= reading_y)
        .saturating_sub(1)
        .min(state.paragraphs.len() - 1);
    let start = state.text_prefix_chars.get(index).copied().unwrap_or(0);
    let end = state
        .text_prefix_chars
        .get(index + 1)
        .copied()
        .unwrap_or(start);
    let height = state.paragraphs[index].height.max(1.0);
    let local = (reading_y - state.offsets.get(index).copied().unwrap_or(0.0)).clamp(0.0, height);
    let within = ((end - start) as f32 * local / height).round() as usize;
    let read = (start + within).min(total);
    (read, total, read as f32 * 100.0 / total as f32)
}

fn current_chapter_index(state: &ReaderState) -> Option<usize> {
    if state.chapters.is_empty() || state.offsets.is_empty() {
        return None;
    }
    let paragraph = state
        .offsets
        .partition_point(|offset| *offset <= state.scroll_y + 1.0)
        .saturating_sub(1)
        .min(state.paragraphs.len().saturating_sub(1));
    state
        .chapters
        .iter()
        .enumerate()
        .rev()
        .find(|(_, chapter)| chapter.paragraph <= paragraph)
        .map(|(index, _)| index)
}

fn capture_layout_anchor(state: &mut ReaderState) -> Option<(usize, f32)> {
    if state.paragraphs.is_empty() {
        return None;
    }
    if state.offsets_dirty {
        rebuild_offsets(state);
    }
    let paragraph = state
        .offsets
        .partition_point(|offset| *offset <= state.scroll_y)
        .saturating_sub(1)
        .min(state.paragraphs.len().saturating_sub(1));
    let base = state.offsets.get(paragraph).copied().unwrap_or(0.0);
    let height = state
        .paragraphs
        .get(paragraph)
        .map(|item| item.height)
        .unwrap_or(1.0)
        .max(1.0);
    Some((
        paragraph,
        ((state.scroll_y - base) / height).clamp(0.0, 1.0),
    ))
}

fn restore_layout_anchor(state: &mut ReaderState, anchor: (usize, f32)) {
    if state.offsets_dirty {
        rebuild_offsets(state);
    }
    let paragraph = anchor.0.min(state.paragraphs.len().saturating_sub(1));
    let base = state.offsets.get(paragraph).copied().unwrap_or(0.0);
    let height = state
        .paragraphs
        .get(paragraph)
        .map(|item| item.height)
        .unwrap_or(1.0)
        .max(1.0);
    let total = state.offsets.last().copied().unwrap_or(0.0)
        + state.config.margin_top
        + state.config.margin_bottom;
    state.scroll_y =
        (base + height * anchor.1).clamp(0.0, (total - state.viewport_height).max(0.0));
}

unsafe fn create_text_format(
    factory: &IDWriteFactory,
    config: &AppConfig,
) -> Result<IDWriteTextFormat> {
    let font_face = wide_null(&config.font_face);
    let format = unsafe {
        factory.CreateTextFormat(
            PCWSTR(font_face.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT(config.font_weight),
            if config.font_italic {
                DWRITE_FONT_STYLE_ITALIC
            } else {
                DWRITE_FONT_STYLE_NORMAL
            },
            DWRITE_FONT_STRETCH_NORMAL,
            config.font_size,
            w!("zh-CN"),
        )?
    };
    unsafe {
        format.SetWordWrapping(if config.word_wrap {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        })?;
        let line_height = (config.font_size * 1.28 + config.line_gap).max(config.font_size);
        format.SetLineSpacing(
            DWRITE_LINE_SPACING_METHOD_UNIFORM,
            line_height,
            config.font_size,
        )?;
    }
    Ok(format)
}

unsafe fn create_toc_format(
    factory: &IDWriteFactory,
    config: &AppConfig,
) -> Result<IDWriteTextFormat> {
    let font_face = wide_null(&config.font_face);
    let format = unsafe {
        factory.CreateTextFormat(
            PCWSTR(font_face.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT(config.font_weight),
            if config.font_italic {
                DWRITE_FONT_STYLE_ITALIC
            } else {
                DWRITE_FONT_STYLE_NORMAL
            },
            DWRITE_FONT_STRETCH_NORMAL,
            config.font_size.clamp(14.0, 22.0),
            w!("zh-CN"),
        )?
    };
    unsafe {
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
    }
    Ok(format)
}

unsafe fn apply_display_config(state: &mut ReaderState) -> Result<()> {
    state.text_format = unsafe { create_text_format(&state.dwrite_factory, &state.config)? };
    state.toc_format = unsafe { create_toc_format(&state.dwrite_factory, &state.config)? };
    state.toc_layouts.fill(None);
    for paragraph in &mut state.paragraphs {
        if paragraph.image.is_some() {
            paragraph.layout = None;
            paragraph.height = 320.0;
            paragraph.width = 0.0;
            continue;
        }
        if paragraph.blank && state.config.compress_blank_lines {
            paragraph.layout = None;
            paragraph.height = 0.0;
            paragraph.width = 0.0;
            continue;
        }
        let display = if state.config.first_line_indent
            && paragraph.role == TextRole::Normal
            && !probable_heading(&paragraph.source)
        {
            format!("　　{}", paragraph.source)
        } else {
            paragraph.source.clone()
        };
        paragraph.text = display.encode_utf16().collect();
        paragraph.layout = None;
        paragraph.height = ESTIMATED_HEIGHT;
        paragraph.width = 0.0;
    }
    state.target = None;
    state.brush = None;
    state.toc_brush = None;
    state.selection_brush = None;
    state.annotation_brush = None;
    state.offsets_dirty = true;
    rebuild_offsets(state);
    Ok(())
}

unsafe fn initialize_state(config: AppConfig) -> Result<ReaderState> {
    let d2d_factory: ID2D1Factory =
        unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
    let dwrite_factory: IDWriteFactory =
        unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
    let wic_factory: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
    let text_format = unsafe { create_text_format(&dwrite_factory, &config)? };
    let toc_format = unsafe { create_toc_format(&dwrite_factory, &config)? };
    let progress_format = unsafe {
        let format = dwrite_factory.CreateTextFormat(
            w!("宋体"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            13.0,
            w!("zh-CN"),
        )?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
        format
    };
    let mut state = ReaderState {
        d2d_factory,
        dwrite_factory,
        wic_factory,
        text_format,
        toc_format,
        progress_format,
        target: None,
        brush: None,
        toc_brush: None,
        selection_brush: None,
        annotation_brush: None,
        link_brush: None,
        paragraphs: make_paragraphs(
            [BookBlock::Text {
                value: "欢迎使用摸读。请从“文件”菜单打开 EPUB 或 TXT。".to_owned(),
                role: TextRole::Normal,
                styles: Vec::new(),
                links: Vec::new(),
            }],
            config.first_line_indent,
        ),
        offsets: Vec::new(),
        offsets_dirty: true,
        text_prefix_chars: Vec::new(),
        total_text_chars: 0,
        title: "欢迎使用摸读".into(),
        path: None,
        chapters: Vec::new(),
        link_targets: HashMap::new(),
        toc_layouts: Vec::new(),
        show_toc: config.show_toc,
        toc_scroll: 0,
        scroll_y: 0.0,
        layout_anchor: None,
        pending_chapter_paragraph: None,
        layout_cache_key: None,
        viewport_height: 1.0,
        config,
        menu: None,
        toc_menu: None,
        bookmark_menu: None,
        notes: NotesStore::load(),
        positions: PositionStore::load(),
        book_identity: None,
        annotation_mode: false,
        selection: None,
        selecting: false,
        hover_annotation: None,
        hover_footnote: None,
        footnote_return: None,
        tooltip: None,
        toc_popup: None,
        stats: ReadingStats::load(),
        last_reading_activity: None,
        mouse_left_down: false,
        mouse_right_down: false,
        mouse_chord_triggered: false,
        search_query: String::new(),
        search_paragraph: 0,
        search_offset: 0,
        fullscreen: false,
        fullscreen_rect: RECT::default(),
        fullscreen_was_frameless: false,
    };
    rebuild_offsets(&mut state);
    rebuild_text_counts(&mut state);
    Ok(state)
}

fn set_document(state: &mut ReaderState, document: BookDocument) {
    let restoring = state.config.book_path.as_ref() == Some(&document.path);
    let restore_index = if restoring {
        state.config.block_index
    } else {
        0
    };
    let restore_offset = if restoring {
        state.config.block_offset.max(0.0)
    } else {
        0.0
    };
    let identity = positions::file_identity(&document.path);
    let saved_position = state.positions.find(&document.path, &identity).cloned();
    state.title = document.title;
    state.path = Some(document.path.clone());
    state.book_identity = Some(identity);
    state.config.book_path = Some(document.path);
    state.chapters = document.chapters;
    state.link_targets = document.link_targets;
    state.footnote_return = None;
    state.toc_layouts = vec![None; state.chapters.len()];
    state.toc_scroll = 0;
    state.search_query.clear();
    state.search_paragraph = 0;
    state.search_offset = 0;
    state.paragraphs = make_paragraphs(document.paragraphs, state.config.first_line_indent);
    rebuild_text_counts(state);
    state.scroll_y = 0.0;
    state.pending_chapter_paragraph = None;
    state.offsets_dirty = true;
    rebuild_offsets(state);
    if let Some(position) = saved_position {
        let (index, utf16_offset, fraction) = locate_saved_position(state, &position);
        let source_len = state
            .paragraphs
            .get(index)
            .map(|item| item.source.encode_utf16().count())
            .unwrap_or(0);
        let ratio = if source_len > 0 {
            utf16_offset.min(source_len) as f32 / source_len as f32
        } else {
            fraction
        };
        state.scroll_y = state.offsets.get(index).copied().unwrap_or(0.0)
            + state
                .paragraphs
                .get(index)
                .map(|item| item.height * ratio)
                .unwrap_or(0.0);
    } else {
        let index = restore_index.min(state.paragraphs.len().saturating_sub(1));
        state.scroll_y = state.offsets.get(index).copied().unwrap_or(0.0) + restore_offset;
    }
    mark_reading_activity(state);
}

fn context_anchor(source: &str, utf16_offset: usize) -> (String, usize) {
    let chars: Vec<char> = source.chars().collect();
    let mut accumulated = 0usize;
    let mut center = chars.len();
    for (index, character) in chars.iter().enumerate() {
        if accumulated >= utf16_offset {
            center = index;
            break;
        }
        accumulated += character.len_utf16();
    }
    let start = center.saturating_sub(28);
    let end = (center + 29).min(chars.len());
    let context: String = chars[start..end].iter().collect();
    let lead = chars[start..center]
        .iter()
        .map(|character| character.len_utf16())
        .sum();
    (context, lead)
}

fn locate_saved_position(state: &ReaderState, position: &ReadingPosition) -> (usize, usize, f32) {
    let direct = position
        .paragraph
        .min(state.paragraphs.len().saturating_sub(1));
    if position.context.is_empty()
        || state
            .paragraphs
            .get(direct)
            .is_some_and(|item| item.source.contains(&position.context))
    {
        return (
            direct,
            position.utf16_offset,
            position.fraction.clamp(0.0, 1.0),
        );
    }
    for (paragraph, item) in state.paragraphs.iter().enumerate() {
        if let Some(byte) = item.source.find(&position.context) {
            let prefix = item.source[..byte].encode_utf16().count();
            return (
                paragraph,
                prefix + position.context_lead_utf16,
                position.fraction.clamp(0.0, 1.0),
            );
        }
    }
    (
        direct,
        position.utf16_offset,
        position.fraction.clamp(0.0, 1.0),
    )
}

fn record_current_position(state: &mut ReaderState) {
    let (Some(path), Some(identity)) = (state.path.clone(), state.book_identity.clone()) else {
        return;
    };
    if state.paragraphs.is_empty() {
        return;
    }
    if state.offsets_dirty {
        rebuild_offsets(state);
    }
    let paragraph = state
        .offsets
        .partition_point(|offset| *offset <= state.scroll_y)
        .saturating_sub(1)
        .min(state.paragraphs.len() - 1);
    let base = state.offsets.get(paragraph).copied().unwrap_or(0.0);
    let height = state.paragraphs[paragraph].height.max(1.0);
    let fraction = ((state.scroll_y - base) / height).clamp(0.0, 1.0);
    let source_len = state.paragraphs[paragraph].source.encode_utf16().count();
    let utf16_offset = ((source_len as f32) * fraction).round() as usize;
    let (context, context_lead_utf16) =
        context_anchor(&state.paragraphs[paragraph].source, utf16_offset);
    state.positions.record(ReadingPosition {
        path: path.to_string_lossy().into_owned(),
        identity,
        paragraph,
        utf16_offset,
        fraction,
        context,
        context_lead_utf16,
        updated_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_secs())
            .unwrap_or(0),
    });
}

struct LayoutWorkerResult {
    key: String,
    heights: Vec<f32>,
}

unsafe fn begin_background_layout(hwnd: HWND) {
    let mut rect = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut rect) }.is_err() {
        return;
    }
    let width = (rect.right - rect.left).max(1) as f32;
    let raw = hwnd.0 as usize;
    let work = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let state = binding.as_mut()?;
        let path = state.path.clone()?;
        let content_left = if state.show_toc {
            TOC_WIDTH + state.config.margin_left
        } else {
            state.config.margin_left
        };
        let content_width = (width - content_left.round() - state.config.margin_right.round())
            .floor()
            .max(80.0);
        let signature = format!(
            "v3|{}|{:.2}|{}|{}|{:.2}|{:.2}|{}|{}|{:.1}|{}",
            state.config.font_face,
            state.config.font_size,
            state.config.font_weight,
            state.config.font_italic,
            state.config.line_gap,
            state.config.paragraph_gap,
            state.config.first_line_indent,
            state.config.word_wrap,
            content_width,
            state.config.compress_blank_lines
        );
        let key = layout_cache::key(&path, &signature);
        state.layout_cache_key = Some(key.clone());
        if let Some(heights) = layout_cache::load(&key, state.paragraphs.len()) {
            let anchor = capture_layout_anchor(state);
            for (paragraph, height) in state.paragraphs.iter_mut().zip(heights) {
                paragraph.height = height;
            }
            state.offsets_dirty = true;
            rebuild_offsets(state);
            if let Some(anchor) = anchor {
                restore_layout_anchor(state, anchor);
            }
            return None;
        }
        let paragraphs = state
            .paragraphs
            .iter()
            .map(|item| {
                (
                    item.text.clone(),
                    item.role,
                    item.image.is_some(),
                    item.blank,
                )
            })
            .collect::<Vec<_>>();
        Some((key, paragraphs, state.config.clone(), content_width))
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
    let Some((key, paragraphs, config, content_width)) = work else {
        return;
    };
    thread::spawn(move || {
        let Ok(factory) =
            (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) })
        else {
            return;
        };
        let Ok(format) = (unsafe { create_text_format(&factory, &config) }) else {
            return;
        };
        let mut heights = Vec::with_capacity(paragraphs.len());
        for (text, role, image, blank) in paragraphs {
            if image {
                heights.push(320.0);
                continue;
            }
            if blank && config.compress_blank_lines {
                heights.push(0.0);
                continue;
            }
            let (_, paragraph_width) = drama_geometry(role, 0.0, content_width);
            let height =
                unsafe { factory.CreateTextLayout(&text, &format, paragraph_width, 4096.0) }
                    .and_then(|layout| {
                        let mut metrics = DWRITE_TEXT_METRICS::default();
                        unsafe { layout.GetMetrics(&mut metrics) }.map(|_| metrics.height)
                    })
                    .unwrap_or(config.font_size);
            let role_gap = match role {
                TextRole::ActTitle => config.font_size * 0.9,
                TextRole::SceneTitle | TextRole::CastHeading => config.font_size * 0.55,
                TextRole::StageDirection => config.font_size * 0.25,
                _ => 0.0,
            };
            heights.push(height.max(config.font_size) + config.paragraph_gap + role_gap);
        }
        let result = Box::new(LayoutWorkerResult { key, heights });
        let pointer = Box::into_raw(result);
        if unsafe {
            PostMessageW(
                Some(HWND(raw as *mut core::ffi::c_void)),
                WM_LAYOUT_READY,
                WPARAM(0),
                LPARAM(pointer as isize),
            )
        }
        .is_err()
        {
            unsafe {
                drop(Box::from_raw(pointer));
            }
        }
    });
}

unsafe fn set_frameless(hwnd: HWND, enabled: bool, preserve_client: bool) {
    let was_frameless = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| state.config.frameless)
            .unwrap_or(!enabled)
    });
    let mut old_client = RECT::default();
    let mut old_origin = POINT::default();
    let have_old_client = preserve_client
        && unsafe { GetClientRect(hwnd, &mut old_client) }.is_ok()
        && unsafe { ClientToScreen(hwnd, &mut old_origin) }.as_bool();
    let menu = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return None;
        };
        state.config.frameless = enabled;
        let _ = state.config.save();
        state.menu
    });
    let mut style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    if enabled {
        // Remove the complete native non-client frame. Keeping only WS_CAPTION off
        // leaves the thin resize frame visible along the top on Windows 10/11.
        style &= !WS_OVERLAPPEDWINDOW.0;
        style |= WS_POPUP.0;
        unsafe {
            let _ = SetMenu(hwnd, None);
        }
    } else {
        style &= !WS_POPUP.0;
        style |= WS_OVERLAPPEDWINDOW.0;
        unsafe {
            let _ = SetMenu(hwnd, menu);
        }
    }
    unsafe {
        let policy = if enabled {
            DWMNCRP_DISABLED
        } else {
            DWMNCRP_USEWINDOWSTYLE
        };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &policy as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&policy) as u32,
        );
        SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_NOTOPMOST),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        if !enabled {
            let _ = DrawMenuBar(hwnd);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
            );
        }
        if have_old_client {
            let mut new_client = RECT::default();
            let mut new_origin = POINT::default();
            let mut window = RECT::default();
            if GetClientRect(hwnd, &mut new_client).is_ok()
                && ClientToScreen(hwnd, &mut new_origin).as_bool()
                && GetWindowRect(hwnd, &mut window).is_ok()
            {
                let old_width = old_client.right - old_client.left;
                let old_height = old_client.bottom
                    - old_client.top
                    - if was_frameless {
                        0
                    } else {
                        PROGRESS_BAR_HEIGHT as i32
                    };
                let new_width = new_client.right - new_client.left;
                let new_height = new_client.bottom - new_client.top;
                let desired_new_height = old_height
                    + if enabled {
                        0
                    } else {
                        PROGRESS_BAR_HEIGHT as i32
                    };
                let width = (window.right - window.left + old_width - new_width).max(200);
                let height =
                    (window.bottom - window.top + desired_new_height - new_height).max(120);
                let x = window.left + old_origin.x - new_origin.x;
                let y = window.top + old_origin.y - new_origin.y;
                let _ = SetWindowPos(hwnd, None, x, y, width, height, SWP_NOZORDER);
            }
        }
    }
    let title = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| state.title.clone())
            .unwrap_or_default()
    });
    unsafe {
        update_title(hwnd, &title);
    }
    if preserve_client {
        unsafe {
            persist_state(hwnd);
        }
    }
}

unsafe fn apply_taskbar_visibility(hwnd: HWND, hidden: bool) {
    // Keep the main window a normal app window. WS_EX_TOOLWINDOW changes its
    // activation/minimize semantics and can make it follow unrelated shell
    // window changes. ITaskbarList controls only the taskbar button.
    let mut style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    style &= !WS_EX_TOOLWINDOW.0;
    style |= WS_EX_APPWINDOW.0;
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style as isize);
        // Taskbar visibility and border visibility never imply always-on-top.
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_NOTOPMOST),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        if let Ok(taskbar) =
            CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
        {
            if taskbar.HrInit().is_ok() {
                if hidden {
                    let _ = taskbar.DeleteTab(hwnd);
                } else {
                    let _ = taskbar.AddTab(hwnd);
                }
            }
        }
    }
}

unsafe fn toggle_frameless(hwnd: HWND) {
    let enabled = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| !state.config.frameless)
            .unwrap_or(false)
    });
    unsafe {
        set_frameless(hwnd, enabled, true);
    }
}

unsafe fn toggle_fullscreen(hwnd: HWND) {
    let entering = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| !state.fullscreen)
            .unwrap_or(false)
    });
    if entering {
        let mut window_rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut window_rect) }.is_err() {
            return;
        }
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return;
        }
        let was_frameless = STATE.with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|state| state.config.frameless)
                .unwrap_or(false)
        });
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                state.fullscreen = true;
                state.fullscreen_rect = window_rect;
                state.fullscreen_was_frameless = was_frameless;
            }
        });
        if !was_frameless {
            unsafe {
                set_frameless(hwnd, true, false);
            }
        }
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                info.rcMonitor.left,
                info.rcMonitor.top,
                info.rcMonitor.right - info.rcMonitor.left,
                info.rcMonitor.bottom - info.rcMonitor.top,
                SWP_NOZORDER,
            );
        }
    } else {
        let (rect, was_frameless) = STATE.with(|slot| {
            let mut binding = slot.borrow_mut();
            let Some(state) = binding.as_mut() else {
                return (RECT::default(), false);
            };
            state.fullscreen = false;
            (state.fullscreen_rect, state.fullscreen_was_frameless)
        });
        if !was_frameless {
            unsafe {
                set_frameless(hwnd, false, false);
            }
        }
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                rect.left,
                rect.top,
                (rect.right - rect.left).max(200),
                (rect.bottom - rect.top).max(120),
                SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

unsafe fn toggle_toc(hwnd: HWND) {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.show_toc = !state.show_toc;
            state.config.show_toc = state.show_toc;
            let _ = state.config.save();
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, true);
        begin_background_layout(hwnd);
    }
}

unsafe fn persist_state(hwnd: HWND) {
    let mut rect = RECT::default();
    let has_rect = unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok();
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.config.book_path = state.path.clone();
            state.config.scroll_y = state.scroll_y;
            if state.offsets_dirty {
                rebuild_offsets(state);
            }
            let index = state
                .offsets
                .partition_point(|offset| *offset <= state.scroll_y)
                .saturating_sub(1)
                .min(state.paragraphs.len().saturating_sub(1));
            state.config.block_index = index;
            state.config.block_offset =
                state.scroll_y - state.offsets.get(index).copied().unwrap_or(0.0);
            record_current_position(state);
            state.config.show_toc = state.show_toc;
            if has_rect {
                state.config.window_x = rect.left;
                state.config.window_y = rect.top;
                state.config.window_width = (rect.right - rect.left).max(200);
                state.config.window_height = (rect.bottom - rect.top).max(120);
            }
            state.stats.save();
            let _ = state.config.save();
        }
    });
}

fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn add_tray_icon(hwnd: HWND) -> Result<()> {
    let module = unsafe { GetModuleHandleW(None)? };
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: unsafe {
            LoadIconW(Some(HINSTANCE(module.0)), PCWSTR(102usize as *const u16))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))?
        },
        ..Default::default()
    };
    let tip: Vec<u16> = "摸读 moread"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let count = tip.len().min(data.szTip.len());
    data.szTip[..count].copy_from_slice(&tip[..count]);
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &data).ok()?;
    }
    Ok(())
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

unsafe fn restore_from_tray(hwnd: HWND) {
    let frameless = STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.mouse_left_down = false;
            state.mouse_right_down = false;
            state.mouse_chord_triggered = false;
            mark_reading_activity(state);
            state.config.frameless
        } else {
            false
        }
    });
    unsafe {
        // instant_hide disables DWM transitions to avoid the closing animation.
        // Restore the normal compositor state before showing the window again.
        let enable_transitions: i32 = 0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &enable_transitions as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&enable_transitions) as u32,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        if frameless {
            set_frameless(hwnd, true, false);
        } else {
            // A hidden framed window can retain a stale client/non-client seam
            // until the next mouse activation. Rebuild both regions now so the
            // reader never briefly looks like a bordered child window.
            let policy = DWMNCRP_USEWINDOWSTYLE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY,
                &policy as *const _ as *const core::ffi::c_void,
                std::mem::size_of_val(&policy) as u32,
            );
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            let _ = DrawMenuBar(hwnd);
            resize(hwnd);
            let _ = InvalidateRect(Some(hwnd), None, true);
            let _ = DwmFlush();
        }
    }
}

unsafe fn instant_hide(hwnd: HWND) {
    unsafe {
        dismiss_annotation_tooltip();
    }
    let disable_transitions: i32 = 1;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &disable_transitions as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&disable_transitions) as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
    }
}

unsafe fn exit_application(hwnd: HWND) {
    unsafe {
        let fullscreen = STATE.with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|state| state.fullscreen)
                .unwrap_or(false)
        });
        if fullscreen {
            toggle_fullscreen(hwnd);
        }
        persist_state(hwnd);
        let _ = KillTimer(Some(hwnd), 1);
        remove_tray_icon(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };
    unsafe {
        let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_SHOW, w!("显示摸读"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
        let _ = AppendMenuW(menu, MF_STRING, CMD_TRAY_EXIT, w!("退出"));
        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
        .0 as usize;
        let _ = DestroyMenu(menu);
        match command {
            CMD_TRAY_SHOW => restore_from_tray(hwnd),
            CMD_TRAY_EXIT => exit_application(hwnd),
            _ => {}
        }
    }
}

unsafe fn frameless_hit_test(hwnd: HWND, lparam: LPARAM) -> Option<LRESULT> {
    let enabled = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| state.config.frameless)
            .unwrap_or(false)
    });
    if !enabled {
        return None;
    }

    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return Some(LRESULT(HTCLIENT as isize));
    }
    let x = (lparam.0 & 0xffff) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
    let edge = 8;
    let left = x < rect.left + edge;
    let right = x >= rect.right - edge;
    let top = y < rect.top + edge;
    let bottom = y >= rect.bottom - edge;
    let hit = match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ if y < rect.top + 30 => HTCAPTION,
        _ => HTCLIENT,
    };
    Some(LRESULT(hit as isize))
}

unsafe fn update_title(hwnd: HWND, title: &str) {
    let (frameless, annotation_mode) = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| (state.config.frameless, state.annotation_mode))
            .unwrap_or((false, false))
    });
    let value = if frameless {
        wide_null("")
    } else {
        wide_null(&format!(
            "摸读 moread{}  |  {title}",
            if annotation_mode {
                " [批注模式]"
            } else {
                ""
            }
        ))
    };
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(value.as_ptr()));
    }
}

fn begin_load(hwnd: HWND, path: PathBuf) {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            record_current_position(state);
        }
    });
    unsafe { update_title(hwnd, "正在载入…") };
    let raw_hwnd = hwnd.0 as usize;
    thread::spawn(move || {
        let result = Box::new(load_book(&path));
        let pointer = Box::into_raw(result) as isize;
        let target = HWND(raw_hwnd as *mut _);
        if unsafe { PostMessageW(Some(target), WM_BOOK_READY, WPARAM(0), LPARAM(pointer)) }.is_err()
        {
            unsafe {
                drop(Box::from_raw(
                    pointer as *mut std::result::Result<BookDocument, String>,
                ));
            }
        }
    });
}

unsafe fn choose_book(hwnd: HWND) -> Option<PathBuf> {
    let mut file = vec![0u16; 32768];
    let filter: Vec<u16> = "EPUB / TXT\0*.epub;*.txt\0EPUB\0*.epub\0TXT\0*.txt\0\0"
        .encode_utf16()
        .collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let length = file
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..length])))
}

unsafe fn create_main_menu() -> Result<(
    windows::Win32::UI::WindowsAndMessaging::HMENU,
    windows::Win32::UI::WindowsAndMessaging::HMENU,
    windows::Win32::UI::WindowsAndMessaging::HMENU,
)> {
    let root = unsafe { CreateMenu()? };
    let file = unsafe { CreatePopupMenu()? };
    let toc = unsafe { CreatePopupMenu()? };
    let bookmarks = unsafe { CreatePopupMenu()? };
    let annotations = unsafe { CreatePopupMenu()? };
    let statistics = unsafe { CreatePopupMenu()? };
    let settings = unsafe { CreatePopupMenu()? };
    let help = unsafe { CreatePopupMenu()? };
    unsafe {
        AppendMenuW(file, MF_STRING, CMD_OPEN, w!("打开 EPUB/TXT…"))?;
        AppendMenuW(file, MF_STRING, CMD_EXIT, w!("关闭窗口"))?;
        AppendMenuW(root, MF_POPUP, file.0 as usize, w!("文件"))?;
        AppendMenuW(toc, MF_STRING, CMD_TOGGLE_TOC, w!("折叠/展开侧边目录"))?;
        AppendMenuW(toc, MF_SEPARATOR, 0, w!(""))?;
        AppendMenuW(toc, MF_STRING | MF_GRAYED, 0, w!("尚未打开书籍"))?;
        AppendMenuW(root, MF_STRING, CMD_SHOW_DIRECTORY, w!("目录"))?;
        AppendMenuW(bookmarks, MF_STRING, CMD_ADD_BOOKMARK, w!("添加书签"))?;
        AppendMenuW(bookmarks, MF_SEPARATOR, 0, w!(""))?;
        AppendMenuW(bookmarks, MF_STRING | MF_GRAYED, 0, w!("本书暂无书签"))?;
        AppendMenuW(root, MF_POPUP, bookmarks.0 as usize, w!("书签"))?;
        AppendMenuW(
            annotations,
            MF_STRING,
            CMD_ANNOTATION_MANAGER,
            w!("批注管理…"),
        )?;
        AppendMenuW(root, MF_POPUP, annotations.0 as usize, w!("批注"))?;
        AppendMenuW(statistics, MF_STRING, 300, w!("阅读统计"))?;
        AppendMenuW(statistics, MF_STRING, CMD_REPORT, w!("阅读报告"))?;
        AppendMenuW(root, MF_POPUP, statistics.0 as usize, w!("统计"))?;
        AppendMenuW(settings, MF_STRING, 401, w!("文本设置…"))?;
        AppendMenuW(settings, MF_STRING, 402, w!("基本设置…"))?;
        AppendMenuW(settings, MF_STRING, 403, w!("按键设置…"))?;
        AppendMenuW(root, MF_POPUP, settings.0 as usize, w!("设置"))?;
        AppendMenuW(help, MF_STRING, 501, w!("使用帮助"))?;
        AppendMenuW(help, MF_STRING, 502, w!("关于摸读"))?;
        AppendMenuW(root, MF_POPUP, help.0 as usize, w!("帮助"))?;
    }
    Ok((root, toc, bookmarks))
}

fn book_key(state: &ReaderState) -> Option<String> {
    state
        .path
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned())
}

fn mark_reading_activity(state: &mut ReaderState) {
    if state.path.is_some() {
        state.last_reading_activity = Some(Instant::now());
        state.layout_anchor = None;
    }
}

fn bookmark_percent(state: &ReaderState, bookmark: &Bookmark) -> f32 {
    if state.total_text_chars == 0 {
        return 0.0;
    }
    let base = state
        .text_prefix_chars
        .get(bookmark.paragraph)
        .copied()
        .unwrap_or(0);
    (base as f32 * 100.0 / state.total_text_chars as f32).clamp(0.0, 100.0)
}

unsafe fn rebuild_bookmark_menu(hwnd: HWND) {
    STATE.with(|slot| {
        let binding = slot.borrow();
        let Some(state) = binding.as_ref() else {
            return;
        };
        let Some(menu) = state.bookmark_menu else {
            return;
        };
        let key = book_key(state);
        unsafe {
            while GetMenuItemCount(Some(menu)) > 0 {
                let _ = DeleteMenu(menu, 0, MF_BYPOSITION);
            }
            let _ = AppendMenuW(menu, MF_STRING, CMD_ADD_BOOKMARK, w!("添加书签"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
            let items: Vec<&Bookmark> = key
                .as_ref()
                .map(|key| {
                    state
                        .notes
                        .bookmarks
                        .iter()
                        .filter(|item| &item.book == key)
                        .collect()
                })
                .unwrap_or_default();
            if items.is_empty() {
                let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("本书暂无书签"));
            } else {
                for (index, item) in items
                    .iter()
                    .take(CMD_BOOKMARK_LIMIT - CMD_BOOKMARK_BASE)
                    .enumerate()
                {
                    let mut label = item.label.replace('&', "&&");
                    if label.chars().count() > 42 {
                        label = label.chars().take(41).collect::<String>() + "…";
                    }
                    let label =
                        wide_null(&format!("{}　{:.1}%", label, bookmark_percent(state, item)));
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING,
                        CMD_BOOKMARK_BASE + index,
                        PCWSTR(label.as_ptr()),
                    );
                }
            }
        }
    });
    unsafe {
        let _ = DrawMenuBar(hwnd);
    }
}

unsafe fn rebuild_navigation_toc(hwnd: HWND) {
    STATE.with(|slot| {
        let binding = slot.borrow();
        let Some(state) = binding.as_ref() else {
            return;
        };
        let Some(menu) = state.toc_menu else {
            return;
        };
        unsafe {
            while GetMenuItemCount(Some(menu)) > 0 {
                let _ = DeleteMenu(menu, 0, MF_BYPOSITION);
            }
            let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_TOC, w!("折叠/展开侧边目录"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
            if state.chapters.is_empty() {
                let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("本书没有可用目录"));
            } else {
                let capacity = CMD_TOC_LIMIT - CMD_TOC_BASE;
                for (index, chapter) in state.chapters.iter().take(capacity).enumerate() {
                    let mut title = chapter.title.replace('&', "&&");
                    if title.chars().count() > 72 {
                        title = title.chars().take(71).collect::<String>() + "…";
                    }
                    let label = format!("{}{}", "　".repeat(chapter.depth.min(8)), title);
                    let label = wide_null(&label);
                    let _ = AppendMenuW(
                        menu,
                        MF_STRING,
                        CMD_TOC_BASE + index,
                        PCWSTR(label.as_ptr()),
                    );
                }
                if state.chapters.len() > capacity {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
                    let _ =
                        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("其余章节请使用侧边目录"));
                }
            }
        }
    });
    unsafe {
        let _ = DrawMenuBar(hwnd);
    }
}

unsafe fn show_directory_popup(main: HWND) {
    let existing = STATE.with(|slot| slot.borrow().as_ref().and_then(|state| state.toc_popup));
    if let Some(existing) = existing {
        unsafe {
            let _ = SetForegroundWindow(existing);
        }
        return;
    }
    let mut owner = RECT::default();
    unsafe {
        let _ = GetWindowRect(main, &mut owner);
    }
    let screen_x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let screen_y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    let screen_width = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    let screen_height = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
    let width = 360.min(screen_width.max(220));
    let height = 440.min(screen_height.max(180));
    let x = (owner.left + 45).clamp(screen_x, screen_x + screen_width - width);
    let y = (owner.top + 30).clamp(screen_y, screen_y + screen_height - height);
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let created = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("MoreadDirectoryWindow"),
            w!("目录"),
            WS_POPUP | WS_BORDER | WS_VISIBLE,
            x,
            y,
            width,
            height,
            Some(main),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    };
    if let Ok(window) = created {
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                state.toc_popup = Some(window);
            }
        });
        unsafe {
            let _ = SetForegroundWindow(window);
        }
        if let Ok(list) = unsafe { GetDlgItem(Some(window), 3100) } {
            unsafe {
                let _ = SetFocus(Some(list));
            }
        }
    }
}

unsafe fn scroll_directory_list(list: HWND, wparam: WPARAM) {
    let delta = ((wparam.0 >> 16) & 0xffff) as u16 as i16;
    if delta == 0 {
        return;
    }
    let top = unsafe { SendMessageW(list, LB_GETTOPINDEX, None, None) }
        .0
        .max(0) as i32;
    let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }
        .0
        .max(0) as i32;
    let mut rect = RECT::default();
    unsafe {
        let _ = GetClientRect(list, &mut rect);
    }
    let visible_rows = ((rect.bottom - rect.top).max(1) / 17).max(1);
    let max_top = (count - visible_rows).max(0);
    let notches = ((delta.unsigned_abs() as i32 + 119) / 120).max(1);
    let direction = if delta > 0 { -1 } else { 1 };
    let next = (top + direction * notches * 3).clamp(0, max_top);
    unsafe {
        let _ = SendMessageW(list, LB_SETTOPINDEX, Some(WPARAM(next as usize)), None);
    }
}

unsafe extern "system" fn directory_list_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass_id: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_MOUSEWHEEL => {
            unsafe {
                scroll_directory_list(window, wparam);
            }
            LRESULT(0)
        }
        0x0082 => {
            // WM_NCDESTROY
            unsafe {
                let _ = RemoveWindowSubclass(window, Some(directory_list_proc), subclass_id);
            }
            unsafe { DefSubclassProc(window, message, wparam, lparam) }
        }
        _ => unsafe { DefSubclassProc(window, message, wparam, lparam) },
    }
}

unsafe extern "system" fn directory_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        windows::Win32::UI::WindowsAndMessaging::WM_CREATE => {
            let mut rect = RECT::default();
            unsafe {
                let _ = GetClientRect(window, &mut rect);
            }
            let list = unsafe {
                create_control(
                    window,
                    w!("LISTBOX"),
                    "",
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_VSCROLL
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
                        ),
                    0,
                    0,
                    (rect.right - rect.left).max(1),
                    (rect.bottom - rect.top).max(1),
                    3100,
                )
            };
            if let Ok(list) = list {
                let (entries, active) = STATE.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .map(|state| {
                            let mut values = Vec::with_capacity(state.chapters.len() + 1);
                            values.push("折叠/展开侧边目录".to_owned());
                            values.extend(state.chapters.iter().map(|chapter| {
                                format!("{}{}", "　".repeat(chapter.depth.min(8)), chapter.title)
                            }));
                            (values, current_chapter_index(state).map(|index| index + 1))
                        })
                        .unwrap_or_default()
                });
                for entry in entries {
                    let entry = wide_null(&entry);
                    unsafe {
                        let _ = SendMessageW(
                            list,
                            LB_ADDSTRING,
                            None,
                            Some(LPARAM(entry.as_ptr() as isize)),
                        );
                    }
                }
                unsafe {
                    let _ = ShowScrollBar(list, SB_VERT, false);
                }
                unsafe {
                    let _ = SetWindowSubclass(list, Some(directory_list_proc), 1, 0);
                }
                if let Some(active) = active {
                    unsafe {
                        let _ = SendMessageW(list, LB_SETCURSEL, Some(WPARAM(active)), None);
                        let top = active.saturating_sub(8);
                        let _ = SendMessageW(list, LB_SETTOPINDEX, Some(WPARAM(top)), None);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Ok(list) = unsafe { GetDlgItem(Some(window), 3100) } {
                unsafe {
                    scroll_directory_list(list, wparam);
                }
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if let Ok(list) = unsafe { GetDlgItem(Some(window), 3100) } {
                let width = (lparam.0 & 0xffff) as u16 as i32;
                let height = ((lparam.0 >> 16) & 0xffff) as u16 as i32;
                unsafe {
                    let _ = SetWindowPos(
                        list,
                        None,
                        0,
                        0,
                        width,
                        height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xffff;
            let notification = (wparam.0 >> 16) & 0xffff;
            if id == 3100 && notification == LBN_SELCHANGE as usize {
                if let Ok(list) = unsafe { GetDlgItem(Some(window), 3100) } {
                    let selected = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
                    if let Ok(main) =
                        unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }
                    {
                        if selected == 0 {
                            unsafe {
                                toggle_toc(main);
                            }
                        } else if selected > 0 {
                            unsafe {
                                jump_to_menu_chapter(main, selected as usize - 1);
                            }
                        }
                    }
                    unsafe {
                        let _ = DestroyWindow(window);
                    }
                }
            }
            LRESULT(0)
        }
        0x0006 => {
            if wparam.0 & 0xffff == 0 {
                unsafe {
                    let _ = DestroyWindow(window);
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            STATE.with(|slot| {
                if let Some(state) = slot.borrow_mut().as_mut() {
                    if state.toc_popup == Some(window) {
                        state.toc_popup = None;
                    }
                }
            });
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe fn decode_bitmap(
    factory: &IWICImagingFactory,
    target: &ID2D1HwndRenderTarget,
    bytes: &[u8],
) -> Result<ID2D1Bitmap> {
    let stream = unsafe { factory.CreateStream()? };
    unsafe {
        stream.InitializeFromMemory(bytes)?;
    }
    let decoder = unsafe {
        factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?
    };
    let frame = unsafe { decoder.GetFrame(0)? };
    let converter = unsafe { factory.CreateFormatConverter()? };
    unsafe {
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        target.CreateBitmapFromWicBitmap(&converter, None)
    }
}

unsafe fn ensure_target(
    state: &mut ReaderState,
    hwnd: HWND,
    width: u32,
    height: u32,
) -> Result<()> {
    state.viewport_height = height as f32;
    if let Some(target) = &state.target {
        unsafe { target.Resize(&D2D_SIZE_U { width, height })? };
        return Ok(());
    }
    for paragraph in &mut state.paragraphs {
        paragraph.bitmap = None;
    }
    let target = unsafe {
        state.d2d_factory.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES::default(),
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width, height },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            },
        )?
    };
    unsafe {
        // Coordinates in moread are intentionally physical pixels. With a PerMonitorV2
        // manifest, fixing the target at 96 DPI avoids any second bitmap scaling while
        // DirectWrite still renders directly to the monitor's real pixel grid.
        target.SetDpi(96.0, 96.0);
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
    }
    let brush = unsafe { target.CreateSolidColorBrush(&color_f(state.config.text_color), None)? };
    let toc_brush = unsafe {
        let mut color = color_f(state.config.background_color);
        color.r *= 0.94;
        color.g *= 0.94;
        color.b *= 0.94;
        target.CreateSolidColorBrush(&color, None)?
    };
    let selection_brush = unsafe {
        target.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.30,
                g: 0.55,
                b: 0.95,
                a: 0.28,
            },
            None,
        )?
    };
    let annotation_brush = unsafe {
        target.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.18,
                g: 0.42,
                b: 0.82,
                a: 1.0,
            },
            None,
        )?
    };
    // A classic blue-violet hyperlink colour remains visible on both light and
    // softly tinted reading backgrounds without looking like annotation ink.
    let link_brush = unsafe {
        target.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.28,
                g: 0.24,
                b: 0.78,
                a: 1.0,
            },
            None,
        )?
    };
    state.target = Some(target);
    state.brush = Some(brush);
    state.toc_brush = Some(toc_brush);
    state.selection_brush = Some(selection_brush);
    state.annotation_brush = Some(annotation_brush);
    state.link_brush = Some(link_brush);
    Ok(())
}

fn color_f(rgb: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xff) as f32 / 255.0,
        g: ((rgb >> 8) & 0xff) as f32 / 255.0,
        b: (rgb & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

unsafe fn text_range_metrics(
    layout: &IDWriteTextLayout,
    start: usize,
    length: usize,
    x: f32,
    y: f32,
) -> Vec<DWRITE_HIT_TEST_METRICS> {
    if length == 0 {
        return Vec::new();
    }
    let mut count = 0u32;
    let _ = unsafe { layout.HitTestTextRange(start as u32, length as u32, x, y, None, &mut count) };
    if count == 0 {
        return Vec::new();
    }
    let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); count as usize];
    if unsafe {
        layout.HitTestTextRange(
            start as u32,
            length as u32,
            x,
            y,
            Some(&mut metrics),
            &mut count,
        )
    }
    .is_err()
    {
        return Vec::new();
    }
    metrics.truncate(count as usize);
    metrics
}

unsafe fn paint(hwnd: HWND) -> Result<()> {
    let mut rect = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rect)? };
    let width = (rect.right - rect.left).max(1) as u32;
    let height = (rect.bottom - rect.top).max(1) as u32;
    STATE.with(|slot| -> Result<()> {
        let mut guard = slot.borrow_mut();
        let state = guard.as_mut().expect("reader state");
        unsafe { ensure_target(state, hwnd, width, height)? };
        let reading_height = (height as f32
            - if state.config.frameless {
                0.0
            } else {
                PROGRESS_BAR_HEIGHT
            })
        .max(1.0);
        state.viewport_height = reading_height;
        let target = state.target.as_ref().unwrap().clone();
        let brush = state.brush.as_ref().unwrap().clone();
        let toc_brush = state.toc_brush.as_ref().unwrap().clone();
        let selection_brush = state.selection_brush.as_ref().unwrap().clone();
        let annotation_brush = state.annotation_brush.as_ref().unwrap().clone();
        let link_brush = state.link_brush.as_ref().unwrap().clone();
        let wic_factory = state.wic_factory.clone();
        let selection = state.selection;
        let current_annotations: Vec<Annotation> = book_key(state)
            .map(|key| {
                state
                    .notes
                    .annotations
                    .iter()
                    .filter(|item| item.book == key)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let content_left = (if state.show_toc {
            TOC_WIDTH + state.config.margin_left
        } else {
            state.config.margin_left
        })
        .round();
        let content_width = (width as f32 - content_left - state.config.margin_right.round())
            .floor()
            .max(80.0);
        unsafe {
            target.BeginDraw();
            target.Clear(Some(&color_f(state.config.background_color)));
            target.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: width as f32,
                    bottom: reading_height,
                },
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        if state.offsets_dirty {
            rebuild_offsets(state);
        }
        if state.show_toc {
            let active_chapter = current_chapter_index(state);
            unsafe {
                target.FillRectangle(
                    &D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: TOC_WIDTH,
                        bottom: reading_height,
                    },
                    &toc_brush,
                );
            }
            let visible_rows = (reading_height / TOC_ROW_HEIGHT).ceil() as usize + 1;
            let end_row = (state.toc_scroll + visible_rows).min(state.chapters.len());
            for index in state.toc_scroll..end_row {
                let row_top = ((index - state.toc_scroll) as f32) * TOC_ROW_HEIGHT;
                if active_chapter == Some(index) {
                    unsafe {
                        target.FillRectangle(
                            &D2D_RECT_F {
                                left: 0.0,
                                top: row_top,
                                right: TOC_WIDTH,
                                bottom: row_top + TOC_ROW_HEIGHT,
                            },
                            &selection_brush,
                        );
                    }
                }
                let indent = state.chapters[index].depth as f32 * 14.0;
                if state.toc_layouts[index].is_none() {
                    let available = (TOC_WIDTH - 28.0 - indent).max(80.0);
                    let max_chars = (available / state.config.font_size.clamp(14.0, 22.0))
                        .floor()
                        .max(4.0) as usize;
                    let title = &state.chapters[index].title;
                    let display = if title.chars().count() > max_chars {
                        title
                            .chars()
                            .take(max_chars.saturating_sub(1))
                            .collect::<String>()
                            + "…"
                    } else {
                        title.clone()
                    };
                    let text: Vec<u16> = display.encode_utf16().collect();
                    state.toc_layouts[index] = Some(unsafe {
                        state.dwrite_factory.CreateTextLayout(
                            &text,
                            &state.toc_format,
                            available,
                            TOC_ROW_HEIGHT,
                        )?
                    });
                }
                unsafe {
                    target.DrawTextLayout(
                        Vector2 {
                            X: 14.0 + indent,
                            Y: row_top + 5.0,
                        },
                        state.toc_layouts[index].as_ref().unwrap(),
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }
            }
        }
        let cache_top = -reading_height * 1.5;
        let cache_bottom = reading_height * 2.5;
        let logical_top = (state.scroll_y + cache_top - state.config.margin_top).max(0.0);
        let logical_bottom = state.scroll_y + cache_bottom - state.config.margin_top;
        let start = state
            .offsets
            .partition_point(|offset| *offset < logical_top)
            .saturating_sub(1);
        let end = state
            .offsets
            .partition_point(|offset| *offset <= logical_bottom)
            .min(state.paragraphs.len());
        let mut changed_height = false;
        for index in start..end {
            let y = (state.config.margin_top + state.offsets[index] - state.scroll_y).round();
            let paragraph = &mut state.paragraphs[index];
            if y + paragraph.height >= cache_top && y <= cache_bottom {
                if paragraph.blank && state.config.compress_blank_lines {
                    changed_height |= paragraph.height != 0.0;
                    paragraph.height = 0.0;
                    continue;
                }
                if let Some(bytes) = paragraph.image.as_deref() {
                    if paragraph.bitmap.is_none() {
                        paragraph.bitmap =
                            unsafe { decode_bitmap(&wic_factory, &target, bytes) }.ok();
                    }
                    if let Some(bitmap) = paragraph.bitmap.as_ref() {
                        let size = unsafe { bitmap.GetSize() };
                        let scale = (content_width / size.width.max(1.0)).min(1.0);
                        let drawn_width = size.width * scale;
                        let drawn_height = size.height * scale;
                        let new_height = drawn_height + state.config.paragraph_gap;
                        changed_height |= (paragraph.height - new_height).abs() > 0.1;
                        paragraph.height = new_height;
                        paragraph.width = content_width;
                        if y + paragraph.height >= 0.0 && y <= reading_height {
                            let left = content_left + (content_width - drawn_width).max(0.0) * 0.5;
                            let destination = D2D_RECT_F {
                                left,
                                top: y,
                                right: left + drawn_width,
                                bottom: y + drawn_height,
                            };
                            unsafe {
                                target.DrawBitmap(
                                    bitmap,
                                    Some(&destination),
                                    1.0,
                                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                    None,
                                );
                            }
                        }
                    } else {
                        let new_height = state.config.paragraph_gap.max(1.0);
                        changed_height |= (paragraph.height - new_height).abs() > 0.1;
                        paragraph.height = new_height;
                    }
                } else {
                    let (paragraph_left, paragraph_width) =
                        drama_geometry(paragraph.role, content_left, content_width);
                    if paragraph.layout.is_none() || (paragraph.width - paragraph_width).abs() > 0.5
                    {
                        let layout = unsafe {
                            state.dwrite_factory.CreateTextLayout(
                                &paragraph.text,
                                &state.text_format,
                                paragraph_width,
                                4096.0,
                            )?
                        };
                        let full_range = DWRITE_TEXT_RANGE {
                            startPosition: 0,
                            length: paragraph.text.len().min(u32::MAX as usize) as u32,
                        };
                        unsafe {
                            match paragraph.role {
                                TextRole::ActTitle
                                | TextRole::SceneTitle
                                | TextRole::CastHeading => {
                                    layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                                    layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, full_range)?;
                                }
                                TextRole::Dialogue { speaker_end } => {
                                    layout.SetFontWeight(
                                        DWRITE_FONT_WEIGHT_BOLD,
                                        DWRITE_TEXT_RANGE {
                                            startPosition: 0,
                                            length: speaker_end
                                                .min(paragraph.text.len())
                                                .min(u32::MAX as usize)
                                                as u32,
                                        },
                                    )?;
                                }
                                TextRole::StageDirection => {
                                    layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, full_range)?;
                                }
                                _ => {}
                            }
                            let source_prefix = if state.config.first_line_indent
                                && paragraph.role == TextRole::Normal
                                && !probable_heading(&paragraph.source)
                            {
                                2
                            } else {
                                0
                            };
                            for span in &paragraph.styles {
                                if span.start >= span.end {
                                    continue;
                                }
                                let range = DWRITE_TEXT_RANGE {
                                    startPosition: (span.start + source_prefix)
                                        .min(u32::MAX as usize)
                                        as u32,
                                    length: (span.end - span.start).min(u32::MAX as usize) as u32,
                                };
                                if span.style.bold {
                                    layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range)?;
                                }
                                if span.style.italic {
                                    layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, range)?;
                                }
                                if span.style.underline {
                                    layout.SetUnderline(true, range)?;
                                }
                                if span.style.strike {
                                    layout.SetStrikethrough(true, range)?;
                                }
                                if span.style.superscript || span.style.subscript {
                                    layout.SetFontSize(
                                        (state.config.font_size * 0.76).max(7.0),
                                        range,
                                    )?;
                                }
                            }
                            for link in &paragraph.links {
                                if link.start < link.end {
                                    let range = DWRITE_TEXT_RANGE {
                                        startPosition: (link.start + source_prefix)
                                            .min(u32::MAX as usize)
                                            as u32,
                                        length: (link.end - link.start).min(u32::MAX as usize)
                                            as u32,
                                    };
                                    layout.SetUnderline(true, range)?;
                                    layout.SetDrawingEffect(&link_brush, range)?;
                                }
                            }
                        }
                        let mut metrics = DWRITE_TEXT_METRICS::default();
                        unsafe { layout.GetMetrics(&mut metrics)? };
                        let role_gap = match paragraph.role {
                            TextRole::ActTitle => state.config.font_size * 0.9,
                            TextRole::SceneTitle | TextRole::CastHeading => {
                                state.config.font_size * 0.55
                            }
                            TextRole::StageDirection => state.config.font_size * 0.25,
                            _ => 0.0,
                        };
                        let new_height = metrics.height.max(state.config.font_size)
                            + state.config.paragraph_gap
                            + role_gap;
                        changed_height |= (paragraph.height - new_height).abs() > 0.1;
                        paragraph.height = new_height;
                        paragraph.width = paragraph_width;
                        paragraph.layout = Some(layout);
                    }
                    if y + paragraph.height >= 0.0 && y <= reading_height {
                        let prefix = if state.config.first_line_indent
                            && paragraph.role == TextRole::Normal
                            && !probable_heading(&paragraph.source)
                        {
                            2
                        } else {
                            0
                        };
                        let line_height = (state.config.font_size * 1.28 + state.config.line_gap)
                            .max(state.config.font_size);
                        let first_full_line = if y < 0.0 {
                            (-y / line_height).ceil()
                        } else {
                            0.0
                        };
                        let full_top = y + first_full_line * line_height;
                        let available_bottom =
                            (reading_height - state.config.margin_bottom).max(0.0);
                        let full_line_count = ((available_bottom - full_top) / line_height)
                            .floor()
                            .max(0.0);
                        let text_bottom =
                            y + (paragraph.height - state.config.paragraph_gap).max(line_height);
                        let full_bottom =
                            (full_top + full_line_count * line_height).min(text_bottom);
                        if full_bottom <= full_top + 0.1 {
                            continue;
                        }
                        unsafe {
                            target.PushAxisAlignedClip(
                                &D2D_RECT_F {
                                    left: paragraph_left,
                                    top: full_top,
                                    right: paragraph_left + paragraph_width,
                                    bottom: full_bottom,
                                },
                                D2D1_ANTIALIAS_MODE_ALIASED,
                            );
                        }
                        if let Some(selection) = selection.filter(|selection| !selection.is_empty())
                        {
                            let source_len = paragraph.source.encode_utf16().count();
                            if let Some((start, end)) = selection.range_in(index) {
                                let start = start.min(source_len);
                                let end = end.min(source_len);
                                if start < end {
                                    for metric in unsafe {
                                        text_range_metrics(
                                            paragraph.layout.as_ref().unwrap(),
                                            start + prefix,
                                            end - start,
                                            paragraph_left,
                                            y,
                                        )
                                    } {
                                        unsafe {
                                            target.FillRectangle(
                                                &D2D_RECT_F {
                                                    left: metric.left,
                                                    top: metric.top,
                                                    right: metric.left + metric.width,
                                                    bottom: metric.top + metric.height,
                                                },
                                                &selection_brush,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        unsafe {
                            target.DrawTextLayout(
                                Vector2 {
                                    X: paragraph_left,
                                    Y: y,
                                },
                                paragraph.layout.as_ref().unwrap(),
                                &brush,
                                D2D1_DRAW_TEXT_OPTIONS_NONE,
                            );
                        }
                        let source_len = paragraph.source.encode_utf16().count();
                        for annotation in current_annotations.iter() {
                            for (span_paragraph, start, end) in annotation.spans() {
                                if span_paragraph != index {
                                    continue;
                                }
                                let start = start.min(source_len);
                                let end = end.min(source_len);
                                if start >= end {
                                    continue;
                                }
                                for metric in unsafe {
                                    text_range_metrics(
                                        paragraph.layout.as_ref().unwrap(),
                                        start + prefix,
                                        end - start,
                                        paragraph_left,
                                        y,
                                    )
                                } {
                                    let line_y = metric.top + metric.height - 1.0;
                                    unsafe {
                                        target.DrawLine(
                                            Vector2 {
                                                X: metric.left,
                                                Y: line_y,
                                            },
                                            Vector2 {
                                                X: metric.left + metric.width,
                                                Y: line_y,
                                            },
                                            &annotation_brush,
                                            1.0,
                                            None,
                                        );
                                    }
                                }
                            }
                        }
                        unsafe {
                            target.PopAxisAlignedClip();
                        }
                    }
                }
            }
        }
        if changed_height {
            state.offsets_dirty = true;
            if let Some(paragraph) = state.pending_chapter_paragraph {
                rebuild_offsets(state);
                state.scroll_y = state.offsets.get(paragraph).copied().unwrap_or(0.0);
            } else if let Some(anchor) = state.layout_anchor {
                restore_layout_anchor(state, anchor);
            }
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        } else {
            state.layout_anchor = None;
            state.pending_chapter_paragraph = None;
        }
        unsafe {
            target.PopAxisAlignedClip();
        }
        if !state.config.frameless && state.path.is_some() && state.total_text_chars > 0 {
            let (read, total, percent) = reading_progress(state);
            let label: Vec<u16> = format!("{percent:.1}%").encode_utf16().collect();
            let count_label: Vec<u16> = format!("{read}/{total}").encode_utf16().collect();
            let progress_width = (width as f32 - 16.0).min(110.0).max(80.0);
            let count_width = (width as f32 - progress_width - 28.0).min(240.0).max(0.0);
            let layout = unsafe {
                state.dwrite_factory.CreateTextLayout(
                    &label,
                    &state.progress_format,
                    progress_width,
                    22.0,
                )?
            };
            let count_layout = unsafe {
                state.dwrite_factory.CreateTextLayout(
                    &count_label,
                    &state.progress_format,
                    count_width,
                    22.0,
                )?
            };
            unsafe {
                if count_width > 0.0 {
                    target.DrawTextLayout(
                        Vector2 {
                            X: (width as f32 - progress_width - count_width - 14.0).max(4.0),
                            Y: reading_height + 2.0,
                        },
                        &count_layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }
                target.DrawRectangle(
                    &D2D_RECT_F {
                        left: (width as f32 - progress_width - 8.0).max(4.0),
                        top: reading_height + 1.0,
                        right: (width as f32 - 8.0).max(5.0),
                        bottom: reading_height + 24.0,
                    },
                    &brush,
                    1.0,
                    None,
                );
                target.DrawTextLayout(
                    Vector2 {
                        X: (width as f32 - progress_width - 8.0).max(4.0),
                        Y: reading_height + 2.0,
                    },
                    &layout,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
            }
        }
        if unsafe { target.EndDraw(None, None) }.is_err() {
            state.target = None;
            state.brush = None;
            state.toc_brush = None;
            state.selection_brush = None;
            state.annotation_brush = None;
        }
        Ok(())
    })
}

unsafe fn resize(hwnd: HWND) {
    let mut rect = RECT::default();
    if unsafe { GetClientRect(hwnd, &mut rect) }.is_ok() {
        let width = (rect.right - rect.left).max(1) as u32;
        let height = (rect.bottom - rect.top).max(1) as u32;
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                let _ = unsafe { ensure_target(state, hwnd, width, height) };
            }
        });
    }
}

unsafe fn scroll(hwnd: HWND, delta: i16) {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            if state.offsets_dirty {
                rebuild_offsets(state);
            }
            let total = state.offsets.last().copied().unwrap_or(0.0)
                + state.config.margin_top
                + state.config.margin_bottom;
            let max_scroll = (total - state.viewport_height).max(0.0);
            let desired =
                (state.scroll_y - delta as f32 * state.config.wheel_scale).clamp(0.0, max_scroll);
            state.pending_chapter_paragraph = None;
            state.scroll_y = snap_text_scroll(state, desired).clamp(0.0, max_scroll);
            mark_reading_activity(state);
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn snap_text_scroll(state: &ReaderState, desired: f32) -> f32 {
    if state.paragraphs.is_empty() || state.offsets.is_empty() {
        return desired;
    }
    let paragraph = state
        .offsets
        .partition_point(|offset| *offset <= desired)
        .saturating_sub(1)
        .min(state.paragraphs.len().saturating_sub(1));
    let item = &state.paragraphs[paragraph];
    if item.image.is_some() || item.blank {
        return desired;
    }
    let line_height =
        (state.config.font_size * 1.28 + state.config.line_gap).max(state.config.font_size);
    let base = state.offsets.get(paragraph).copied().unwrap_or(0.0);
    base + ((desired - base).max(0.0) / line_height).round() * line_height
}

unsafe fn wheel(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    let delta = ((wparam.0 >> 16) & 0xffff) as u16 as i16;
    let mut point = POINT {
        x: (lparam.0 & 0xffff) as u16 as i16 as i32,
        y: ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32,
    };
    unsafe {
        let _ = ScreenToClient(hwnd, &mut point);
    }
    let mut handled_toc = false;
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut()
            && state.show_toc
            && point.x < TOC_WIDTH as i32
            && point.y >= 0
            && point.y < state.viewport_height as i32
        {
            let step = 3usize;
            if delta > 0 {
                state.toc_scroll = state.toc_scroll.saturating_sub(step);
            } else {
                state.toc_scroll =
                    (state.toc_scroll + step).min(state.chapters.len().saturating_sub(1));
            }
            mark_reading_activity(state);
            handled_toc = true;
        }
    });
    if handled_toc {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    } else {
        unsafe {
            scroll(hwnd, delta);
        }
    }
}

unsafe fn click(hwnd: HWND, lparam: LPARAM) {
    let x = (lparam.0 & 0xffff) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
    let progress_clicked = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| {
                let mut rect = RECT::default();
                unsafe {
                    let _ = GetClientRect(hwnd, &mut rect);
                }
                let progress_width = ((rect.right - rect.left) as f32 - 16.0)
                    .min(110.0)
                    .max(80.0);
                !state.config.frameless
                    && state.path.is_some()
                    && y as f32 >= state.viewport_height
                    && x as f32 >= ((rect.right - rect.left) as f32 - progress_width - 8.0).max(4.0)
            })
            .unwrap_or(false)
    });
    if progress_clicked {
        unsafe {
            open_input_dialog(hwnd, InputDialogKind::Progress);
        }
        return;
    }
    let opened_link = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return false;
        };
        let Some((paragraph, offset)) = (unsafe { text_hit_at(state, x, y) }) else {
            return false;
        };
        let Some(link) = state
            .paragraphs
            .get(paragraph)
            .and_then(|item| {
                item.links
                    .iter()
                    .find(|link| offset >= link.start && offset < link.end)
            })
            .cloned()
        else {
            return false;
        };
        let Some(&target) = state.link_targets.get(&link.target) else {
            return false;
        };
        if link.footnote {
            state.footnote_return = Some((target, state.scroll_y));
            align_to_chapter_paragraph(state, target);
        } else if let Some((note_target, return_scroll)) = state.footnote_return
            && paragraph >= note_target && target < note_target
        {
            state.scroll_y = return_scroll;
            state.pending_chapter_paragraph = None;
            state.layout_anchor = None;
            state.footnote_return = None;
            mark_reading_activity(state);
        } else {
            align_to_chapter_paragraph(state, target);
        }
        true
    });
    if opened_link {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        return;
    }
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut()
            && state.show_toc
            && x >= 0
            && x < TOC_WIDTH as i32
            && y >= 0
            && y < state.viewport_height as i32
        {
            let index = state.toc_scroll + (y as f32 / TOC_ROW_HEIGHT) as usize;
            if let Some(paragraph) = state.chapters.get(index).map(|chapter| chapter.paragraph) {
                align_to_chapter_paragraph(state, paragraph);
            }
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn display_prefix(state: &ReaderState, paragraph: usize) -> usize {
    state
        .paragraphs
        .get(paragraph)
        .map(|item| {
            if state.config.first_line_indent
                && item.role == TextRole::Normal
                && !probable_heading(&item.source)
            {
                2
            } else {
                0
            }
        })
        .unwrap_or(0)
}

unsafe fn choose_annotation_json(hwnd: HWND) -> Option<PathBuf> {
    let mut file = vec![0u16; 32768];
    let filter = wide_null("批注 JSON (*.json)\0*.json\0所有文件 (*.*)\0*.*\0\0");
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let length = file
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..length])))
}

fn drama_geometry(role: TextRole, content_left: f32, content_width: f32) -> (f32, f32) {
    let (left, right) = match role {
        TextRole::Dialogue { .. } => (20.0, 8.0),
        TextRole::StageDirection => (content_width * 0.08, content_width * 0.08),
        TextRole::CastEntry => (28.0, 12.0),
        TextRole::Verse => (content_width * 0.12, content_width * 0.08),
        _ => (0.0, 0.0),
    };
    (
        content_left + left,
        (content_width - left - right).max(80.0),
    )
}

unsafe fn text_hit_at(state: &mut ReaderState, x: i32, y: i32) -> Option<(usize, usize)> {
    if state.path.is_none() || y < 0 || y as f32 >= state.viewport_height {
        return None;
    }
    let content_left = (if state.show_toc {
        TOC_WIDTH + state.config.margin_left
    } else {
        state.config.margin_left
    })
    .round();
    if (x as f32) < content_left {
        return None;
    }
    if state.offsets_dirty {
        rebuild_offsets(state);
    }
    let logical = state.scroll_y + y as f32 - state.config.margin_top;
    if logical < 0.0 {
        return None;
    }
    let paragraph = state
        .offsets
        .partition_point(|offset| *offset <= logical)
        .saturating_sub(1)
        .min(state.paragraphs.len().saturating_sub(1));
    let item = state.paragraphs.get(paragraph)?;
    if item.image.is_some() {
        return None;
    }
    let layout = item.layout.as_ref()?;
    let target_width = state
        .target
        .as_ref()
        .map(|target| unsafe { target.GetSize().width })
        .unwrap_or(content_left + item.width);
    let content_width = (target_width - content_left - state.config.margin_right.round())
        .floor()
        .max(80.0);
    let (paragraph_left, _) = drama_geometry(item.role, content_left, content_width);
    let screen_y = (state.config.margin_top + state.offsets[paragraph] - state.scroll_y).round();
    let mut trailing = BOOL(0);
    let mut inside = BOOL(0);
    let mut metrics = DWRITE_HIT_TEST_METRICS::default();
    unsafe {
        layout
            .HitTestPoint(
                x as f32 - paragraph_left,
                y as f32 - screen_y,
                &mut trailing,
                &mut inside,
                &mut metrics,
            )
            .ok()?;
    }
    if !inside.as_bool() {
        return None;
    }
    let display = metrics.textPosition as usize
        + if trailing.as_bool() {
            metrics.length as usize
        } else {
            0
        };
    let prefix = display_prefix(state, paragraph);
    let source_len = item.source.encode_utf16().count();
    Some((paragraph, display.saturating_sub(prefix).min(source_len)))
}

fn selected_text(state: &ReaderState, selection: TextSelection) -> String {
    let paragraph_len = |paragraph: usize| {
        state
            .paragraphs
            .get(paragraph)
            .map(|item| item.source.encode_utf16().count())
            .unwrap_or(0)
    };
    let mut parts = Vec::new();
    for (paragraph, start, end) in selection_spans(selection, paragraph_len) {
        let Some(item) = state.paragraphs.get(paragraph) else {
            continue;
        };
        let utf16: Vec<u16> = item.source.encode_utf16().collect();
        let end = end.min(utf16.len());
        if start >= end {
            continue;
        }
        parts.push(String::from_utf16_lossy(
            &utf16[start.min(utf16.len())..end],
        ));
    }
    parts.join("\n")
}

fn short_label(value: &str) -> String {
    let clean = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return "未命名书签".into();
    }
    if clean.chars().count() > 32 {
        clean.chars().take(31).collect::<String>() + "…"
    } else {
        clean
    }
}

unsafe fn add_bookmark(hwnd: HWND, selection: Option<TextSelection>) {
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        let Some(book) = book_key(state) else {
            return;
        };
        if state.offsets_dirty {
            rebuild_offsets(state);
        }
        let (paragraph, offset, label) =
            if let Some(selection) = selection.filter(|value| !value.is_empty()) {
                let (paragraph, start) = selection.start();
                (
                    paragraph,
                    start,
                    short_label(&selected_text(state, selection)),
                )
            } else {
                let logical = (state.scroll_y - state.config.margin_top).max(0.0);
                let paragraph = state
                    .offsets
                    .partition_point(|value| *value <= logical)
                    .saturating_sub(1)
                    .min(state.paragraphs.len().saturating_sub(1));
                let label = state
                    .paragraphs
                    .get(paragraph)
                    .map(|item| short_label(&item.source))
                    .unwrap_or_else(|| "当前位置".into());
                (paragraph, 0, label)
            };
        state.notes.bookmarks.push(Bookmark {
            book,
            book_title: state.title.clone(),
            created_at_epoch: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_secs())
                .unwrap_or(0),
            paragraph,
            offset,
            label,
        });
        state.notes.save();
        state.selection = None;
    });
    unsafe {
        rebuild_bookmark_menu(hwnd);
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn jump_to_bookmark(hwnd: HWND, menu_index: usize) {
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        let Some(key) = book_key(state) else {
            return;
        };
        let paragraph = state
            .notes
            .bookmarks
            .iter()
            .filter(|item| item.book == key)
            .nth(menu_index)
            .map(|item| item.paragraph);
        if let Some(paragraph) = paragraph {
            if state.offsets_dirty {
                rebuild_offsets(state);
            }
            state.scroll_y = state.offsets.get(paragraph).copied().unwrap_or(0.0);
            mark_reading_activity(state);
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn delete_bookmark(hwnd: HWND, menu_index: usize) {
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        let Some(key) = book_key(state) else {
            return;
        };
        let index = state
            .notes
            .bookmarks
            .iter()
            .enumerate()
            .filter(|(_, item)| item.book == key)
            .nth(menu_index)
            .map(|(index, _)| index);
        if let Some(index) = index {
            state.notes.bookmarks.remove(index);
            state.notes.save();
        }
    });
    unsafe {
        rebuild_bookmark_menu(hwnd);
    }
}

unsafe fn generate_reading_report(hwnd: HWND) {
    let result = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return Err("阅读器尚未初始化".to_owned());
        };
        report::generate(&mut state.stats, &state.notes)
    });
    match result {
        Ok(path) => {
            if std::process::Command::new("explorer.exe")
                .arg(&path)
                .spawn()
                .is_err()
            {
                let message = wide_null(&format!("报告已生成：\n{}", path.display()));
                unsafe {
                    MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("阅读报告"), MB_OK);
                }
            }
        }
        Err(error) => {
            let message = wide_null(&error);
            unsafe {
                MessageBoxW(
                    Some(hwnd),
                    PCWSTR(message.as_ptr()),
                    w!("无法生成阅读报告"),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
}

unsafe fn dismiss_annotation_tooltip() {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.hover_annotation = None;
            state.hover_footnote = None;
            if let Some(tooltip) = state.tooltip.take() {
                unsafe {
                    let _ = DestroyWindow(tooltip);
                }
            }
        }
    });
}

fn footnote_text(state: &ReaderState, target: usize) -> String {
    let mut parts = Vec::new();
    let footnote_targets = state.paragraphs.iter().flat_map(|paragraph| paragraph.links.iter())
        .filter(|link| link.footnote)
        .filter_map(|link| state.link_targets.get(&link.target).copied())
        .collect::<std::collections::HashSet<_>>();
    let chapter_starts = state.chapters.iter().map(|chapter| chapter.paragraph)
        .collect::<std::collections::HashSet<_>>();
    for (relative, item) in state.paragraphs.iter().skip(target).take(12).enumerate() {
        let paragraph_index = target + relative;
        if relative > 0 && (footnote_targets.contains(&paragraph_index)
            || chapter_starts.contains(&paragraph_index))
        {
            break;
        }
        if item.image.is_some() {
            continue;
        }
        let backlinks = item.links.iter().filter(|link| {
            !link.footnote && state.link_targets.get(&link.target)
                .is_some_and(|source| *source < target)
        }).collect::<Vec<_>>();
        let closes_note = !backlinks.is_empty();
        let cleaned;
        let value = if closes_note {
            let mut units = item.source.encode_utf16().collect::<Vec<_>>();
            let mut ranges = backlinks.into_iter()
                .map(|link| (link.start.min(units.len()), link.end.min(units.len())))
                .collect::<Vec<_>>();
            ranges.sort_unstable_by_key(|range| std::cmp::Reverse(range.0));
            for (start, end) in ranges {
                if start < end { units.drain(start..end); }
            }
            cleaned = String::from_utf16_lossy(&units);
            cleaned.trim()
        } else {
            item.source.trim()
        };
        if value.is_empty() {
            if !parts.is_empty() {
                break;
            }
            continue;
        }
        parts.push(value.to_owned());
        if closes_note || parts.iter().map(String::len).sum::<usize>() > 1600 {
            break;
        }
    }
    parts.join("\r\n\r\n")
}

fn footnote_at(state: &mut ReaderState, x: i32, y: i32) -> Option<((usize, usize), String)> {
    let (paragraph, offset) = unsafe { text_hit_at(state, x, y) }?;
    let link = state
        .paragraphs
        .get(paragraph)?
        .links
        .iter()
        .find(|link| link.footnote && offset >= link.start && offset < link.end)?;
    let target = *state.link_targets.get(&link.target)?;
    let text = footnote_text(state, target);
    (!text.is_empty()).then_some(((paragraph, link.start), text))
}

unsafe fn update_footnote_tooltip(
    hwnd: HWND,
    hit: Option<((usize, usize), String)>,
    x: i32,
    y: i32,
) -> bool {
    let Some((key, text)) = hit else {
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                if state.hover_footnote.take().is_some() {
                    if let Some(tooltip) = state.tooltip.take() {
                        unsafe {
                            let _ = DestroyWindow(tooltip);
                        }
                    }
                }
            }
        });
        return false;
    };
    let unchanged = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|state| state.hover_footnote == Some(key) && state.tooltip.is_some())
    });
    if unchanged {
        return true;
    }
    let old = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return None;
        };
        state.hover_footnote = Some(key);
        state.hover_annotation = None;
        state.tooltip.take()
    });
    if let Some(old) = old {
        unsafe {
            let _ = DestroyWindow(old);
        }
    }

    let mut client = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
        let _ = ClientToScreen(hwnd, &mut origin);
    }
    let (left, top, right, bottom) = STATE.with(|slot| {
        let state = slot.borrow();
        let state = state.as_ref().unwrap();
        let left = origin.x
            + if state.show_toc { TOC_WIDTH as i32 } else { 0 }
            + state.config.margin_left as i32;
        let top = origin.y + state.config.margin_top as i32;
        let right = origin.x + client.right - state.config.margin_right as i32;
        let bottom = origin.y + state.viewport_height as i32 - state.config.margin_bottom as i32;
        (left, top, right.max(left + 180), bottom.max(top + 80))
    });
    let width = (right - left).clamp(220, 420);
    let height = (bottom - top).clamp(90, 150);
    let screen_x = origin.x + x;
    let screen_y = origin.y + y;
    let popup_x = (screen_x + 14).clamp(left, (right - width).max(left));
    let below = screen_y + 20;
    let popup_y = if below + height <= bottom {
        below
    } else {
        (screen_y - height - 10).max(top)
    };
    let value = wide_null(&text);
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return true;
    };
    if let Ok(tooltip) = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("EDIT"),
            PCWSTR(value.as_ptr()),
            WS_POPUP
                | WS_BORDER
                | WS_VSCROLL
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32,
                ),
            popup_x,
            popup_y,
            width,
            height,
            Some(hwnd),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    } {
        let font = ui_font();
        if font != 0 {
            unsafe {
                let _ = SendMessageW(tooltip, WM_SETFONT, Some(WPARAM(font)), Some(LPARAM(1)));
            }
        }
        unsafe {
            let _ = ShowWindow(tooltip, SW_SHOWNOACTIVATE);
        }
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                state.tooltip = Some(tooltip);
            }
        });
    }
    true
}

unsafe fn update_annotation_tooltip(hwnd: HWND, annotation_index: Option<usize>) {
    let (old, note) = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return (None, None);
        };
        let annotation_index = if state.annotation_mode {
            annotation_index
        } else {
            None
        };
        if state.hover_annotation == annotation_index {
            return (None, None);
        }
        state.hover_annotation = annotation_index;
        let old = state.tooltip.take();
        let note = annotation_index.and_then(|index| {
            state
                .notes
                .annotations
                .get(index)
                .map(|item| item.note.clone())
                .filter(|note| !note.trim().is_empty())
        });
        (old, note)
    });
    if let Some(old) = old {
        unsafe {
            let _ = DestroyWindow(old);
        }
    }
    let Some(note) = note else {
        return;
    };
    let mut point = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
    }
    let text = wide_null(&note);
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let created = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("EDIT"),
            PCWSTR(text.as_ptr()),
            WS_POPUP
                | WS_BORDER
                | WS_VSCROLL
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32,
                ),
            point.x + 14,
            point.y + 18,
            340,
            132,
            Some(hwnd),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    };
    if let Ok(tooltip) = created {
        let font = ui_font();
        if font != 0 {
            unsafe {
                let _ = SendMessageW(tooltip, WM_SETFONT, Some(WPARAM(font)), Some(LPARAM(1)));
            }
        }
        unsafe {
            let _ = ShowWindow(tooltip, SW_SHOWNOACTIVATE);
        }
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                state.tooltip = Some(tooltip);
            }
        });
    }
}

fn annotation_at(state: &mut ReaderState, x: i32, y: i32) -> Option<usize> {
    let (paragraph, offset) = unsafe { text_hit_at(state, x, y) }?;
    let key = book_key(state)?;
    state.notes.annotations.iter().position(|item| {
        item.book == key
            && item.spans().any(|(span_paragraph, start, end)| {
                span_paragraph == paragraph && offset >= start && offset < end
            })
    })
}

unsafe fn commit_annotation(selection: TextSelection, note: String) {
    unsafe {
        commit_annotation_value(selection, note, false);
    }
}

unsafe fn commit_underline(selection: TextSelection) {
    unsafe {
        commit_annotation_value(selection, String::new(), true);
    }
}

unsafe fn commit_annotation_value(selection: TextSelection, note: String, allow_empty: bool) {
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        let Some(book) = book_key(state) else {
            return;
        };
        if !allow_empty && note.trim().is_empty() {
            return;
        }
        let paragraph_len = |paragraph: usize| {
            state
                .paragraphs
                .get(paragraph)
                .map(|item| item.source.encode_utf16().count())
                .unwrap_or(0)
        };
        let spans = selection_spans(selection, paragraph_len);
        if spans.is_empty() {
            return;
        }
        let text = selected_text(state, selection);
        let (paragraph, start, end) = spans[0];
        let chapter = state
            .chapters
            .iter()
            .rev()
            .find(|chapter| chapter.paragraph <= paragraph)
            .map(|chapter| chapter.title.clone())
            .unwrap_or_else(|| "正文".to_owned());
        state.notes.annotations.push(Annotation {
            book,
            book_title: state.title.clone(),
            created_at_epoch: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_secs())
                .unwrap_or(0),
            paragraph,
            start,
            end,
            text,
            note: note.trim().to_owned(),
            chapter,
            spans: spans[1..]
                .iter()
                .map(|&(paragraph, start, end)| AnnotationSpan {
                    paragraph,
                    start,
                    end,
                })
                .collect(),
        });
        state.notes.save();
        state.selection = None;
    });
}

unsafe fn update_annotation_note(index: usize, note: String) {
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        let note = note.trim();
        if note.is_empty() || index >= state.notes.annotations.len() {
            return;
        }
        state.notes.annotations[index].note = note.to_owned();
        state.notes.save();
        state.hover_annotation = None;
    });
}

unsafe fn copy_selection_to_clipboard(hwnd: HWND, selection: TextSelection) {
    let text = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| selected_text(state, selection))
            .unwrap_or_default()
    });
    if text.is_empty() {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let Ok(memory) =
        (unsafe { GlobalAlloc(GMEM_MOVEABLE, wide.len() * std::mem::size_of::<u16>()) })
    else {
        return;
    };
    let target = unsafe { GlobalLock(memory) } as *mut u16;
    if target.is_null() {
        unsafe {
            let _ = GlobalFree(Some(memory));
        }
        return;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
        let _ = GlobalUnlock(memory);
    }
    if unsafe { OpenClipboard(Some(hwnd)) }.is_err() {
        unsafe {
            let _ = GlobalFree(Some(memory));
        }
        return;
    }
    unsafe {
        let _ = EmptyClipboard();
        // CF_UNICODETEXT is a stable Win32 clipboard format identifier (13).
        if SetClipboardData(13, Some(HANDLE(memory.0))).is_err() {
            let _ = GlobalFree(Some(memory));
        }
        let _ = CloseClipboard();
    }
}

unsafe fn jump_to_percent(hwnd: HWND, value: &str) -> bool {
    let Ok(percent) = value.trim().trim_end_matches('%').trim().parse::<f32>() else {
        return false;
    };
    if !(0.0..=100.0).contains(&percent) {
        return false;
    }
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        if state.offsets_dirty {
            rebuild_offsets(state);
        }
        let target_chars = (state.total_text_chars as f32 * percent / 100.0).round() as usize;
        let paragraph = state
            .text_prefix_chars
            .partition_point(|value| *value <= target_chars)
            .saturating_sub(1)
            .min(state.paragraphs.len().saturating_sub(1));
        let start = state.text_prefix_chars.get(paragraph).copied().unwrap_or(0);
        let end = state
            .text_prefix_chars
            .get(paragraph + 1)
            .copied()
            .unwrap_or(start);
        let ratio = if end > start {
            (target_chars.saturating_sub(start)) as f32 / (end - start) as f32
        } else {
            0.0
        };
        let base = state.offsets.get(paragraph).copied().unwrap_or(0.0);
        state.scroll_y = base
            + state
                .paragraphs
                .get(paragraph)
                .map(|item| item.height)
                .unwrap_or(0.0)
                * ratio;
        let total_height = state.offsets.last().copied().unwrap_or(0.0)
            + state.config.margin_top
            + state.config.margin_bottom;
        state.scroll_y = state
            .scroll_y
            .clamp(0.0, (total_height - state.viewport_height).max(0.0));
        mark_reading_activity(state);
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
    true
}

unsafe fn find_next(hwnd: HWND, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return false;
    }
    let needle: Vec<u16> = query
        .encode_utf16()
        .map(|value| {
            if (b'A' as u16..=b'Z' as u16).contains(&value) {
                value + 32
            } else {
                value
            }
        })
        .collect();
    let found = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return false;
        };
        if state.paragraphs.is_empty() {
            return false;
        }
        if state.offsets_dirty {
            rebuild_offsets(state);
        }
        if state.search_query != query {
            state.search_query = query.to_owned();
            let logical = (state.scroll_y - state.config.margin_top).max(0.0);
            state.search_paragraph = state
                .offsets
                .partition_point(|offset| *offset <= logical)
                .saturating_sub(1)
                .min(state.paragraphs.len() - 1);
            state.search_offset = 0;
        }
        let count = state.paragraphs.len();
        for step in 0..=count {
            let paragraph = (state.search_paragraph + step) % count;
            let source = &state.paragraphs[paragraph].source;
            let lowered: Vec<u16> = source
                .encode_utf16()
                .map(|value| {
                    if (b'A' as u16..=b'Z' as u16).contains(&value) {
                        value + 32
                    } else {
                        value
                    }
                })
                .collect();
            let start_utf16 = if step == 0 { state.search_offset } else { 0 };
            if let Some(relative) = lowered
                .get(start_utf16.min(lowered.len())..)
                .and_then(|text| {
                    text.windows(needle.len())
                        .position(|window| window == needle.as_slice())
                })
            {
                let start = start_utf16 + relative;
                let end = start + needle.len();
                state.selection = Some(TextSelection {
                    anchor_paragraph: paragraph,
                    anchor: start,
                    focus_paragraph: paragraph,
                    focus: end,
                });
                state.search_paragraph = paragraph;
                state.search_offset = end;
                state.scroll_y = state.offsets.get(paragraph).copied().unwrap_or(0.0);
                mark_reading_activity(state);
                return true;
            }
        }
        false
    });
    if found {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
    found
}

unsafe fn find_previous(hwnd: HWND, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return false;
    }
    let needle: Vec<u16> = query
        .encode_utf16()
        .map(|value| {
            if (b'A' as u16..=b'Z' as u16).contains(&value) {
                value + 32
            } else {
                value
            }
        })
        .collect();
    let found = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return false;
        };
        if state.paragraphs.is_empty() {
            return false;
        }
        if state.offsets_dirty {
            rebuild_offsets(state);
        }
        let current_paragraph = state
            .selection
            .map(|item| item.start().0)
            .unwrap_or_else(|| {
                let logical = (state.scroll_y - state.config.margin_top).max(0.0);
                state
                    .offsets
                    .partition_point(|offset| *offset <= logical)
                    .saturating_sub(1)
                    .min(state.paragraphs.len() - 1)
            });
        let current_offset = state
            .selection
            .filter(|_| state.search_query == query)
            .map(|item| item.start().1)
            .unwrap_or(usize::MAX);
        state.search_query = query.to_owned();
        let count = state.paragraphs.len();
        for step in 0..=count {
            let paragraph = (current_paragraph + count - (step % count)) % count;
            let source: Vec<u16> = state.paragraphs[paragraph]
                .source
                .encode_utf16()
                .map(|value| {
                    if (b'A' as u16..=b'Z' as u16).contains(&value) {
                        value + 32
                    } else {
                        value
                    }
                })
                .collect();
            let limit = if step == 0 {
                current_offset.min(source.len())
            } else {
                source.len()
            };
            if let Some(start) = source[..limit]
                .windows(needle.len())
                .rposition(|window| window == needle.as_slice())
            {
                state.selection = Some(TextSelection {
                    anchor_paragraph: paragraph,
                    anchor: start,
                    focus_paragraph: paragraph,
                    focus: start + needle.len(),
                });
                state.search_paragraph = paragraph;
                state.search_offset = start + needle.len();
                state.scroll_y = state.offsets.get(paragraph).copied().unwrap_or(0.0);
                mark_reading_activity(state);
                return true;
            }
        }
        false
    });
    if found {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
    found
}

unsafe fn open_input_dialog(main: HWND, kind: InputDialogKind) {
    if INPUT_CONTEXT.with(|slot| slot.borrow().is_some()) {
        return;
    }
    INPUT_CONTEXT.with(|slot| *slot.borrow_mut() = Some(InputDialogContext { main, kind }));
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let mut client = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        let _ = GetClientRect(main, &mut client);
        let _ = ClientToScreen(main, &mut origin);
    }
    let content_left = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| if state.show_toc { TOC_WIDTH as i32 } else { 0 })
            .unwrap_or(0)
    });
    let content_width = (client.right - client.left - content_left).max(180);
    let content_height = STATE
        .with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|state| state.viewport_height as i32)
                .unwrap_or(client.bottom - client.top)
        })
        .max(100);
    let (title, preferred_width) = match kind {
        InputDialogKind::Search => ("搜索", 460),
        InputDialogKind::Progress => ("跳转到阅读进度", 340),
    };
    let width = preferred_width.min(content_width);
    let height = 128.min(content_height);
    let x = origin.x + content_left + (content_width - width) / 2;
    let y = origin.y + (content_height - height) / 2;
    let title = wide_null(title);
    if unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("MoreadInputWindow"),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            width,
            height,
            Some(main),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    }
    .is_err()
    {
        INPUT_CONTEXT.with(|slot| *slot.borrow_mut() = None);
    }
}

unsafe extern "system" fn input_dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        windows::Win32::UI::WindowsAndMessaging::WM_CREATE => {
            let kind = INPUT_CONTEXT.with(|slot| slot.borrow().as_ref().map(|item| item.kind));
            let mut rect = RECT::default();
            unsafe {
                let _ = GetClientRect(window, &mut rect);
            }
            let width = (rect.right - rect.left).max(160);
            let (label, initial) = match kind {
                Some(InputDialogKind::Search) => (
                    "搜索正文",
                    STATE.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|s| s.search_query.clone())
                            .unwrap_or_default()
                    }),
                ),
                _ => ("输入百分比（0–100）", String::new()),
            };
            unsafe {
                let _ = create_control(
                    window,
                    w!("STATIC"),
                    label,
                    WS_CHILD | WS_VISIBLE,
                    12,
                    10,
                    width - 24,
                    20,
                    0,
                );
                let button_space = if matches!(kind, Some(InputDialogKind::Search)) {
                    184
                } else {
                    98
                };
                if let Ok(edit) = create_control(
                    window,
                    w!("EDIT"),
                    &initial,
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            ES_AUTOHSCROLL as u32,
                        ),
                    12,
                    32,
                    width - button_space - 12,
                    27,
                    3201,
                ) {
                    let _ = SetFocus(Some(edit));
                }
                if matches!(kind, Some(InputDialogKind::Search)) {
                    let _ = create_control(
                        window,
                        w!("BUTTON"),
                        "上一个",
                        WS_CHILD | WS_VISIBLE,
                        width - 184,
                        31,
                        80,
                        29,
                        2,
                    );
                    let _ = create_control(
                        window,
                        w!("BUTTON"),
                        "下一个",
                        WS_CHILD | WS_VISIBLE,
                        width - 98,
                        31,
                        86,
                        29,
                        1,
                    );
                } else {
                    let _ = create_control(
                        window,
                        w!("BUTTON"),
                        "跳转",
                        WS_CHILD | WS_VISIBLE,
                        width - 98,
                        31,
                        86,
                        29,
                        1,
                    );
                }
                let _ = create_control(
                    window,
                    w!("STATIC"),
                    "",
                    WS_CHILD | WS_VISIBLE,
                    12,
                    67,
                    width - 24,
                    20,
                    3202,
                );
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            if matches!(wparam.0 & 0xffff, 1 | 2) {
                let command = wparam.0 & 0xffff;
                let value = unsafe { control_text(window, 3201) };
                let context = INPUT_CONTEXT
                    .with(|slot| slot.borrow().as_ref().map(|item| (item.main, item.kind)));
                if let Some((main, kind)) = context {
                    let ok = match kind {
                        InputDialogKind::Search if command == 2 => unsafe {
                            find_previous(main, &value)
                        },
                        InputDialogKind::Search => unsafe { find_next(main, &value) },
                        InputDialogKind::Progress => unsafe { jump_to_percent(main, &value) },
                    };
                    if matches!(kind, InputDialogKind::Progress) && ok {
                        unsafe {
                            let _ = DestroyWindow(window);
                        }
                    } else if !ok {
                        if let Ok(status) = unsafe { GetDlgItem(Some(window), 3202) } {
                            let text = wide_null(if matches!(kind, InputDialogKind::Search) {
                                "未找到匹配内容"
                            } else {
                                "请输入 0 到 100 之间的数字"
                            });
                            unsafe {
                                let _ = SetWindowTextW(status, PCWSTR(text.as_ptr()));
                            }
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            INPUT_CONTEXT.with(|slot| *slot.borrow_mut() = None);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe extern "system" fn stats_dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut paint_struct = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut paint_struct) };
            let summary =
                STATS_CONTEXT.with(|slot| slot.borrow().as_ref().cloned().unwrap_or_default());
            let mut rect = RECT::default();
            unsafe {
                let _ = GetClientRect(window, &mut rect);
            }
            let text = wide_null(&summary);
            unsafe {
                let font = stats_font();
                let previous = if font != 0 {
                    SelectObject(dc, HGDIOBJ(font as *mut core::ffi::c_void))
                } else {
                    HGDIOBJ::default()
                };
                SetBkMode(dc, TRANSPARENT);
                let mut text = text;
                let _ = DrawTextW(
                    dc,
                    &mut text,
                    &mut rect,
                    DT_CENTER | DT_VCENTER | DT_WORDBREAK,
                );
                if font != 0 {
                    SelectObject(dc, previous);
                }
                let _ = EndPaint(window, &paint_struct);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 == 0x1b || wparam.0 == 0x0d {
                unsafe {
                    let _ = DestroyWindow(window);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            STATS_CONTEXT.with(|slot| *slot.borrow_mut() = None);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe fn open_stats_dialog(main: HWND, summary: &str) {
    STATS_CONTEXT.with(|slot| *slot.borrow_mut() = Some(summary.to_owned()));
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let mut client = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        let _ = GetClientRect(main, &mut client);
        let _ = ClientToScreen(main, &mut origin);
    }
    let content_left = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| if state.show_toc { TOC_WIDTH as i32 } else { 0 })
            .unwrap_or(0)
    });
    let content_width = (client.right - client.left - content_left).max(180);
    let content_height = STATE
        .with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|state| state.viewport_height as i32)
                .unwrap_or(client.bottom - client.top)
        })
        .max(100);
    let (text_width, text_height) =
        measure_stats_text(summary, (content_width - 72).clamp(160, 480));
    let width = (text_width + 72).clamp(200, content_width);
    let height = (text_height + 76).clamp(110, content_height);
    let x = origin.x + content_left + (content_width - width) / 2;
    let y = origin.y + (content_height - height) / 2;
    let title = wide_null("阅读统计");
    if let Ok(window) = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("MoreadStatsWindow"),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            width,
            height,
            Some(main),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    } {
        unsafe {
            let _ = SetFocus(Some(window));
        }
    } else {
        STATS_CONTEXT.with(|slot| *slot.borrow_mut() = None);
    }
}

#[allow(dead_code)]
unsafe fn open_footnote_popup(main: HWND, text: String) {
    if text.trim().is_empty() {
        return;
    }
    FOOTNOTE_CONTEXT.with(|slot| *slot.borrow_mut() = Some(FootnoteContext { text }));
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let mut client = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        let _ = GetClientRect(main, &mut client);
        let _ = ClientToScreen(main, &mut origin);
    }
    let content_left = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| if state.show_toc { TOC_WIDTH as i32 } else { 0 })
            .unwrap_or(0)
    });
    let content_width = (client.right - content_left).max(240);
    let width = content_width.min(520);
    let height = (client.bottom - client.top).clamp(150, 300);
    let x = origin.x + content_left + (content_width - width) / 2;
    let y = origin.y + ((client.bottom - client.top - height) / 2).max(0);
    if unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("MoreadFootnoteWindow"),
            w!("脚注"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            width,
            height,
            Some(main),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    }
    .is_err()
    {
        FOOTNOTE_CONTEXT.with(|slot| *slot.borrow_mut() = None);
    }
}

unsafe extern "system" fn footnote_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        windows::Win32::UI::WindowsAndMessaging::WM_CREATE => {
            let text = FOOTNOTE_CONTEXT.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|context| context.text.clone())
                    .unwrap_or_default()
            });
            let mut rect = RECT::default();
            unsafe {
                let _ = GetClientRect(window, &mut rect);
            }
            unsafe {
                if let Ok(edit) = create_control(
                    window,
                    w!("EDIT"),
                    &text,
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_VSCROLL
                        | WS_BORDER
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32,
                        ),
                    10,
                    10,
                    (rect.right - 20).max(80),
                    (rect.bottom - 20).max(50),
                    4101,
                ) {
                    let font = ui_font();
                    if font != 0 {
                        let _ = SendMessageW(edit, WM_SETFONT, Some(WPARAM(font)), Some(LPARAM(1)));
                    }
                    let _ = SetFocus(Some(edit));
                }
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if let Ok(edit) = unsafe { GetDlgItem(Some(window), 4101) } {
                let width = (lparam.0 & 0xffff) as i32;
                let height = ((lparam.0 >> 16) & 0xffff) as i32;
                unsafe {
                    let _ = SetWindowPos(
                        edit,
                        None,
                        10,
                        10,
                        (width - 20).max(80),
                        (height - 20).max(50),
                        SWP_NOZORDER,
                    );
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == 0x1b || wparam.0 == 0x0d => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            FOOTNOTE_CONTEXT.with(|slot| *slot.borrow_mut() = None);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

unsafe fn refresh_annotation_manager(window: HWND) {
    let query = unsafe { control_text(window, 4201) }.to_lowercase();
    let Some(list) = (unsafe { GetDlgItem(Some(window), 4202) }).ok() else {
        return;
    };
    unsafe {
        let _ = SendMessageW(list, LB_RESETCONTENT, None, None);
    }
    let (indices, labels) = STATE.with(|slot| {
        let binding = slot.borrow();
        let Some(state) = binding.as_ref() else {
            return (Vec::new(), Vec::new());
        };
        let key = book_key(state);
        let mut indices = Vec::new();
        let mut labels = Vec::new();
        for (index, item) in state.notes.annotations.iter().enumerate() {
            if key.as_ref().is_some_and(|key| &item.book != key) {
                continue;
            }
            let haystack = format!("{}\n{}\n{}", item.chapter, item.text, item.note).to_lowercase();
            if !query.trim().is_empty() && !haystack.contains(query.trim()) {
                continue;
            }
            indices.push(index);
            let note = if item.note.trim().is_empty() {
                "仅划线"
            } else {
                item.note.trim()
            };
            let quote = item.text.split_whitespace().collect::<Vec<_>>().join(" ");
            let quote = if quote.chars().count() > 34 {
                quote.chars().take(33).collect::<String>() + "…"
            } else {
                quote
            };
            labels.push(format!("{}　{}　｜　{}", item.chapter, note, quote));
        }
        (indices, labels)
    });
    for label in labels {
        let wide = wide_null(&label);
        unsafe {
            let _ = SendMessageW(
                list,
                LB_ADDSTRING,
                None,
                Some(LPARAM(wide.as_ptr() as isize)),
            );
        }
    }
    ANNOTATION_MANAGER_CONTEXT.with(|slot| {
        if let Some(context) = slot.borrow_mut().as_mut() {
            context.indices = indices;
        }
    });
}

fn selected_managed_annotation(window: HWND) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), 4202) }.ok()?;
    let selected = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    if selected < 0 {
        return None;
    }
    ANNOTATION_MANAGER_CONTEXT.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|context| context.indices.get(selected as usize).copied())
    })
}

unsafe fn export_current_annotations(hwnd: HWND) {
    let (title, items) = STATE.with(|slot| {
        let binding = slot.borrow();
        let Some(state) = binding.as_ref() else {
            return (String::new(), Vec::new());
        };
        let key = book_key(state);
        (
            state.title.clone(),
            state
                .notes
                .annotations
                .iter()
                .filter(|item| key.as_ref().is_some_and(|key| &item.book == key))
                .cloned()
                .collect::<Vec<_>>(),
        )
    });
    if items.is_empty() {
        return;
    }
    let directory = storage::backend_dir().join("exports");
    let _ = std::fs::create_dir_all(&directory);
    let mut markdown = format!("# {}：批注\n\n", title);
    let mut html = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>{}</title><style>body{{max-width:860px;margin:40px auto;font:16px/1.8 SimSun,serif}}blockquote{{border-left:3px solid #5898df;padding-left:14px;color:#444}}section{{margin:28px 0}}</style><h1>{}：批注</h1>",
        html_escape(&title),
        html_escape(&title)
    );
    for item in &items {
        markdown.push_str(&format!(
            "## {}\n\n> {}\n\n{}\n\n",
            item.chapter,
            item.text.replace('\n', "\n> "),
            item.note
        ));
        html.push_str(&format!(
            "<section><h2>{}</h2><blockquote>{}</blockquote><p>{}</p></section>",
            html_escape(&item.chapter),
            html_escape(&item.text),
            html_escape(&item.note)
        ));
    }
    let md_path = directory.join("annotations.md");
    let html_path = directory.join("annotations.html");
    let json_path = directory.join("annotations.json");
    let _ = std::fs::write(&md_path, markdown);
    let _ = std::fs::write(&html_path, html);
    if let Ok(json) = serde_json::to_string_pretty(&items) {
        let _ = std::fs::write(&json_path, json);
    }
    let message = wide_null(&format!("已导出到：\n{}", directory.display()));
    unsafe {
        MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("导出批注"), MB_OK);
    }
}

unsafe fn import_annotations(hwnd: HWND) {
    let Some(path) = (unsafe { choose_annotation_json(hwnd) }) else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut imported) = serde_json::from_str::<Vec<Annotation>>(&text) else {
        unsafe {
            MessageBoxW(
                Some(hwnd),
                w!("该文件不是摸读批注 JSON。"),
                w!("导入失败"),
                MB_OK | MB_ICONERROR,
            );
        }
        return;
    };
    let count = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return 0;
        };
        let current_book = book_key(state);
        let mut added = 0;
        for mut item in imported.drain(..) {
            if let Some(book) = current_book.as_ref() {
                item.book = book.clone();
                item.book_title = state.title.clone();
            }
            let duplicate = state.notes.annotations.iter().any(|existing| {
                existing.book == item.book
                    && existing.paragraph == item.paragraph
                    && existing.start == item.start
                    && existing.end == item.end
                    && existing.note == item.note
                    && existing.text == item.text
            });
            if !duplicate {
                state.notes.annotations.push(item);
                added += 1;
            }
        }
        if added > 0 {
            state.notes.save();
        }
        added
    });
    unsafe {
        refresh_annotation_manager(hwnd);
    }
    let message = wide_null(&format!("已导入 {count} 条新批注。"));
    unsafe {
        MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("导入批注"), MB_OK);
    }
}

unsafe fn open_annotation_manager(main: HWND) {
    if ANNOTATION_MANAGER_CONTEXT.with(|slot| slot.borrow().is_some()) {
        return;
    }
    ANNOTATION_MANAGER_CONTEXT.with(|slot| {
        *slot.borrow_mut() = Some(AnnotationManagerContext {
            main,
            indices: Vec::new(),
        })
    });
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        let _ = GetClientRect(main, &mut rect);
        let _ = ClientToScreen(main, &mut origin);
    }
    let width = (rect.right - rect.left).clamp(520, 820);
    let height = (rect.bottom - rect.top).clamp(360, 620);
    if unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("MoreadAnnotationManager"),
            w!("批注管理"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            origin.x + ((rect.right - width) / 2).max(0),
            origin.y + ((rect.bottom - height) / 2).max(0),
            width,
            height,
            Some(main),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    }
    .is_err()
    {
        ANNOTATION_MANAGER_CONTEXT.with(|slot| *slot.borrow_mut() = None);
    }
}

unsafe extern "system" fn annotation_manager_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        windows::Win32::UI::WindowsAndMessaging::WM_CREATE => {
            let mut rect = RECT::default();
            unsafe {
                let _ = GetClientRect(window, &mut rect);
            }
            let width = (rect.right - rect.left).max(400);
            let height = (rect.bottom - rect.top).max(260);
            unsafe {
                let _ = create_control(
                    window,
                    w!("EDIT"),
                    "",
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            ES_AUTOHSCROLL as u32,
                        ),
                    12,
                    12,
                    width - 112,
                    28,
                    4201,
                );
                let _ = create_control(
                    window,
                    w!("BUTTON"),
                    "搜索",
                    WS_CHILD | WS_VISIBLE,
                    width - 92,
                    12,
                    80,
                    28,
                    1,
                );
                let _ = create_control(
                    window,
                    w!("LISTBOX"),
                    "",
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
                        ),
                    12,
                    50,
                    width - 24,
                    height - 104,
                    4202,
                );
                for (label, x, id) in [
                    ("跳转", 12, 2),
                    ("修改", 90, 3),
                    ("删除", 168, 4),
                    ("导入", 246, 6),
                    ("导出", 324, 5),
                ] {
                    let _ = create_control(
                        window,
                        w!("BUTTON"),
                        label,
                        WS_CHILD | WS_VISIBLE,
                        x,
                        height - 44,
                        72,
                        28,
                        id,
                    );
                }
                refresh_annotation_manager(window);
            }
            LRESULT(0)
        }
        WM_SIZE => {
            let width = (lparam.0 & 0xffff) as i32;
            let height = ((lparam.0 >> 16) & 0xffff) as i32;
            unsafe {
                if let Ok(edit) = GetDlgItem(Some(window), 4201) {
                    let _ =
                        SetWindowPos(edit, None, 12, 12, (width - 112).max(100), 28, SWP_NOZORDER);
                }
                if let Ok(button) = GetDlgItem(Some(window), 1) {
                    let _ = SetWindowPos(button, None, width - 92, 12, 80, 28, SWP_NOZORDER);
                }
                if let Ok(list) = GetDlgItem(Some(window), 4202) {
                    let _ = SetWindowPos(
                        list,
                        None,
                        12,
                        50,
                        (width - 24).max(100),
                        (height - 104).max(80),
                        SWP_NOZORDER,
                    );
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xffff {
                1 => unsafe {
                    refresh_annotation_manager(window);
                },
                2 => {
                    if let Some(index) = selected_managed_annotation(window) {
                        let main = ANNOTATION_MANAGER_CONTEXT
                            .with(|slot| slot.borrow().as_ref().map(|context| context.main));
                        if let Some(main) = main {
                            STATE.with(|slot| {
                                if let Some(state) = slot.borrow_mut().as_mut()
                                    && let Some(paragraph) = state
                                        .notes
                                        .annotations
                                        .get(index)
                                        .map(|item| item.paragraph)
                                {
                                    align_to_chapter_paragraph(state, paragraph);
                                }
                            });
                            unsafe {
                                let _ = InvalidateRect(Some(main), None, false);
                                let _ = DestroyWindow(window);
                                let _ = SetForegroundWindow(main);
                            }
                        }
                    }
                }
                3 => {
                    if let Some(index) = selected_managed_annotation(window) {
                        let main = ANNOTATION_MANAGER_CONTEXT
                            .with(|slot| slot.borrow().as_ref().map(|context| context.main));
                        let selection = STATE.with(|slot| {
                            slot.borrow()
                                .as_ref()
                                .and_then(|state| state.notes.annotations.get(index))
                                .map(|item| {
                                    let last = item
                                        .spans
                                        .last()
                                        .map(|span| (span.paragraph, span.end))
                                        .unwrap_or((item.paragraph, item.end));
                                    TextSelection {
                                        anchor_paragraph: item.paragraph,
                                        anchor: item.start,
                                        focus_paragraph: last.0,
                                        focus: last.1,
                                    }
                                })
                        });
                        if let (Some(main), Some(selection)) = (main, selection) {
                            unsafe {
                                let _ = DestroyWindow(window);
                                open_annotation_dialog(main, selection, Some(index));
                            }
                        }
                    }
                }
                4 => {
                    if let Some(index) = selected_managed_annotation(window) {
                        STATE.with(|slot| {
                            if let Some(state) = slot.borrow_mut().as_mut() {
                                if index < state.notes.annotations.len() {
                                    state.notes.annotations.remove(index);
                                    state.notes.save();
                                }
                            }
                        });
                        unsafe {
                            refresh_annotation_manager(window);
                        }
                    }
                }
                5 => unsafe {
                    export_current_annotations(window);
                },
                6 => unsafe {
                    import_annotations(window);
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            ANNOTATION_MANAGER_CONTEXT.with(|slot| *slot.borrow_mut() = None);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe fn open_annotation_dialog(main: HWND, selection: TextSelection, edit_index: Option<usize>) {
    if ANNOTATION_CONTEXT.with(|slot| slot.borrow().is_some()) {
        return;
    }
    ANNOTATION_CONTEXT.with(|slot| {
        *slot.borrow_mut() = Some(AnnotationDialogContext {
            main,
            selection,
            edit_index,
        })
    });
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let mut client = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        let _ = GetClientRect(main, &mut client);
        let _ = ClientToScreen(main, &mut origin);
    }
    let content_left = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| if state.show_toc { TOC_WIDTH as i32 } else { 0 })
            .unwrap_or(0)
    });
    let content_width = (client.right - client.left - content_left).max(1);
    let content_height = (client.bottom - client.top).max(1);
    let dialog_width = content_width.min(410);
    let dialog_height = content_height.min(225);
    let dialog_x = origin.x + content_left + (content_width - dialog_width) / 2;
    let dialog_y = origin.y + (content_height - dialog_height) / 2;
    unsafe {
        let _ = SendMessageW(main, 0x000A, Some(WPARAM(0)), Some(LPARAM(0)));
    }
    let title = if edit_index.is_some() {
        w!("修改批注")
    } else {
        w!("添加批注")
    };
    if unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("MoreadAnnotationWindow"),
            title,
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            dialog_x,
            dialog_y,
            dialog_width,
            dialog_height,
            Some(main),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    }
    .is_err()
    {
        unsafe {
            let _ = SendMessageW(main, 0x000A, Some(WPARAM(1)), Some(LPARAM(0)));
        }
        ANNOTATION_CONTEXT.with(|slot| *slot.borrow_mut() = None);
    }
}

unsafe extern "system" fn annotation_dialog_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        windows::Win32::UI::WindowsAndMessaging::WM_CREATE => {
            let context = ANNOTATION_CONTEXT.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|item| (item.selection, item.edit_index))
            });
            let (preview, initial_note) = context
                .map(|(selection, edit_index)| {
                    STATE.with(|slot| {
                        let binding = slot.borrow();
                        let Some(state) = binding.as_ref() else {
                            return (String::new(), String::new());
                        };
                        if let Some(index) = edit_index
                            && let Some(annotation) = state.notes.annotations.get(index)
                        {
                            (annotation.text.clone(), annotation.note.clone())
                        } else {
                            (selected_text(state, selection), String::new())
                        }
                    })
                })
                .unwrap_or_default();
            let mut client = RECT::default();
            unsafe {
                let _ = GetClientRect(window, &mut client);
            }
            let width = (client.right - client.left).max(120);
            let height = (client.bottom - client.top).max(90);
            let button_y = (height - 42).max(48);
            let preview_height = if height >= 150 { 44 } else { 26 };
            let note_label_y = 32 + preview_height;
            let note_edit_y = note_label_y + 20;
            let edit_height = (button_y - note_edit_y - 6).max(22);
            unsafe {
                let _ = create_control(
                    window,
                    w!("STATIC"),
                    "选中的原文",
                    WS_CHILD | WS_VISIBLE,
                    12,
                    7,
                    (width - 24).max(80),
                    20,
                    0,
                );
                let _ = create_control(
                    window,
                    w!("EDIT"),
                    &preview,
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            (ES_MULTILINE | ES_READONLY) as u32,
                        ),
                    12,
                    27,
                    (width - 24).max(80),
                    preview_height,
                    2100,
                );
                let _ = create_control(
                    window,
                    w!("STATIC"),
                    "批注内容",
                    WS_CHILD | WS_VISIBLE,
                    12,
                    note_label_y,
                    (width - 24).max(80),
                    20,
                    0,
                );
                let _ = create_control(
                    window,
                    w!("EDIT"),
                    &initial_note,
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            (ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32,
                        ),
                    12,
                    note_edit_y,
                    (width - 24).max(80),
                    edit_height,
                    2101,
                );
                let _ = create_control(
                    window,
                    w!("BUTTON"),
                    "确定",
                    WS_CHILD | WS_VISIBLE,
                    (width - 176).max(4),
                    button_y,
                    78,
                    28,
                    1,
                );
                let _ = create_control(
                    window,
                    w!("BUTTON"),
                    "取消",
                    WS_CHILD | WS_VISIBLE,
                    (width - 90).max(84),
                    button_y,
                    78,
                    28,
                    2,
                );
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xffff {
                1 => {
                    let note = unsafe { control_text(window, 2101) };
                    let context = ANNOTATION_CONTEXT.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|item| (item.selection, item.edit_index))
                    });
                    if let Some((selection, edit_index)) = context {
                        if let Some(index) = edit_index {
                            unsafe {
                                update_annotation_note(index, note);
                            }
                        } else {
                            unsafe {
                                commit_annotation(selection, note);
                            }
                        }
                    }
                    unsafe {
                        let _ = DestroyWindow(window);
                    }
                }
                2 => unsafe {
                    let _ = DestroyWindow(window);
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let main = ANNOTATION_CONTEXT.with(|slot| slot.borrow().as_ref().map(|item| item.main));
            ANNOTATION_CONTEXT.with(|slot| *slot.borrow_mut() = None);
            if let Some(main) = main {
                unsafe {
                    let _ = SendMessageW(main, 0x000A, Some(WPARAM(1)), Some(LPARAM(0)));
                    let _ = SetForegroundWindow(main);
                    let _ = InvalidateRect(Some(main), None, false);
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe fn show_text_context_menu(hwnd: HWND, x: i32, y: i32) {
    unsafe {
        dismiss_annotation_tooltip();
    }
    let (mode, selection, annotation) = STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return (false, None, None);
        };
        (
            state.annotation_mode,
            state.selection.filter(|item| !item.is_empty()),
            annotation_at(state, x, y),
        )
    });
    if !mode || (selection.is_none() && annotation.is_none()) {
        return;
    }
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };
    unsafe {
        if selection.is_some() {
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("批注…"));
            let _ = AppendMenuW(menu, MF_STRING, 6, w!("划线"));
            let _ = AppendMenuW(menu, MF_STRING, 5, w!("复制"));
            let _ = AppendMenuW(menu, MF_STRING, 2, w!("书签"));
        }
        if annotation.is_some() {
            if selection.is_some() {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, w!(""));
            }
            let _ = AppendMenuW(menu, MF_STRING, 3, w!("修改批注…"));
            let _ = AppendMenuW(menu, MF_STRING, 4, w!("删除批注"));
        }
        let mut point = POINT { x, y };
        let _ = ClientToScreen(hwnd, &mut point);
        let command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
        .0 as usize;
        let _ = DestroyMenu(menu);
        match command {
            1 => {
                if let Some(selection) = selection {
                    open_annotation_dialog(hwnd, selection, None);
                }
            }
            2 => add_bookmark(hwnd, selection),
            5 => {
                if let Some(selection) = selection {
                    copy_selection_to_clipboard(hwnd, selection);
                }
            }
            6 => {
                if let Some(selection) = selection {
                    commit_underline(selection);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            3 => {
                if let Some(index) = annotation {
                    let selection = STATE.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .and_then(|state| state.notes.annotations.get(index))
                            .map(|item| {
                                let last = item
                                    .spans
                                    .last()
                                    .map(|span| (span.paragraph, span.end))
                                    .unwrap_or((item.paragraph, item.end));
                                TextSelection {
                                    anchor_paragraph: item.paragraph,
                                    anchor: item.start,
                                    focus_paragraph: last.0,
                                    focus: last.1,
                                }
                            })
                    });
                    if let Some(selection) = selection {
                        open_annotation_dialog(hwnd, selection, Some(index));
                    }
                }
            }
            4 => {
                if let Some(index) = annotation {
                    STATE.with(|slot| {
                        if let Some(state) = slot.borrow_mut().as_mut() {
                            if index < state.notes.annotations.len() {
                                state.notes.annotations.remove(index);
                                state.notes.save();
                            }
                            state.hover_annotation = None;
                            if let Some(tooltip) = state.tooltip.take() {
                                let _ = DestroyWindow(tooltip);
                            }
                        }
                    });
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            _ => {}
        }
    }
}

unsafe fn jump_to_menu_chapter(hwnd: HWND, chapter_index: usize) {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut()
            && let Some(paragraph) = state
                .chapters
                .get(chapter_index)
                .map(|chapter| chapter.paragraph)
        {
            align_to_chapter_paragraph(state, paragraph);
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn create_control(
    parent: HWND,
    class: PCWSTR,
    text_value: &str,
    style: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    id: isize,
) -> Result<HWND> {
    let text_value = wide_null(text_value);
    let module = unsafe { GetModuleHandleW(None)? };
    unsafe {
        let control = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            PCWSTR(text_value.as_ptr()),
            style,
            x,
            y,
            width,
            height,
            Some(parent),
            if id == 0 {
                None
            } else {
                Some(windows::Win32::UI::WindowsAndMessaging::HMENU(
                    id as *mut core::ffi::c_void,
                ))
            },
            Some(HINSTANCE(module.0)),
            None,
        )?;
        let font = ui_font();
        if font != 0 {
            let _ = SendMessageW(control, WM_SETFONT, Some(WPARAM(font)), Some(LPARAM(1)));
        }
        Ok(control)
    }
}

fn ui_font() -> usize {
    static FONT: OnceLock<usize> = OnceLock::new();
    *FONT.get_or_init(|| unsafe {
        let font = CreateFontW(
            -14,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("宋体"),
        );
        font.0 as usize
    })
}

fn stats_font() -> usize {
    static FONT: OnceLock<usize> = OnceLock::new();
    *FONT.get_or_init(|| unsafe {
        let font = CreateFontW(
            -18,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("宋体"),
        );
        font.0 as usize
    })
}

/// 用统计字体测量换行后的文本尺寸（像素），用于让弹窗贴合内容。
fn measure_stats_text(summary: &str, max_width: i32) -> (i32, i32) {
    let dc = unsafe { GetDC(None) };
    let mut text = wide_null(summary);
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: max_width.max(1),
        bottom: 0,
    };
    unsafe {
        let font = stats_font();
        let previous = SelectObject(dc, HGDIOBJ(font as *mut core::ffi::c_void));
        let _ = DrawTextW(dc, &mut text, &mut rect, DT_CALCRECT | DT_WORDBREAK);
        SelectObject(dc, previous);
        ReleaseDC(None, dc);
    }
    (
        (rect.right - rect.left).max(0),
        (rect.bottom - rect.top).max(0),
    )
}

unsafe fn edit(parent: HWND, label: &str, value: &str, y: i32, id: isize) -> Result<()> {
    unsafe {
        create_control(
            parent,
            w!("STATIC"),
            label,
            WS_CHILD | WS_VISIBLE,
            24,
            y + 3,
            180,
            24,
            0,
        )?;
        create_control(
            parent,
            w!("EDIT"),
            value,
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            215,
            y,
            245,
            27,
            id,
        )?;
    }
    Ok(())
}

unsafe fn populate_settings(window: HWND, kind: usize) -> Result<()> {
    let config = STATE.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|state| state.config.clone())
            .unwrap_or_default()
    });
    match kind {
        401 => unsafe {
            create_control(
                window,
                w!("STATIC"),
                "正文字体",
                WS_CHILD | WS_VISIBLE,
                24,
                27,
                135,
                24,
                0,
            )?;
            create_control(
                window,
                w!("EDIT"),
                &config.font_face,
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                170,
                24,
                180,
                27,
                1001,
            )?;
            create_control(
                window,
                w!("BUTTON"),
                "选择字体…",
                WS_CHILD | WS_VISIBLE,
                360,
                23,
                100,
                29,
                1020,
            )?;
            create_control(
                window,
                w!("STATIC"),
                "字号（像素）",
                WS_CHILD | WS_VISIBLE,
                24,
                63,
                135,
                24,
                0,
            )?;
            create_control(
                window,
                w!("EDIT"),
                &format!("{:.1}", config.font_size),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_BORDER
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                170,
                60,
                120,
                27,
                1002,
            )?;
            create_control(
                window,
                w!("STATIC"),
                &font_style_label(config.font_weight, config.font_italic),
                WS_CHILD | WS_VISIBLE,
                300,
                63,
                175,
                24,
                1025,
            )?;
            create_control(
                window,
                w!("STATIC"),
                "文字颜色",
                WS_CHILD | WS_VISIBLE,
                24,
                99,
                135,
                24,
                0,
            )?;
            create_control(
                window,
                w!("EDIT"),
                &format!("#{:06X}", config.text_color),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                170,
                96,
                120,
                27,
                1003,
            )?;
            create_control(
                window,
                w!("BUTTON"),
                "调色板…",
                WS_CHILD | WS_VISIBLE,
                300,
                95,
                75,
                29,
                1023,
            )?;
            create_control(
                window,
                w!("BUTTON"),
                "屏幕取色",
                WS_CHILD | WS_VISIBLE,
                385,
                95,
                90,
                29,
                1021,
            )?;
            create_control(
                window,
                w!("STATIC"),
                "背景颜色",
                WS_CHILD | WS_VISIBLE,
                24,
                135,
                135,
                24,
                0,
            )?;
            create_control(
                window,
                w!("EDIT"),
                &format!("#{:06X}", config.background_color),
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                170,
                132,
                120,
                27,
                1004,
            )?;
            create_control(
                window,
                w!("BUTTON"),
                "调色板…",
                WS_CHILD | WS_VISIBLE,
                300,
                131,
                75,
                29,
                1024,
            )?;
            create_control(
                window,
                w!("BUTTON"),
                "屏幕取色",
                WS_CHILD | WS_VISIBLE,
                385,
                131,
                90,
                29,
                1022,
            )?;
            edit(
                window,
                "行距（像素，可为负数）",
                &format!("{:.1}", config.line_gap),
                168,
                1005,
            )?;
            edit(
                window,
                "段距（像素）",
                &format!("{:.1}", config.paragraph_gap),
                204,
                1006,
            )?;
            edit(
                window,
                "左边距（像素）",
                &format!("{:.1}", config.margin_left),
                240,
                1007,
            )?;
            edit(
                window,
                "上边距（像素）",
                &format!("{:.1}", config.margin_top),
                276,
                1008,
            )?;
            edit(
                window,
                "右边距（像素）",
                &format!("{:.1}", config.margin_right),
                312,
                1009,
            )?;
            edit(
                window,
                "下边距（像素）",
                &format!("{:.1}", config.margin_bottom),
                348,
                1010,
            )?;
            create_control(
                window,
                w!("BUTTON"),
                "首行缩进",
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                215,
                386,
                95,
                25,
                1011,
            )?;
            if config.first_line_indent {
                let _ = CheckDlgButton(window, 1011, BST_CHECKED);
            }
            create_control(
                window,
                w!("BUTTON"),
                "Word wrap",
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                310,
                386,
                95,
                25,
                1012,
            )?;
            if config.word_wrap {
                let _ = CheckDlgButton(window, 1012, BST_CHECKED);
            }
            create_control(
                window,
                w!("BUTTON"),
                "压缩空行",
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                400,
                386,
                88,
                25,
                1013,
            )?;
            if config.compress_blank_lines {
                let _ = CheckDlgButton(window, 1013, BST_CHECKED);
            }
        },
        402 => unsafe {
            edit(
                window,
                "滚轮速度（0.05–4.0）",
                &format!("{:.2}", config.wheel_scale),
                34,
                1101,
            )?;
            create_control(
                window,
                w!("BUTTON"),
                "ESC 键隐藏窗口",
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                50,
                85,
                240,
                28,
                1102,
            )?;
            if config.escape_hides {
                let _ = CheckDlgButton(window, 1102, BST_CHECKED);
            }
            create_control(
                window,
                w!("BUTTON"),
                "鼠标左右键同时按住隐藏窗口",
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                50,
                120,
                300,
                28,
                1103,
            )?;
            if config.both_buttons_hide {
                let _ = CheckDlgButton(window, 1103, BST_CHECKED);
            }
            create_control(
                window,
                w!("BUTTON"),
                "隐藏任务栏图标（保留托盘图标）",
                WS_CHILD
                    | WS_VISIBLE
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                50,
                155,
                300,
                28,
                1104,
            )?;
            if config.hide_taskbar_icon {
                let _ = CheckDlgButton(window, 1104, BST_CHECKED);
            }
            create_control(
                window,
                w!("STATIC"),
                "隐藏后可单击 Windows 托盘中的“摸读 moread”图标恢复。",
                WS_CHILD | WS_VISIBLE,
                50,
                192,
                410,
                42,
                0,
            )?;
        },
        _ => unsafe {
            let keys = "F10　显示/隐藏目录\r\nF11　进入/退出全屏\r\nF12　显示/隐藏边框与导航\r\nESC　隐藏窗口\r\nCtrl + O　打开书籍\r\nCtrl + + / -　放大/缩小字体\r\n方向键　滚动正文\r\nCtrl + ← / →　上一章/下一章";
            create_control(
                window,
                w!("STATIC"),
                keys,
                WS_CHILD | WS_VISIBLE,
                32,
                28,
                400,
                260,
                0,
            )?;
        },
    }
    unsafe {
        let button_y = if kind == 401 {
            435
        } else if kind == 402 {
            245
        } else {
            215
        };
        create_control(
            window,
            w!("BUTTON"),
            "确定",
            WS_CHILD | WS_VISIBLE,
            280,
            button_y,
            82,
            30,
            1,
        )?;
        create_control(
            window,
            w!("BUTTON"),
            "取消",
            WS_CHILD | WS_VISIBLE,
            378,
            button_y,
            82,
            30,
            2,
        )?;
    }
    Ok(())
}

unsafe fn control_text(window: HWND, id: i32) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), id) }) else {
        return String::new();
    };
    let length = unsafe { GetWindowTextLengthW(control) };
    let mut value = vec![0u16; length.max(0) as usize + 1];
    unsafe {
        GetWindowTextW(control, &mut value);
    }
    String::from_utf16_lossy(&value[..length.max(0) as usize])
}

fn parse_color(value: &str, fallback: u32) -> u32 {
    u32::from_str_radix(value.trim().trim_start_matches('#'), 16)
        .ok()
        .filter(|value| *value <= 0x00ff_ffff)
        .unwrap_or(fallback)
}

unsafe fn commit_settings(window: HWND, kind: usize) {
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        if kind == 401 {
            let anchor = capture_layout_anchor(state);
            let face = unsafe { control_text(window, 1001) };
            if !face.trim().is_empty() {
                state.config.font_face = face;
            }
            state.config.font_size = unsafe { control_text(window, 1002) }
                .parse()
                .unwrap_or(state.config.font_size);
            let (weight, italic) = SETTINGS_CONTEXT.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|context| (context.preview_font_weight, context.preview_font_italic))
                    .unwrap_or((state.config.font_weight, state.config.font_italic))
            });
            state.config.font_weight = weight.clamp(100, 900);
            state.config.font_italic = italic;
            state.config.text_color = parse_color(
                &unsafe { control_text(window, 1003) },
                state.config.text_color,
            );
            state.config.background_color = parse_color(
                &unsafe { control_text(window, 1004) },
                state.config.background_color,
            );
            state.config.line_gap = unsafe { control_text(window, 1005) }
                .parse()
                .unwrap_or(state.config.line_gap);
            state.config.paragraph_gap = unsafe { control_text(window, 1006) }
                .parse()
                .unwrap_or(state.config.paragraph_gap);
            state.config.margin_left = unsafe { control_text(window, 1007) }
                .parse()
                .unwrap_or(state.config.margin_left);
            state.config.margin_top = unsafe { control_text(window, 1008) }
                .parse()
                .unwrap_or(state.config.margin_top);
            state.config.margin_right = unsafe { control_text(window, 1009) }
                .parse()
                .unwrap_or(state.config.margin_right);
            state.config.margin_bottom = unsafe { control_text(window, 1010) }
                .parse()
                .unwrap_or(state.config.margin_bottom);
            state.config.first_line_indent =
                unsafe { IsDlgButtonChecked(window, 1011) } == BST_CHECKED.0;
            state.config.word_wrap = unsafe { IsDlgButtonChecked(window, 1012) } == BST_CHECKED.0;
            state.config.compress_blank_lines =
                unsafe { IsDlgButtonChecked(window, 1013) } == BST_CHECKED.0;
            state.config.font_size = state.config.font_size.clamp(9.0, 72.0);
            state.config.line_gap = state.config.line_gap.clamp(-8.0, 40.0);
            state.config.paragraph_gap = state.config.paragraph_gap.clamp(0.0, 80.0);
            state.config.margin_left = state.config.margin_left.clamp(0.0, 500.0);
            state.config.margin_top = state.config.margin_top.clamp(0.0, 500.0);
            state.config.margin_right = state.config.margin_right.clamp(0.0, 500.0);
            state.config.margin_bottom = state.config.margin_bottom.clamp(0.0, 500.0);
            let _ = unsafe { apply_display_config(state) };
            if let Some(anchor) = anchor {
                restore_layout_anchor(state, anchor);
                state.layout_anchor = Some(anchor);
            }
        } else if kind == 402 {
            state.config.wheel_scale = unsafe { control_text(window, 1101) }
                .parse()
                .unwrap_or(state.config.wheel_scale)
                .clamp(0.05, 4.0);
            state.config.escape_hides =
                unsafe { IsDlgButtonChecked(window, 1102) } == BST_CHECKED.0;
            state.config.both_buttons_hide =
                unsafe { IsDlgButtonChecked(window, 1103) } == BST_CHECKED.0;
            state.config.hide_taskbar_icon =
                unsafe { IsDlgButtonChecked(window, 1104) } == BST_CHECKED.0;
        }
        let _ = state.config.save();
    });
    if kind == 401 {
        if let Some(main) =
            SETTINGS_CONTEXT.with(|slot| slot.borrow().as_ref().map(|context| context.main))
        {
            unsafe {
                begin_background_layout(main);
            }
        }
    }
}

fn colorref(rgb: u32) -> COLORREF {
    COLORREF((rgb & 0xff0000) >> 16 | (rgb & 0x00ff00) | (rgb & 0x0000ff) << 16)
}

fn rgb_from_colorref(value: COLORREF) -> u32 {
    (value.0 & 0xff) << 16 | (value.0 & 0xff00) | (value.0 >> 16 & 0xff)
}

unsafe fn update_color_preview(settings: HWND, edit_id: i32, rgb: u32) {
    SETTINGS_CONTEXT.with(|slot| {
        if let Some(context) = slot.borrow_mut().as_mut() {
            if edit_id == 1003 {
                context.preview_text_color = rgb;
            } else {
                context.preview_bg_color = rgb;
            }
        }
    });
    if let Ok(edit) = unsafe { GetDlgItem(Some(settings), edit_id) } {
        let value = wide_null(&format!("#{rgb:06X}"));
        unsafe {
            let _ = SetWindowTextW(edit, PCWSTR(value.as_ptr()));
            let _ = InvalidateRect(Some(edit), None, true);
        }
    }
}

unsafe fn finish_picker(overlay: HWND, cancelled: bool) {
    let context = PICKER_CONTEXT.with(|slot| slot.borrow_mut().take());
    unsafe {
        let _ = ReleaseCapture();
        let _ = ShowWindow(overlay, SW_HIDE);
        let _ = DwmFlush();
    }
    let color = if cancelled {
        None
    } else {
        thread::sleep(Duration::from_millis(20));
        let mut point = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut point);
        }
        let dc = unsafe { GetDC(None) };
        let value = unsafe { GetPixel(dc, point.x, point.y) };
        unsafe {
            ReleaseDC(None, dc);
        }
        (value.0 != 0xffff_ffff).then(|| rgb_from_colorref(value))
    };
    unsafe {
        let _ = DestroyWindow(overlay);
    }
    if let (Some(context), Some(color)) = (context, color) {
        unsafe {
            update_color_preview(context.settings, context.edit_id, color);
        }
        unsafe {
            let _ = SetForegroundWindow(context.settings);
        }
    }
}

unsafe extern "system" fn picker_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_SETCURSOR => {
            PICKER_CONTEXT.with(|slot| {
                if let Some(context) = slot.borrow().as_ref() {
                    unsafe {
                        SetCursor(Some(context.cursor));
                    }
                }
            });
            LRESULT(1)
        }
        WM_LBUTTONDOWN => {
            unsafe {
                finish_picker(window, false);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            unsafe {
                finish_picker(window, true);
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe fn open_picker(settings: HWND, edit_id: i32) {
    if PICKER_CONTEXT.with(|slot| slot.borrow().is_some()) {
        return;
    }
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let instance = HINSTANCE(module.0);
    let cursor = unsafe {
        LoadCursorW(Some(instance), PCWSTR(101usize as *const u16))
            .or_else(|_| LoadCursorW(None, IDC_CROSS))
    };
    let Ok(cursor) = cursor else {
        return;
    };
    PICKER_CONTEXT.with(|slot| {
        *slot.borrow_mut() = Some(PickerContext {
            settings,
            edit_id,
            cursor,
        })
    });
    let x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    let width = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
    let overlay = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            w!("MoreadPickerWindow"),
            w!(""),
            WS_POPUP,
            x,
            y,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )
    };
    let Ok(overlay) = overlay else {
        PICKER_CONTEXT.with(|slot| *slot.borrow_mut() = None);
        return;
    };
    unsafe {
        let _ = SetLayeredWindowAttributes(overlay, COLORREF(0), 1, LWA_ALPHA);
        let _ = ShowWindow(overlay, SW_SHOW);
        SetCapture(overlay);
        SetCursor(Some(cursor));
    }
}

fn font_style_label(weight: i32, italic: bool) -> String {
    let weight = if weight >= 700 { "粗体" } else { "常规" };
    if italic {
        format!("当前字形：{weight} 斜体")
    } else {
        format!("当前字形：{weight}")
    }
}

unsafe fn open_system_font_dialog(settings: HWND) {
    let face = unsafe { control_text(settings, 1001) };
    let size = unsafe { control_text(settings, 1002) }
        .parse::<f32>()
        .unwrap_or(20.0)
        .clamp(9.0, 72.0);
    let (weight, italic) = SETTINGS_CONTEXT.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|context| (context.preview_font_weight, context.preview_font_italic))
            .unwrap_or((400, false))
    });
    let dc = unsafe { GetDC(Some(settings)) };
    let dpi = unsafe { GetDeviceCaps(Some(dc), LOGPIXELSY) }.max(96) as f32;
    unsafe {
        ReleaseDC(Some(settings), dc);
    }
    let mut font = LOGFONTW::default();
    font.lfHeight = -(size * dpi / 96.0).round() as i32;
    font.lfWeight = weight;
    font.lfItalic = u8::from(italic);
    font.lfCharSet = DEFAULT_CHARSET;
    font.lfQuality = CLEARTYPE_QUALITY;
    let encoded: Vec<u16> = face.encode_utf16().collect();
    let count = encoded.len().min(font.lfFaceName.len().saturating_sub(1));
    font.lfFaceName[..count].copy_from_slice(&encoded[..count]);
    let mut chooser = CHOOSEFONTW {
        lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32,
        hwndOwner: settings,
        lpLogFont: &mut font,
        iPointSize: (size * 7.5).round() as i32,
        Flags: CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_FORCEFONTEXIST | CF_LIMITSIZE,
        nSizeMin: 7,
        nSizeMax: 54,
        ..Default::default()
    };
    if !unsafe { ChooseFontW(&mut chooser) }.as_bool() {
        return;
    }
    let face_end = font
        .lfFaceName
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(font.lfFaceName.len());
    let selected_face = String::from_utf16_lossy(&font.lfFaceName[..face_end]);
    let selected_size = (chooser.iPointSize as f32 / 7.5).clamp(9.0, 72.0);
    SETTINGS_CONTEXT.with(|slot| {
        if let Some(context) = slot.borrow_mut().as_mut() {
            context.preview_font_weight = font.lfWeight.clamp(100, 900);
            context.preview_font_italic = font.lfItalic != 0;
        }
    });
    if let Ok(edit) = unsafe { GetDlgItem(Some(settings), 1001) } {
        let value = wide_null(&selected_face);
        unsafe {
            let _ = SetWindowTextW(edit, PCWSTR(value.as_ptr()));
        }
    }
    if let Ok(edit) = unsafe { GetDlgItem(Some(settings), 1002) } {
        let value = wide_null(&format!("{selected_size:.1}"));
        unsafe {
            let _ = SetWindowTextW(edit, PCWSTR(value.as_ptr()));
        }
    }
    if let Ok(label) = unsafe { GetDlgItem(Some(settings), 1025) } {
        let value = wide_null(&font_style_label(font.lfWeight, font.lfItalic != 0));
        unsafe {
            let _ = SetWindowTextW(label, PCWSTR(value.as_ptr()));
        }
    }
}

unsafe fn open_system_color_dialog(settings: HWND, edit_id: i32) {
    let current = SETTINGS_CONTEXT.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|context| {
                if edit_id == 1003 {
                    context.preview_text_color
                } else {
                    context.preview_bg_color
                }
            })
            .unwrap_or(0xffffff)
    });
    let mut custom_colors = [COLORREF(0x00ff_ffff); 16];
    let mut chooser = CHOOSECOLORW {
        lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: settings,
        rgbResult: colorref(current),
        lpCustColors: custom_colors.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR,
        ..Default::default()
    };
    if unsafe { ChooseColorW(&mut chooser) }.as_bool() {
        unsafe {
            update_color_preview(settings, edit_id, rgb_from_colorref(chooser.rgbResult));
        }
    }
}

unsafe extern "system" fn settings_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        windows::Win32::UI::WindowsAndMessaging::WM_CREATE => {
            let kind = SETTINGS_CONTEXT.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|value| value.kind)
                    .unwrap_or(401)
            });
            let _ = unsafe { populate_settings(window, kind) };
            LRESULT(0)
        }
        WM_COMMAND => {
            let command = wparam.0 & 0xffff;
            if command == 1020 {
                unsafe {
                    open_system_font_dialog(window);
                }
            } else if command == 1023 || command == 1024 {
                unsafe {
                    open_system_color_dialog(window, if command == 1023 { 1003 } else { 1004 });
                }
            } else if command == 1021 || command == 1022 {
                unsafe {
                    open_picker(window, if command == 1021 { 1003 } else { 1004 });
                }
            } else if command == 1003 || command == 1004 {
                let current = SETTINGS_CONTEXT.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .map(|context| {
                            if command == 1003 {
                                context.preview_text_color
                            } else {
                                context.preview_bg_color
                            }
                        })
                        .unwrap_or_default()
                });
                let value = parse_color(&unsafe { control_text(window, command as i32) }, current);
                SETTINGS_CONTEXT.with(|slot| {
                    if let Some(context) = slot.borrow_mut().as_mut() {
                        if command == 1003 {
                            context.preview_text_color = value;
                        } else {
                            context.preview_bg_color = value;
                        }
                    }
                });
                if let Ok(edit) = unsafe { GetDlgItem(Some(window), command as i32) } {
                    unsafe {
                        let _ = InvalidateRect(Some(edit), None, true);
                    }
                }
            } else if command == 1 {
                let kind = if unsafe { GetDlgItem(Some(window), 1001) }.is_ok() {
                    401
                } else if unsafe { GetDlgItem(Some(window), 1101) }.is_ok() {
                    402
                } else {
                    403
                };
                unsafe {
                    commit_settings(window, kind);
                }
                let main =
                    SETTINGS_CONTEXT.with(|slot| slot.borrow().as_ref().map(|value| value.main));
                if let Some(main) = main {
                    if kind == 402 {
                        let hidden = STATE.with(|slot| {
                            slot.borrow()
                                .as_ref()
                                .map(|state| state.config.hide_taskbar_icon)
                                .unwrap_or(false)
                        });
                        unsafe {
                            apply_taskbar_visibility(main, hidden);
                        }
                    }
                    unsafe {
                        let _ = InvalidateRect(Some(main), None, true);
                    }
                }
                unsafe {
                    let _ = DestroyWindow(window);
                }
            } else if command == 2 {
                unsafe {
                    let _ = DestroyWindow(window);
                }
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let control = HWND(lparam.0 as *mut core::ffi::c_void);
            let id = unsafe { GetDlgCtrlID(control) };
            if id == 1003 || id == 1004 {
                let rgb = SETTINGS_CONTEXT.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .map(|context| {
                            if id == 1003 {
                                context.preview_text_color
                            } else {
                                context.preview_bg_color
                            }
                        })
                        .unwrap_or(0xffffff)
                });
                let dc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut core::ffi::c_void);
                let color = colorref(rgb);
                let luminance =
                    ((rgb >> 16 & 0xff) * 299 + (rgb >> 8 & 0xff) * 587 + (rgb & 0xff) * 114)
                        / 1000;
                unsafe {
                    SetBkColor(dc, color);
                    SetTextColor(
                        dc,
                        if luminance > 140 {
                            COLORREF(0)
                        } else {
                            COLORREF(0x00ff_ffff)
                        },
                    );
                    SetDCBrushColor(dc, color);
                    let brush = GetStockObject(DC_BRUSH);
                    return LRESULT(brush.0 as isize);
                }
            }
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            SETTINGS_CONTEXT.with(|slot| *slot.borrow_mut() = None);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

unsafe fn open_settings(main: HWND, kind: usize) {
    let existing = SETTINGS_CONTEXT.with(|slot| slot.borrow().as_ref().map(|value| value.window));
    if let Some(window) = existing {
        unsafe {
            let _ = SetForegroundWindow(window);
        }
        return;
    }
    let (preview_text_color, preview_bg_color, preview_font_weight, preview_font_italic) = STATE
        .with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|state| {
                    (
                        state.config.text_color,
                        state.config.background_color,
                        state.config.font_weight,
                        state.config.font_italic,
                    )
                })
                .unwrap_or((0x2b2926, 0xf7f2e8, 400, false))
        });
    SETTINGS_CONTEXT.with(|slot| {
        *slot.borrow_mut() = Some(SettingsContext {
            main,
            window: HWND::default(),
            kind,
            preview_text_color,
            preview_bg_color,
            preview_font_weight,
            preview_font_italic,
        })
    });
    let title = match kind {
        401 => "文本设置",
        402 => "基本设置",
        _ => "按键设置",
    };
    let title = wide_null(title);
    let module = match unsafe { GetModuleHandleW(None) } {
        Ok(value) => value,
        Err(_) => return,
    };
    let created = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("MoreadSettingsWindow"),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            510,
            if kind == 401 {
                525
            } else if kind == 402 {
                350
            } else {
                310
            },
            Some(main),
            None,
            Some(HINSTANCE(module.0)),
            None,
        )
    };
    match created {
        Ok(window) => SETTINGS_CONTEXT.with(|slot| {
            if let Some(value) = slot.borrow_mut().as_mut() {
                value.window = window;
            }
        }),
        Err(error) => {
            SETTINGS_CONTEXT.with(|slot| *slot.borrow_mut() = None);
            let message = wide_null(&format!("无法创建设置窗口：{error}"));
            unsafe {
                MessageBoxW(
                    Some(main),
                    PCWSTR(message.as_ptr()),
                    w!("摸读"),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
}

unsafe fn scroll_by(hwnd: HWND, pixels: f32) {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            if state.offsets_dirty {
                rebuild_offsets(state);
            }
            let total = state.offsets.last().copied().unwrap_or(0.0)
                + state.config.margin_top
                + state.config.margin_bottom;
            let max_scroll = (total - state.viewport_height).max(0.0);
            let desired = (state.scroll_y + pixels).clamp(0.0, max_scroll);
            state.pending_chapter_paragraph = None;
            state.scroll_y = snap_text_scroll(state, desired).clamp(0.0, max_scroll);
            mark_reading_activity(state);
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn jump_chapter(hwnd: HWND, direction: i32) {
    STATE.with(|slot| {
        let mut binding = slot.borrow_mut();
        let Some(state) = binding.as_mut() else {
            return;
        };
        if state.offsets_dirty {
            rebuild_offsets(state);
        }
        let current = (state.scroll_y - state.config.margin_top).max(0.0);
        let paragraph = if direction > 0 {
            state
                .chapters
                .iter()
                .map(|chapter| chapter.paragraph)
                .find(|paragraph| {
                    state.offsets.get(*paragraph).copied().unwrap_or(0.0) > current + 8.0
                })
        } else {
            state
                .chapters
                .iter()
                .rev()
                .map(|chapter| chapter.paragraph)
                .find(|paragraph| {
                    state.offsets.get(*paragraph).copied().unwrap_or(0.0) < current - 8.0
                })
        };
        if let Some(paragraph) = paragraph {
            align_to_chapter_paragraph(state, paragraph);
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn zoom_text(hwnd: HWND, delta: f32) {
    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            let anchor = capture_layout_anchor(state);
            state.config.font_size = (state.config.font_size + delta).clamp(9.0, 72.0);
            let _ = unsafe { apply_display_config(state) };
            if let Some(anchor) = anchor {
                restore_layout_anchor(state, anchor);
                state.layout_anchor = Some(anchor);
            }
            let _ = state.config.save();
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        0x0006 => {
            // WM_ACTIVATE
            if wparam.0 & 0xffff == 0 {
                unsafe {
                    dismiss_annotation_tooltip();
                }
            }
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        0x0122 => {
            // WM_MENURBUTTON
            let position = wparam.0;
            let is_bookmark_menu = STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .and_then(|state| state.bookmark_menu)
                    .map(|menu| menu.0 == lparam.0 as *mut core::ffi::c_void)
                    .unwrap_or(false)
            });
            if is_bookmark_menu && position >= 2 {
                let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
                    return LRESULT(0);
                };
                let mut point = POINT::default();
                unsafe {
                    let _ = AppendMenuW(menu, MF_STRING, 1, w!("删除书签"));
                    let _ = GetCursorPos(&mut point);
                    let command = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RECURSE,
                        point.x,
                        point.y,
                        None,
                        hwnd,
                        None,
                    )
                    .0;
                    let _ = DestroyMenu(menu);
                    if command == 1 {
                        delete_bookmark(hwnd, position - 2);
                    }
                }
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let (annotation_mode, over_footnote) = STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|state| (state.annotation_mode, state.hover_footnote.is_some()))
                    .unwrap_or((false, false))
            });
            if over_footnote && (lparam.0 as u32 & 0xffff) == HTCLIENT as u32 {
                if let Ok(cursor) = unsafe { LoadCursorW(None, IDC_HAND) } {
                    unsafe {
                        SetCursor(Some(cursor));
                    }
                }
                LRESULT(1)
            } else if annotation_mode && (lparam.0 as u32 & 0xffff) == HTCLIENT as u32 {
                if let Ok(cursor) = unsafe { LoadCursorW(None, IDC_IBEAM) } {
                    unsafe {
                        SetCursor(Some(cursor));
                    }
                }
                LRESULT(1)
            } else {
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
        }
        WM_NCACTIVATE => {
            let frameless = STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|state| state.config.frameless)
                    .unwrap_or(false)
            });
            if frameless {
                // DefWindowProc repaints an inactive caption here even after the frame
                // was removed. A successful no-op keeps the borderless window clean
                // when focus moves to another application.
                LRESULT(1)
            } else {
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
        }
        WM_NCPAINT => {
            let frameless = STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|state| state.config.frameless)
                    .unwrap_or(false)
            });
            if frameless {
                LRESULT(0)
            } else {
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
        }
        WM_NCCALCSIZE => {
            let frameless = STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|state| state.config.frameless)
                    .unwrap_or(false)
            });
            if frameless {
                LRESULT(0)
            } else {
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
        }
        WM_NCHITTEST => {
            if let Some(result) = unsafe { frameless_hit_test(hwnd, lparam) } {
                result
            } else {
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
        }
        WM_PAINT => {
            let mut paint_struct = PAINTSTRUCT::default();
            unsafe { BeginPaint(hwnd, &mut paint_struct) };
            if let Err(error) = unsafe { paint(hwnd) } {
                unsafe {
                    update_title(hwnd, &format!("绘制错误：{error}"));
                }
            }
            unsafe {
                let _ = EndPaint(hwnd, &paint_struct);
            }
            LRESULT(0)
        }
        WM_SIZE => {
            unsafe { resize(hwnd) };
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            unsafe {
                persist_state(hwnd);
            }
            unsafe {
                begin_background_layout(hwnd);
            }
            LRESULT(0)
        }
        WM_SYSCOMMAND => {
            let suppress_external_minimize = STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|state| state.config.frameless)
                    .unwrap_or(false)
            });
            if suppress_external_minimize && (wparam.0 & 0xfff0) == SC_MINIMIZE as usize {
                // A tray-managed window must not be minimized as a side effect
                // of shell/group actions. Explicit hiding still uses the tray
                // path and therefore remains available.
                LRESULT(0)
            } else {
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
        }
        WM_ACTIVATEAPP => {
            if wparam.0 == 0 {
                STATE.with(|slot| {
                    if let Some(state) = slot.borrow_mut().as_mut() {
                        state.mouse_left_down = false;
                        state.mouse_right_down = false;
                        state.mouse_chord_triggered = false;
                    }
                });
                unsafe {
                    dismiss_annotation_tooltip();
                }
            }
            LRESULT(0)
        }
        WM_KILLFOCUS | WM_CANCELMODE | WM_CAPTURECHANGED => {
            STATE.with(|slot| {
                if let Some(state) = slot.borrow_mut().as_mut() {
                    state.mouse_left_down = false;
                    state.mouse_right_down = false;
                    state.mouse_chord_triggered = false;
                }
            });
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        WM_MOUSEWHEEL => {
            unsafe { wheel(hwnd, wparam, lparam) };
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let hide = STATE.with(|slot| {
                let mut binding = slot.borrow_mut();
                let Some(state) = binding.as_mut() else {
                    return false;
                };
                state.mouse_left_down = true;
                mark_reading_activity(state);
                // The cached flag alone can become stale when the corresponding
                // button-up is delivered to another application. Confirm the
                // physical button state before treating this as a chord.
                let right_is_physically_down = unsafe { GetKeyState(0x02) } < 0;
                let hide = state.config.both_buttons_hide
                    && state.mouse_right_down
                    && right_is_physically_down;
                if hide {
                    state.mouse_left_down = false;
                    state.mouse_right_down = false;
                    state.mouse_chord_triggered = true;
                }
                hide
            });
            if hide {
                unsafe {
                    persist_state(hwnd);
                    instant_hide(hwnd);
                }
            } else {
                let x = (lparam.0 & 0xffff) as u16 as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
                let began = STATE.with(|slot| {
                    let mut binding = slot.borrow_mut();
                    let Some(state) = binding.as_mut() else {
                        return false;
                    };
                    if !state.annotation_mode {
                        return false;
                    }
                    let Some((paragraph, offset)) = (unsafe { text_hit_at(state, x, y) }) else {
                        return false;
                    };
                    state.selection = Some(TextSelection {
                        anchor_paragraph: paragraph,
                        anchor: offset,
                        focus_paragraph: paragraph,
                        focus: offset,
                    });
                    state.selecting = true;
                    true
                });
                if began {
                    unsafe {
                        SetCapture(hwnd);
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            unsafe {
                let _ = TrackMouseEvent(&mut tracking);
            }
            let x = (lparam.0 & 0xffff) as u16 as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
            let (selecting, footnote, hover) = STATE.with(|slot| {
                let mut binding = slot.borrow_mut();
                let Some(state) = binding.as_mut() else {
                    return (false, None, None);
                };
                if state.annotation_mode && state.selecting {
                    if let Some((paragraph, offset)) = unsafe { text_hit_at(state, x, y) }
                        && let Some(selection) = state.selection.as_mut()
                    {
                        selection.focus_paragraph = paragraph;
                        selection.focus = offset;
                    }
                    (true, None, None)
                } else {
                    let footnote = footnote_at(state, x, y);
                    let annotation = if footnote.is_none() && state.annotation_mode {
                        annotation_at(state, x, y)
                    } else {
                        None
                    };
                    (false, footnote, annotation)
                }
            });
            if selecting {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            } else if !unsafe { update_footnote_tooltip(hwnd, footnote, x, y) } {
                unsafe {
                    update_annotation_tooltip(hwnd, hover);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            unsafe {
                dismiss_annotation_tooltip();
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let hide = STATE.with(|slot| {
                let mut binding = slot.borrow_mut();
                let Some(state) = binding.as_mut() else {
                    return false;
                };
                state.mouse_right_down = true;
                let left_is_physically_down = unsafe { GetKeyState(0x01) } < 0;
                let hide = state.config.both_buttons_hide
                    && state.mouse_left_down
                    && left_is_physically_down;
                if hide {
                    state.mouse_left_down = false;
                    state.mouse_right_down = false;
                    state.mouse_chord_triggered = true;
                }
                hide
            });
            if hide {
                unsafe {
                    persist_state(hwnd);
                    instant_hide(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (should_click, ended_selection) = STATE.with(|slot| {
                let mut binding = slot.borrow_mut();
                let Some(state) = binding.as_mut() else {
                    return (false, false);
                };
                state.mouse_left_down = false;
                let ended = state.selecting;
                state.selecting = false;
                if state.mouse_chord_triggered {
                    if !state.mouse_right_down {
                        state.mouse_chord_triggered = false;
                    }
                    (false, ended)
                } else {
                    (!ended, ended)
                }
            });
            if ended_selection {
                unsafe {
                    let _ = ReleaseCapture();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            if should_click {
                unsafe {
                    click(hwnd, lparam);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let suppressed = STATE.with(|slot| {
                if let Some(state) = slot.borrow_mut().as_mut() {
                    state.mouse_right_down = false;
                    let suppressed = state.mouse_chord_triggered;
                    if !state.mouse_left_down {
                        state.mouse_chord_triggered = false;
                    }
                    return suppressed;
                }
                false
            });
            if suppressed {
                return LRESULT(0);
            }
            let x = (lparam.0 & 0xffff) as u16 as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
            unsafe {
                show_text_context_menu(hwnd, x, y);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let command = wparam.0 & 0xffff;
            if (CMD_TOC_BASE..CMD_TOC_LIMIT).contains(&command) {
                unsafe {
                    jump_to_menu_chapter(hwnd, command - CMD_TOC_BASE);
                }
                return LRESULT(0);
            }
            if (CMD_BOOKMARK_BASE..CMD_BOOKMARK_LIMIT).contains(&command) {
                unsafe {
                    jump_to_bookmark(hwnd, command - CMD_BOOKMARK_BASE);
                }
                return LRESULT(0);
            }
            match command {
                CMD_OPEN => {
                    if let Some(path) = unsafe { choose_book(hwnd) } {
                        begin_load(hwnd, path);
                    }
                }
                CMD_EXIT => unsafe {
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                },
                CMD_TRAY_SHOW => unsafe {
                    restore_from_tray(hwnd);
                },
                CMD_TRAY_EXIT => unsafe {
                    exit_application(hwnd);
                },
                CMD_TOGGLE_TOC => unsafe {
                    toggle_toc(hwnd);
                },
                CMD_SHOW_DIRECTORY => unsafe {
                    show_directory_popup(hwnd);
                },
                CMD_ADD_BOOKMARK => unsafe {
                    add_bookmark(hwnd, None);
                },
                CMD_ANNOTATION_MANAGER => unsafe {
                    open_annotation_manager(hwnd);
                },
                CMD_REPORT => unsafe {
                    generate_reading_report(hwnd);
                },
                300 => {
                    let summary = STATE.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|state| {
                                state.stats.summary(
                                    state
                                        .path
                                        .as_ref()
                                        .map(|path| path.to_string_lossy())
                                        .as_deref(),
                                )
                            })
                            .unwrap_or_default()
                    });
                    unsafe {
                        open_stats_dialog(hwnd, &summary);
                    }
                }
                401..=403 => unsafe {
                    open_settings(hwnd, wparam.0 & 0xffff);
                },
                501 => unsafe {
                    MessageBoxW(
                        Some(hwnd),
                        w!(
                            "摸读支持 EPUB 与 TXT。\n\nF9：开启/关闭批注模式\nF10：显示/隐藏目录\nF11：进入/退出全屏\nF12：显示/隐藏边框与导航\nESC：隐藏窗口（从托盘恢复）\nCtrl+O：打开书籍\nCtrl+F：搜索正文\n方向键：滚动正文\nCtrl+方向键：切换章节\nCtrl++ / Ctrl+-：调整字号\n点击右下角进度：按百分比跳转\n\n加密 DRM 文件需要由书籍提供方授权解密后才能阅读。"
                        ),
                        w!("摸读使用帮助"),
                        MB_OK,
                    );
                },
                502 => unsafe {
                    MessageBoxW(
                        Some(hwnd),
                        w!(
                            "摸读 moread\n\n上班的时间是如此难以度过，好险这个世界还有文学。\n\nCopyright © 2026 moread\n\n问题反馈与交流联系\ngulexisi@gmail.com"
                        ),
                        w!("关于摸读"),
                        MB_OK,
                    );
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let ctrl = unsafe { GetKeyState(0x11) } < 0;
            match (ctrl, wparam.0) {
                (_, 0x79) => unsafe {
                    toggle_toc(hwnd);
                }, // F10
                (_, 0x7a) => unsafe {
                    toggle_fullscreen(hwnd);
                }, // F11
                (_, 0x78) => {
                    STATE.with(|slot| {
                        if let Some(state) = slot.borrow_mut().as_mut() {
                            state.annotation_mode = !state.annotation_mode;
                            state.selection = None;
                            state.selecting = false;
                            if let Some(tooltip) = state.tooltip.take() {
                                unsafe {
                                    let _ = DestroyWindow(tooltip);
                                }
                            }
                        }
                    });
                    let title = STATE.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|state| state.title.clone())
                            .unwrap_or_default()
                    });
                    unsafe {
                        update_title(hwnd, &title);
                        let _ = ReleaseCapture();
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                (_, 0x7b) => unsafe {
                    toggle_frameless(hwnd);
                }, // F12
                (_, 0x1b) => {
                    let hides = STATE.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|state| state.config.escape_hides)
                            .unwrap_or(false)
                    });
                    if hides {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                }
                (true, 0x4f) => {
                    if let Some(path) = unsafe { choose_book(hwnd) } {
                        begin_load(hwnd, path);
                    }
                }
                (true, 0x46) => unsafe {
                    open_input_dialog(hwnd, InputDialogKind::Search);
                },
                (true, 0xbb | 0x6b) => unsafe {
                    zoom_text(hwnd, 1.0);
                },
                (true, 0xbd | 0x6d) => unsafe {
                    zoom_text(hwnd, -1.0);
                },
                (true, 0x25) => unsafe {
                    jump_chapter(hwnd, -1);
                },
                (true, 0x27) => unsafe {
                    jump_chapter(hwnd, 1);
                },
                (false, 0x25) => {
                    let page = STATE.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|state| state.viewport_height * 0.9)
                            .unwrap_or(500.0)
                    });
                    unsafe {
                        scroll_by(hwnd, -page);
                    }
                }
                (false, 0x27) => {
                    let page = STATE.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|state| state.viewport_height * 0.9)
                            .unwrap_or(500.0)
                    });
                    unsafe {
                        scroll_by(hwnd, page);
                    }
                }
                (false, 0x26) => unsafe {
                    scroll_by(hwnd, -48.0);
                },
                (false, 0x28) => unsafe {
                    scroll_by(hwnd, 48.0);
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_TRAY => {
            match lparam.0 as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => unsafe {
                    restore_from_tray(hwnd);
                },
                WM_RBUTTONUP => unsafe {
                    show_tray_menu(hwnd);
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_SINGLE_INSTANCE => {
            unsafe {
                restore_from_tray(hwnd);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let actively_reading = wparam.0 == 1
                && unsafe { IsWindowVisible(hwnd).as_bool() }
                && !unsafe { IsIconic(hwnd).as_bool() }
                && unsafe { GetForegroundWindow() } == hwnd;
            if actively_reading {
                STATE.with(|slot| {
                    if let Some(state) = slot.borrow_mut().as_mut()
                        && state.path.is_some()
                        && state
                            .last_reading_activity
                            .map(|instant| instant.elapsed() <= Duration::from_secs(180))
                            .unwrap_or(false)
                    {
                        let book = state
                            .path
                            .as_ref()
                            .map(|path| path.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        state.stats.add_second(&book);
                        if state.stats.session_seconds % 60 == 0 {
                            state.stats.save();
                            record_current_position(state);
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_BOOK_READY => {
            let result = unsafe {
                Box::from_raw(lparam.0 as *mut std::result::Result<BookDocument, String>)
            };
            match *result {
                Ok(document) => {
                    let title = document.title.clone();
                    STATE.with(|slot| {
                        if let Some(state) = slot.borrow_mut().as_mut() {
                            set_document(state, document);
                        }
                    });
                    unsafe {
                        rebuild_navigation_toc(hwnd);
                        rebuild_bookmark_menu(hwnd);
                        update_title(hwnd, &title);
                        let _ = InvalidateRect(Some(hwnd), None, true);
                        begin_background_layout(hwnd);
                    }
                }
                Err(error) => {
                    unsafe {
                        update_title(hwnd, "载入失败");
                    }
                    let message = wide_null(&error);
                    unsafe {
                        MessageBoxW(
                            Some(hwnd),
                            PCWSTR(message.as_ptr()),
                            w!("无法打开书籍"),
                            MB_OK | MB_ICONERROR,
                        );
                    }
                }
            }
            LRESULT(0)
        }
        WM_LAYOUT_READY => {
            let result = unsafe { Box::from_raw(lparam.0 as *mut LayoutWorkerResult) };
            let accepted = STATE.with(|slot| {
                let mut binding = slot.borrow_mut();
                let Some(state) = binding.as_mut() else {
                    return false;
                };
                if state.layout_cache_key.as_deref() != Some(result.key.as_str())
                    || state.paragraphs.len() != result.heights.len()
                {
                    return false;
                }
                let anchor = capture_layout_anchor(state);
                for (paragraph, height) in state
                    .paragraphs
                    .iter_mut()
                    .zip(result.heights.iter().copied())
                {
                    paragraph.height = height;
                }
                state.offsets_dirty = true;
                if let Some(anchor) = anchor {
                    restore_layout_anchor(state, anchor);
                }
                true
            });
            if accepted {
                layout_cache::save(result.key.clone(), result.heights.clone());
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                persist_state(hwnd);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            STATE.with(|slot| *slot.borrow_mut() = None);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn main() -> Result<()> {
    unsafe {
        let _single_instance = CreateMutexW(None, false, w!("Local\\MoreadRustSingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            for _ in 0..40 {
                if let Ok(existing) = FindWindowW(w!("MoreadRustWindow"), None) {
                    let _ = PostMessageW(Some(existing), WM_SINGLE_INSTANCE, WPARAM(0), LPARAM(0));
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(50));
            }
            return Ok(());
        }
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let mut config = AppConfig::load();
        if !config.progress_bar_reserved {
            config.progress_bar_reserved = true;
            if !config.frameless {
                config.window_height =
                    (config.window_height + PROGRESS_BAR_HEIGHT as i32).min(4320);
            }
            let _ = config.save();
        }
        let window_x = if config.window_x == i32::MIN {
            CW_USEDEFAULT
        } else {
            config.window_x
        };
        let window_y = if config.window_y == i32::MIN {
            CW_USEDEFAULT
        } else {
            config.window_y
        };
        let window_width = config.window_width;
        let window_height = config.window_height;
        let restore_path = config.book_path.clone();
        let restore_frameless = config.frameless;
        let restore_taskbar_hidden = config.hide_taskbar_icon;
        STATE.with(|slot| -> Result<()> {
            *slot.borrow_mut() = Some(initialize_state(config)?);
            Ok(())
        })?;
        let module = GetModuleHandleW(None)?;
        let instance = HINSTANCE(module.0);
        let class_name = w!("MoreadRustWindow");
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hIcon: LoadIconW(Some(instance), PCWSTR(102usize as *const u16))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))?,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&class);
        let settings_class = WNDCLASSW {
            lpfnWndProc: Some(settings_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("MoreadSettingsWindow"),
            ..Default::default()
        };
        RegisterClassW(&settings_class);
        let picker_class = WNDCLASSW {
            lpfnWndProc: Some(picker_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_CROSS)?,
            lpszClassName: w!("MoreadPickerWindow"),
            ..Default::default()
        };
        RegisterClassW(&picker_class);
        let annotation_class = WNDCLASSW {
            lpfnWndProc: Some(annotation_dialog_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("MoreadAnnotationWindow"),
            ..Default::default()
        };
        RegisterClassW(&annotation_class);
        let input_class = WNDCLASSW {
            lpfnWndProc: Some(input_dialog_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("MoreadInputWindow"),
            ..Default::default()
        };
        RegisterClassW(&input_class);
        let stats_class = WNDCLASSW {
            lpfnWndProc: Some(stats_dialog_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: w!("MoreadStatsWindow"),
            ..Default::default()
        };
        RegisterClassW(&stats_class);
        let footnote_class = WNDCLASSW {
            lpfnWndProc: Some(footnote_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: w!("MoreadFootnoteWindow"),
            ..Default::default()
        };
        RegisterClassW(&footnote_class);
        let annotation_manager_class = WNDCLASSW {
            lpfnWndProc: Some(annotation_manager_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: w!("MoreadAnnotationManager"),
            ..Default::default()
        };
        RegisterClassW(&annotation_manager_class);
        let directory_class = WNDCLASSW {
            lpfnWndProc: Some(directory_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("MoreadDirectoryWindow"),
            ..Default::default()
        };
        RegisterClassW(&directory_class);
        let (menu, toc_menu, bookmark_menu) = create_main_menu()?;
        STATE.with(|slot| {
            if let Some(state) = slot.borrow_mut().as_mut() {
                state.menu = Some(menu);
                state.toc_menu = Some(toc_menu);
                state.bookmark_menu = Some(bookmark_menu);
            }
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            w!("摸读 moread"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            window_x,
            window_y,
            window_width,
            window_height,
            None,
            Some(menu),
            Some(instance),
            Some(null_mut()),
        )?;
        let _ = add_tray_icon(window);
        let _ = SetTimer(Some(window), 1, 1000, None);
        let _ = ShowWindow(window, SW_SHOW);
        apply_taskbar_visibility(window, restore_taskbar_hidden);
        if restore_frameless {
            set_frameless(window, true, false);
        }
        if let Some(path) = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .or(restore_path)
        {
            begin_load(window, path);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).into() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_paragraph_selection_keeps_offsets() {
        let forward = TextSelection {
            anchor_paragraph: 3,
            anchor: 5,
            focus_paragraph: 3,
            focus: 9,
        };
        let backward = TextSelection {
            anchor_paragraph: 3,
            anchor: 9,
            focus_paragraph: 3,
            focus: 5,
        };
        assert_eq!(forward.start(), (3, 5));
        assert_eq!(forward.end(), (3, 9));
        assert_eq!(backward.start(), (3, 5));
        assert_eq!(backward.end(), (3, 9));
        assert_eq!(selection_spans(forward, |_| 100), vec![(3, 5, 9)]);
        assert_eq!(selection_spans(backward, |_| 100), vec![(3, 5, 9)]);
        assert_eq!(forward.range_in(3), Some((5, 9)));
        assert_eq!(forward.range_in(2), None);
        assert_eq!(forward.range_in(4), None);
    }

    #[test]
    fn cross_paragraph_selection_expands_to_spans() {
        let selection = TextSelection {
            anchor_paragraph: 1,
            anchor: 4,
            focus_paragraph: 3,
            focus: 2,
        };
        let len = |p: usize| match p {
            1 => 10,
            2 => 8,
            3 => 12,
            _ => 0,
        };
        assert_eq!(selection.start(), (1, 4));
        assert_eq!(selection.end(), (3, 2));
        assert_eq!(
            selection_spans(selection, len),
            vec![(1, 4, 10), (2, 0, 8), (3, 0, 2)]
        );
        assert_eq!(selection.range_in(1), Some((4, usize::MAX)));
        assert_eq!(selection.range_in(2), Some((0, usize::MAX)));
        assert_eq!(selection.range_in(3), Some((0, 2)));
        assert_eq!(selection.range_in(4), None);
    }

    #[test]
    fn cross_paragraph_selection_reversed() {
        let selection = TextSelection {
            anchor_paragraph: 3,
            anchor: 2,
            focus_paragraph: 1,
            focus: 4,
        };
        assert_eq!(
            selection_spans(selection, |_| 100),
            vec![(1, 4, 100), (2, 0, 100), (3, 0, 2)]
        );
    }

    #[test]
    fn selection_ending_at_paragraph_start_drops_last_span() {
        let selection = TextSelection {
            anchor_paragraph: 1,
            anchor: 4,
            focus_paragraph: 2,
            focus: 0,
        };
        assert_eq!(
            selection_spans(selection, |p| if p == 1 { 10 } else { 8 }),
            vec![(1, 4, 10)]
        );
    }

    #[test]
    fn empty_selection_produces_no_spans() {
        let selection = TextSelection {
            anchor_paragraph: 0,
            anchor: 3,
            focus_paragraph: 0,
            focus: 3,
        };
        assert!(selection.is_empty());
        assert!(selection_spans(selection, |_| 100).is_empty());
    }
}
