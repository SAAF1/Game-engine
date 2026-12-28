//! Responsive numeric layout solver and overlap/out-of-bounds geometry verifier.

use serde::{Deserialize, Serialize};

use crate::bindings::KeyBindings;
use crate::locale::LocaleTable;
use crate::page::{ControlDef, ControlKind, MenuCatalog, PageDef};
use crate::settings::{SettingsSchema, SettingsStore};

const EPS: f64 = 1e-6;

/// Target screen dimensions in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub width: f64,
    pub height: f64,
}

impl Viewport {
    pub const DECK_1280X800: Self = Self { width: 1280.0, height: 800.0 };
    pub const UHD_3840X2160: Self = Self { width: 3840.0, height: 2160.0 };

    pub fn is_valid(self) -> bool {
        self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}

/// Axis-aligned rectangle in top-left pixel coordinates (`+X` right, `+Y` down).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    /// Returns `true` if `inner` lies completely within `self` (within floating-point epsilon).
    pub fn contains_rect(self, inner: Rect) -> bool {
        inner.x >= self.x - EPS
            && inner.y >= self.y - EPS
            && inner.right() <= self.right() + EPS
            && inner.bottom() <= self.bottom() + EPS
    }

    /// Returns `true` if the open interiors of `self` and `other` intersect by more than `EPS`.
    pub fn overlaps(self, other: Rect) -> bool {
        self.x + EPS < other.right()
            && other.x + EPS < self.right()
            && self.y + EPS < other.bottom()
            && other.y + EPS < self.bottom()
    }
}

/// Measured bounding dimensions of a text string in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextMetrics {
    pub width: f64,
    pub height: f64,
}

/// Pluggable text measurement interface so any font shaper can supply exact glyph widths.
pub trait TextMeasurer {
    fn measure(&self, text: &str, font_px: f64) -> TextMetrics;
}

/// Deterministic proportional text measurer requiring no OS fonts or GPU context.
///
/// Models realistic Latin/European proportional advance widths (wide letters `M`/`W`/umlauts,
/// narrow letters `i`/`l`, digits, spaces, and 1.25x line height).
#[derive(Clone, Copy, Debug, Default)]
pub struct ProportionalTextMeasurer;

impl ProportionalTextMeasurer {
    fn char_advance_factor(ch: char) -> f64 {
        match ch {
            ' ' | '\t' => 0.32,
            'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | '`' => 0.38,
            'W' | 'M' | 'w' | 'm' | '@' | '%' | 'Ä' | 'Ö' | 'Ü' | '—' => 0.86,
            'A'..='Z' | 'À'..='Þ' => 0.72,
            '0'..='9' => 0.60,
            'a'..='z' | 'ß'..='ÿ' | '-' | '_' | '/' | '(' | ')' | '[' | ']' | '+' | '=' | '?' | '"' => 0.58,
            _ => 0.95,
        }
    }
}

impl TextMeasurer for ProportionalTextMeasurer {
    fn measure(&self, text: &str, font_px: f64) -> TextMetrics {
        let mut max_w = 0.0_f64;
        let mut line_count = 0usize;
        for line in text.split('\n') {
            line_count += 1;
            let w: f64 = line.chars().map(|ch| Self::char_advance_factor(ch) * font_px).sum();
            if w > max_w {
                max_w = w;
            }
        }
        let lines = line_count.max(1) as f64;
        TextMetrics { width: max_w, height: lines * font_px * 1.25 }
    }
}

/// Result of wrapping a text string into lines bounded by `max_width`.
#[derive(Clone, Debug, PartialEq)]
pub struct WrappedText {
    pub lines: Vec<String>,
    pub width: f64,
    pub height: f64,
}

/// Word-wraps `text` (breaking overly long single words on char boundaries) to fit within `max_width`.
pub fn wrap_text(text: &str, max_width: f64, font_px: f64, measurer: &dyn TextMeasurer) -> WrappedText {
    let single = measurer.measure(text, font_px);
    if max_width <= 0.0 || single.width <= max_width + EPS {
        return WrappedText { lines: vec![text.to_owned()], width: single.width, height: single.height };
    }

    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        let candidate = if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
        if measurer.measure(&candidate, font_px).width <= max_width + EPS {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(current);
            current = String::new();
        }
        if measurer.measure(word, font_px).width <= max_width + EPS {
            current = word.to_owned();
        } else {
            // Break a single unbreakable word along character boundaries.
            let mut chunk = String::new();
            for ch in word.chars() {
                let mut next = chunk.clone();
                next.push(ch);
                if !chunk.is_empty() && measurer.measure(&next, font_px).width > max_width + EPS {
                    lines.push(chunk);
                    chunk = ch.to_string();
                } else {
                    chunk = next;
                }
            }
            if !chunk.is_empty() {
                current = chunk;
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }

    let mut max_w = 0.0_f64;
    for line in &lines {
        let m = measurer.measure(line, font_px);
        if m.width > max_w {
            max_w = m.width;
        }
    }
    let line_h = measurer.measure("Ag", font_px).height;
    WrappedText { height: line_h * (lines.len() as f64), width: max_w, lines }
}

/// Configurable responsive styling metrics at 1080p reference resolution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutStyle {
    pub margin_x: f64,
    pub margin_y: f64,
    pub max_content_width: f64,
    pub section_gap: f64,
    pub row_gap: f64,
    pub col_gap: f64,
    pub pad_x: f64,
    pub pad_y: f64,
    pub label_value_gap: f64,
    pub scrollbar_width: f64,
    pub scrollbar_gap: f64,
    pub base_title_px: f64,
    pub base_subtitle_px: f64,
    pub base_tab_px: f64,
    pub base_body_px: f64,
    pub base_footer_px: f64,
}

impl Default for LayoutStyle {
    fn default() -> Self {
        Self {
            margin_x: 32.0,
            margin_y: 20.0,
            max_content_width: 1400.0,
            section_gap: 12.0,
            row_gap: 8.0,
            col_gap: 10.0,
            pad_x: 14.0,
            pad_y: 8.0,
            label_value_gap: 16.0,
            scrollbar_width: 12.0,
            scrollbar_gap: 10.0,
            base_title_px: 24.0,
            base_subtitle_px: 13.0,
            base_tab_px: 14.0,
            base_body_px: 16.0,
            base_footer_px: 13.0,
        }
    }
}

/// A laid-out header block containing the page title and optional subtitle.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedHeader {
    pub rect: Rect,
    pub title_rect: Rect,
    pub measured_title: TextMetrics,
    pub subtitle_rect: Option<Rect>,
    pub measured_subtitle: Option<TextMetrics>,
}

/// A laid-out tab button in a page's tab bar.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedTab {
    pub page_id: String,
    pub active: bool,
    pub rect: Rect,
    pub text_rect: Rect,
    pub measured_text: TextMetrics,
}

/// A laid-out control with its outer frame and internal label/value text boxes.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedControl {
    pub control_id: String,
    pub row: usize,
    pub col: usize,
    pub focused: bool,
    pub rect: Rect,
    pub label_rect: Rect,
    pub measured_label: TextMetrics,
    pub value_rect: Option<Rect>,
    pub measured_value: Option<TextMetrics>,
}

/// Scrollbar geometry when virtual content exceeds the scroll viewport height.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedScrollbar {
    pub track_rect: Rect,
    pub thumb_rect: Rect,
}

/// Complete computed numeric geometry of one rendered menu page.
#[derive(Clone, Debug, PartialEq)]
pub struct PageLayout {
    pub page_id: String,
    pub viewport: Viewport,
    pub text_scale: f64,
    pub ui_scale: f64,
    pub header: PlacedHeader,
    pub tabs: Vec<PlacedTab>,
    pub scroll_viewport: Rect,
    pub content_height: f64,
    pub scroll_y: f64,
    pub scrollbar: Option<PlacedScrollbar>,
    pub virtual_controls: Vec<PlacedControl>,
    pub visible_controls: Vec<PlacedControl>,
    pub footer_rect: Rect,
    pub footer_text_rect: Rect,
    pub measured_footer: TextMetrics,
}

/// Geometry violation reported by [`validate_layout`].
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutViolation {
    InvalidViewport { viewport: Viewport },
    InvalidTextScale { text_scale: f64 },
    InvalidRect { element: String, rect: Rect },
    OutOfBounds { element: String, rect: Rect, bounds: Rect },
    Overlap { first: String, second: String, first_rect: Rect, second_rect: Rect },
    TextOverflow { element: String, text_w: f64, text_h: f64, box_rect: Rect },
    FocusedControlNotVisible { control_id: String },
}

/// Computes deterministic numeric layout for `page` at `viewport` and `text_scale`.
#[allow(clippy::too_many_arguments)]
pub fn solve_page_layout(
    page: &PageDef,
    catalog: &MenuCatalog,
    schema: &SettingsSchema,
    settings: &SettingsStore,
    bindings: &KeyBindings,
    locale: &LocaleTable,
    measurer: &dyn TextMeasurer,
    viewport: Viewport,
    text_scale: f64,
    focus: (usize, usize),
    listening_action: Option<&str>,
    footer_text: &str,
    style: &LayoutStyle,
) -> PageLayout {
    let ui_scale = (viewport.height / 1080.0).clamp(0.75, 2.0);
    let eff_scale = text_scale.max(0.1);
    let margin_x = style.margin_x * ui_scale;
    let margin_y = style.margin_y * ui_scale;
    let section_gap = style.section_gap * ui_scale;
    let row_gap = style.row_gap * ui_scale;
    let col_gap = style.col_gap * ui_scale;
    let pad_x = style.pad_x * ui_scale;
    let pad_y = style.pad_y * ui_scale;
    let label_value_gap = style.label_value_gap * ui_scale;
    let scrollbar_w = style.scrollbar_width * ui_scale;
    let scrollbar_gap = style.scrollbar_gap * ui_scale;

    let title_px = style.base_title_px * ui_scale * eff_scale;
    let subtitle_px = style.base_subtitle_px * ui_scale * eff_scale;
    let tab_px = style.base_tab_px * ui_scale * eff_scale;
    let body_px = style.base_body_px * ui_scale * eff_scale;
    let footer_px = style.base_footer_px * ui_scale * eff_scale;

    let avail_w = (viewport.width - 2.0 * margin_x).max(0.0);
    let content_w = avail_w.min(style.max_content_width * ui_scale);
    let content_x = (viewport.width - content_w) * 0.5;

    // 1. Header
    let mut cursor_y = margin_y;
    let title_str = locale.resolve(&page.title_key);
    let header_inner_w = (content_w - 2.0 * pad_x).max(0.0);
    let wrapped_title = wrap_text(&title_str, header_inner_w, title_px, measurer);
    let title_rect = Rect::new(content_x + pad_x, cursor_y + pad_y, header_inner_w, wrapped_title.height);
    let measured_title = TextMetrics { width: wrapped_title.width, height: wrapped_title.height };

    let (subtitle_rect, measured_subtitle, header_h) = if let Some(sub_key) = &page.subtitle_key {
        let sub_str = locale.resolve(sub_key);
        let wrapped_sub = wrap_text(&sub_str, header_inner_w, subtitle_px, measurer);
        let sub_y = title_rect.bottom() + row_gap * 0.5;
        let rect = Rect::new(content_x + pad_x, sub_y, header_inner_w, wrapped_sub.height);
        let total_h = (rect.bottom() - cursor_y) + pad_y;
        (Some(rect), Some(TextMetrics { width: wrapped_sub.width, height: wrapped_sub.height }), total_h)
    } else {
        (None, None, wrapped_title.height + 2.0 * pad_y)
    };
    let header = PlacedHeader {
        rect: Rect::new(content_x, cursor_y, content_w, header_h),
        title_rect,
        measured_title,
        subtitle_rect,
        measured_subtitle,
    };
    cursor_y = header.rect.bottom() + section_gap;

    // 2. Optional tab bar (flex-wrapped across sub-rows so tabs never overlap or clip horizontally)
    let mut tabs = Vec::new();
    if let Some(group) = &page.tab_group
        && let Some(group_pages) = catalog.tab_group_pages(group)
        && group_pages.len() > 1
    {
        let tab_pad_x = pad_x;
        let tab_pad_y = pad_y * 0.75;
        let mut tab_x = content_x;
        let mut tab_y = cursor_y;
        let mut line_h = 0.0_f64;

        for tab_page_id in group_pages {
            let label =
                catalog.page(tab_page_id).map(|p| locale.resolve(&p.title_key)).unwrap_or_else(|| tab_page_id.clone());
            let max_tab_inner = (content_w - 2.0 * tab_pad_x).max(0.0);
            let wrapped = wrap_text(&label, max_tab_inner, tab_px, measurer);
            let tab_w = (wrapped.width + 2.0 * tab_pad_x).min(content_w);
            let tab_h = wrapped.height + 2.0 * tab_pad_y;

            if tab_x > content_x + EPS && tab_x + tab_w > content_x + content_w + EPS {
                tab_x = content_x;
                tab_y += line_h + row_gap;
                line_h = 0.0;
            }

            let rect = Rect::new(tab_x, tab_y, tab_w, tab_h);
            let text_rect = Rect::new(tab_x + tab_pad_x, tab_y + tab_pad_y, wrapped.width, wrapped.height);
            tabs.push(PlacedTab {
                page_id: tab_page_id.clone(),
                active: tab_page_id == &page.id,
                rect,
                text_rect,
                measured_text: TextMetrics { width: wrapped.width, height: wrapped.height },
            });
            tab_x += tab_w + col_gap;
            if tab_h > line_h {
                line_h = tab_h;
            }
        }
        cursor_y = tab_y + line_h + section_gap;
    }

    // 3. Footer pinned at bottom inside safe margins
    let footer_inner_w = (content_w - 2.0 * pad_x).max(0.0);
    let wrapped_footer = wrap_text(footer_text, footer_inner_w, footer_px, measurer);
    let footer_h = wrapped_footer.height + 2.0 * pad_y;
    let footer_y = viewport.height - margin_y - footer_h;
    let footer_rect = Rect::new(content_x, footer_y, content_w, footer_h);
    let footer_text_rect = Rect::new(content_x + pad_x, footer_y + pad_y, footer_inner_w, wrapped_footer.height);
    let measured_footer = TextMetrics { width: wrapped_footer.width, height: wrapped_footer.height };

    // 4. Scroll viewport strictly between tabs/header and footer
    let scroll_top = cursor_y;
    let scroll_h = footer_rect.y - section_gap - scroll_top;
    let scroll_viewport = Rect::new(content_x, scroll_top, content_w, scroll_h);

    // 5. Lay out virtual controls; if taller than scroll_viewport, reserve space for scrollbar and re-solve.
    let (mut virtual_controls, mut content_height) = layout_virtual_rows(
        page,
        schema,
        settings,
        bindings,
        locale,
        measurer,
        content_x,
        content_w,
        body_px,
        pad_x,
        pad_y,
        row_gap,
        col_gap,
        label_value_gap,
        focus,
        listening_action,
    );

    let needs_scroll = content_height > scroll_viewport.height + EPS;
    let list_w = if needs_scroll { (content_w - scrollbar_w - scrollbar_gap).max(0.0) } else { content_w };

    if needs_scroll {
        let re = layout_virtual_rows(
            page,
            schema,
            settings,
            bindings,
            locale,
            measurer,
            content_x,
            list_w,
            body_px,
            pad_x,
            pad_y,
            row_gap,
            col_gap,
            label_value_gap,
            focus,
            listening_action,
        );
        virtual_controls = re.0;
        content_height = re.1;
    }

    // 6. Compute scroll offset keeping the focused control completely inside scroll_viewport
    let max_scroll = (content_height - scroll_viewport.height).max(0.0);
    let mut scroll_y = 0.0_f64;
    if let Some(focused) = virtual_controls.iter().find(|c| c.focused) {
        if focused.rect.bottom() > scroll_viewport.height {
            scroll_y = (focused.rect.bottom() - scroll_viewport.height).clamp(0.0, max_scroll);
        }
        if focused.rect.y < scroll_y {
            scroll_y = focused.rect.y.clamp(0.0, max_scroll);
        }
    }

    // 7. Project visible controls into screen coordinates (strictly inside scroll_viewport)
    let mut visible_controls = Vec::new();
    for vc in &virtual_controls {
        let screen_y = scroll_viewport.y + vc.rect.y - scroll_y;
        let screen_rect = Rect::new(vc.rect.x, screen_y, vc.rect.width, vc.rect.height);
        if screen_rect.y >= scroll_viewport.y - EPS && screen_rect.bottom() <= scroll_viewport.bottom() + EPS {
            let dy = screen_y - vc.rect.y;
            let label_rect =
                Rect::new(vc.label_rect.x, vc.label_rect.y + dy, vc.label_rect.width, vc.label_rect.height);
            let value_rect = vc.value_rect.map(|vr| Rect::new(vr.x, vr.y + dy, vr.width, vr.height));
            visible_controls.push(PlacedControl {
                control_id: vc.control_id.clone(),
                row: vc.row,
                col: vc.col,
                focused: vc.focused,
                rect: screen_rect,
                label_rect,
                measured_label: vc.measured_label,
                value_rect,
                measured_value: vc.measured_value,
            });
        }
    }

    // 8. Optional scrollbar placed strictly to the right of `list_w` inside `scroll_viewport`
    let scrollbar = if content_height > scroll_viewport.height + EPS && scroll_viewport.height > 0.0 {
        let track_x = content_x + list_w + scrollbar_gap;
        let track_rect = Rect::new(track_x, scroll_viewport.y, scrollbar_w, scroll_viewport.height);
        let ratio = (scroll_viewport.height / content_height).clamp(0.08, 1.0);
        let thumb_h = (scroll_viewport.height * ratio).min(scroll_viewport.height);
        let travel = (scroll_viewport.height - thumb_h).max(0.0);
        let frac = if max_scroll > EPS { (scroll_y / max_scroll).clamp(0.0, 1.0) } else { 0.0 };
        let thumb_rect = Rect::new(track_x, scroll_viewport.y + travel * frac, scrollbar_w, thumb_h);
        Some(PlacedScrollbar { track_rect, thumb_rect })
    } else {
        None
    };

    PageLayout {
        page_id: page.id.clone(),
        viewport,
        text_scale,
        ui_scale,
        header,
        tabs,
        scroll_viewport,
        content_height,
        scroll_y,
        scrollbar,
        virtual_controls,
        visible_controls,
        footer_rect,
        footer_text_rect,
        measured_footer,
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_virtual_rows(
    page: &PageDef,
    schema: &SettingsSchema,
    settings: &SettingsStore,
    bindings: &KeyBindings,
    locale: &LocaleTable,
    measurer: &dyn TextMeasurer,
    content_x: f64,
    list_w: f64,
    body_px: f64,
    pad_x: f64,
    pad_y: f64,
    row_gap: f64,
    col_gap: f64,
    label_value_gap: f64,
    focus: (usize, usize),
    listening_action: Option<&str>,
) -> (Vec<PlacedControl>, f64) {
    let mut placed = Vec::new();
    let mut y = 0.0_f64;

    for (r_idx, row) in page.rows.iter().enumerate() {
        if r_idx > 0 {
            y += row_gap;
        }
        if row.controls.len() == 1 {
            let ctrl = &row.controls[0];
            let pc = layout_single_control(
                ctrl,
                r_idx,
                0,
                focus == (r_idx, 0),
                content_x,
                y,
                list_w,
                body_px,
                pad_x,
                pad_y,
                label_value_gap,
                schema,
                settings,
                bindings,
                locale,
                measurer,
                listening_action,
            );
            y = pc.rect.bottom();
            placed.push(pc);
        } else {
            // Multi-control row: flex-wrap controls across sub-rows so every control gets at least its measured width.
            let mut sub_rows: Vec<Vec<(usize, &ControlDef, f64)>> = Vec::new();
            let mut current_sub: Vec<(usize, &ControlDef, f64)> = Vec::new();
            let mut current_w = 0.0_f64;

            for (c_idx, ctrl) in row.controls.iter().enumerate() {
                let label = locale.resolve(&ctrl.label_key);
                let natural_w = measurer.measure(&label, body_px).width + 2.0 * pad_x;
                let needed = if current_sub.is_empty() { natural_w } else { col_gap + natural_w };
                if !current_sub.is_empty() && current_w + needed > list_w + EPS {
                    sub_rows.push(current_sub);
                    current_sub = vec![(c_idx, ctrl, natural_w)];
                    current_w = natural_w;
                } else {
                    current_sub.push((c_idx, ctrl, natural_w));
                    current_w += needed;
                }
            }
            if !current_sub.is_empty() {
                sub_rows.push(current_sub);
            }

            for (sub_idx, sub) in sub_rows.into_iter().enumerate() {
                if sub_idx > 0 {
                    y += row_gap;
                }
                let n = sub.len();
                let total_gaps = col_gap * ((n.saturating_sub(1)) as f64);
                let avail = (list_w - total_gaps).max(0.0);
                let sum_natural: f64 = sub.iter().map(|(_, _, w)| *w).sum();
                let extra = (avail - sum_natural).max(0.0);
                let bonus = extra / (n as f64);

                // First pass: measure wrapped height for each control in the sub-row so they share uniform height.
                let mut widths = Vec::with_capacity(n);
                let mut wrapped_labels = Vec::with_capacity(n);
                let mut max_h = 0.0_f64;

                for (_, ctrl, natural_w) in &sub {
                    let w = if sum_natural <= avail + EPS {
                        *natural_w + bonus
                    } else {
                        // Single button wider than `list_w`: clamp to `avail` and wrap text onto multiple lines.
                        avail.min(*natural_w)
                    };
                    let inner_w = (w - 2.0 * pad_x).max(0.0);
                    let label = locale.resolve(&ctrl.label_key);
                    let wrapped = wrap_text(&label, inner_w, body_px, measurer);
                    let h = wrapped.height + 2.0 * pad_y;
                    if h > max_h {
                        max_h = h;
                    }
                    widths.push(w);
                    wrapped_labels.push(wrapped);
                }

                let mut x = content_x;
                for ((c_idx, ctrl, _), (w, wrapped)) in sub.into_iter().zip(widths.into_iter().zip(wrapped_labels)) {
                    let rect = Rect::new(x, y, w, max_h);
                    let label_rect = Rect::new(
                        x + pad_x,
                        y + (max_h - wrapped.height) * 0.5,
                        (w - 2.0 * pad_x).max(0.0),
                        wrapped.height,
                    );
                    placed.push(PlacedControl {
                        control_id: ctrl.id.clone(),
                        row: r_idx,
                        col: c_idx,
                        focused: focus == (r_idx, c_idx),
                        rect,
                        label_rect,
                        measured_label: TextMetrics { width: wrapped.width, height: wrapped.height },
                        value_rect: None,
                        measured_value: None,
                    });
                    x += w + col_gap;
                }
                y += max_h;
            }
        }
    }

    (placed, y)
}

#[allow(clippy::too_many_arguments)]
fn layout_single_control(
    ctrl: &ControlDef,
    row: usize,
    col: usize,
    focused: bool,
    x: f64,
    y: f64,
    width: f64,
    body_px: f64,
    pad_x: f64,
    pad_y: f64,
    label_value_gap: f64,
    schema: &SettingsSchema,
    settings: &SettingsStore,
    bindings: &KeyBindings,
    locale: &LocaleTable,
    measurer: &dyn TextMeasurer,
    listening_action: Option<&str>,
) -> PlacedControl {
    let label_str = locale.resolve(&ctrl.label_key);
    let value_str = control_value_text(ctrl, schema, settings, bindings, locale, listening_action);
    let inner_w = (width - 2.0 * pad_x).max(0.0);

    match value_str {
        None => {
            let wrapped = wrap_text(&label_str, inner_w, body_px, measurer);
            let h = wrapped.height + 2.0 * pad_y;
            PlacedControl {
                control_id: ctrl.id.clone(),
                row,
                col,
                focused,
                rect: Rect::new(x, y, width, h),
                label_rect: Rect::new(x + pad_x, y + pad_y, inner_w, wrapped.height),
                measured_label: TextMetrics { width: wrapped.width, height: wrapped.height },
                value_rect: None,
                measured_value: None,
            }
        }
        Some(val_text) => {
            let label_single = measurer.measure(&label_str, body_px);
            let value_single = measurer.measure(&val_text, body_px);

            if label_single.width + label_value_gap + value_single.width <= inner_w + EPS {
                // Single-line side-by-side layout: label on left, value right-aligned.
                let line_h = label_single.height.max(value_single.height);
                let h = line_h + 2.0 * pad_y;
                let label_w = (inner_w - label_value_gap - value_single.width).max(label_single.width);
                let label_rect = Rect::new(x + pad_x, y + pad_y, label_w, label_single.height);
                let val_x = x + width - pad_x - value_single.width;
                let value_rect = Rect::new(val_x, y + pad_y, value_single.width, value_single.height);
                PlacedControl {
                    control_id: ctrl.id.clone(),
                    row,
                    col,
                    focused,
                    rect: Rect::new(x, y, width, h),
                    label_rect,
                    measured_label: label_single,
                    value_rect: Some(value_rect),
                    measured_value: Some(value_single),
                }
            } else {
                // Responsive two-tier stack: label on top, value cleanly underneath (both wrapped to `inner_w`).
                let wrapped_label = wrap_text(&label_str, inner_w, body_px, measurer);
                let wrapped_val = wrap_text(&val_text, inner_w, body_px, measurer);
                let stack_gap = pad_y * 0.5;
                let h = pad_y + wrapped_label.height + stack_gap + wrapped_val.height + pad_y;
                let label_rect = Rect::new(x + pad_x, y + pad_y, inner_w, wrapped_label.height);
                let value_rect = Rect::new(x + pad_x, label_rect.bottom() + stack_gap, inner_w, wrapped_val.height);
                PlacedControl {
                    control_id: ctrl.id.clone(),
                    row,
                    col,
                    focused,
                    rect: Rect::new(x, y, width, h),
                    label_rect,
                    measured_label: TextMetrics { width: wrapped_label.width, height: wrapped_label.height },
                    value_rect: Some(value_rect),
                    measured_value: Some(TextMetrics { width: wrapped_val.width, height: wrapped_val.height }),
                }
            }
        }
    }
}

fn control_value_text(
    ctrl: &ControlDef,
    schema: &SettingsSchema,
    settings: &SettingsStore,
    bindings: &KeyBindings,
    locale: &LocaleTable,
    listening_action: Option<&str>,
) -> Option<String> {
    match &ctrl.kind {
        ControlKind::Button { .. } => None,
        ControlKind::Toggle { setting_id }
        | ControlKind::Slider { setting_id }
        | ControlKind::Choice { setting_id } => {
            let spec = schema.spec(setting_id)?;
            let val = settings.get(setting_id).cloned().unwrap_or_else(|| spec.default_value());
            let display = val.format_display(spec, locale);
            match &ctrl.kind {
                ControlKind::Slider { .. } | ControlKind::Choice { .. } => Some(format!("< {display} >")),
                _ => Some(display),
            }
        }
        ControlKind::KeyBind { action_id } => {
            if listening_action == Some(action_id.as_str()) {
                Some(locale.resolve("ui.listening"))
            } else {
                let unbound = locale.resolve("ui.unbound");
                let text = bindings.format_bindings(action_id, &unbound);
                if !bindings.conflicts_for_action(action_id).is_empty() {
                    Some(format!("{text} [{}]", locale.resolve("ui.conflict")))
                } else {
                    Some(text)
                }
            }
        }
    }
}

/// Verifies every numeric geometric invariant on a [`PageLayout`]:
/// - valid viewport and text scale
/// - positive finite dimensions on every rect
/// - zero out-of-bounds rects (screen space and virtual horizontal space)
/// - zero overlapping sibling rects (screen space and virtual space)
/// - zero text overflow and zero label/value overlap inside every control
/// - focused control is visible on screen
pub fn validate_layout(layout: &PageLayout) -> Vec<LayoutViolation> {
    let mut violations = Vec::new();

    if !layout.viewport.is_valid() {
        violations.push(LayoutViolation::InvalidViewport { viewport: layout.viewport });
        return violations;
    }
    if !layout.text_scale.is_finite() || layout.text_scale <= 0.0 {
        violations.push(LayoutViolation::InvalidTextScale { text_scale: layout.text_scale });
        return violations;
    }

    let screen = Rect::new(0.0, 0.0, layout.viewport.width, layout.viewport.height);

    // Collect top-level non-overlapping screen rects.
    let mut screen_items: Vec<(String, Rect)> = Vec::new();
    screen_items.push(("header".to_owned(), layout.header.rect));
    check_text_box(
        "header.title",
        layout.header.title_rect,
        layout.header.measured_title,
        layout.header.rect,
        &mut violations,
    );
    if let (Some(sub_rect), Some(sub_metrics)) = (layout.header.subtitle_rect, layout.header.measured_subtitle) {
        check_text_box("header.subtitle", sub_rect, sub_metrics, layout.header.rect, &mut violations);
        if layout.header.title_rect.overlaps(sub_rect) {
            violations.push(LayoutViolation::Overlap {
                first: "header.title".to_owned(),
                second: "header.subtitle".to_owned(),
                first_rect: layout.header.title_rect,
                second_rect: sub_rect,
            });
        }
    }

    for tab in &layout.tabs {
        let name = format!("tab:{}", tab.page_id);
        screen_items.push((name.clone(), tab.rect));
        check_text_box(&format!("{name}.text"), tab.text_rect, tab.measured_text, tab.rect, &mut violations);
    }

    for ctrl in &layout.visible_controls {
        let name = format!("control:{}", ctrl.control_id);
        screen_items.push((name.clone(), ctrl.rect));
        if !layout.scroll_viewport.contains_rect(ctrl.rect) {
            violations.push(LayoutViolation::OutOfBounds {
                element: name.clone(),
                rect: ctrl.rect,
                bounds: layout.scroll_viewport,
            });
        }
        check_control_internals(&name, ctrl, &mut violations);
    }

    if let Some(sb) = &layout.scrollbar {
        screen_items.push(("scrollbar.track".to_owned(), sb.track_rect));
        if !sb.thumb_rect.is_valid() {
            violations
                .push(LayoutViolation::InvalidRect { element: "scrollbar.thumb".to_owned(), rect: sb.thumb_rect });
        } else if !sb.track_rect.contains_rect(sb.thumb_rect) {
            violations.push(LayoutViolation::OutOfBounds {
                element: "scrollbar.thumb".to_owned(),
                rect: sb.thumb_rect,
                bounds: sb.track_rect,
            });
        }
    }

    screen_items.push(("footer".to_owned(), layout.footer_rect));
    check_text_box("footer.text", layout.footer_text_rect, layout.measured_footer, layout.footer_rect, &mut violations);

    // Check validity and screen containment for every screen item.
    for (name, rect) in &screen_items {
        if !rect.is_valid() {
            violations.push(LayoutViolation::InvalidRect { element: name.clone(), rect: *rect });
        } else if !screen.contains_rect(*rect) {
            violations.push(LayoutViolation::OutOfBounds { element: name.clone(), rect: *rect, bounds: screen });
        }
    }

    // Pairwise overlap check across all top-level screen rects.
    for i in 0..screen_items.len() {
        for j in (i + 1)..screen_items.len() {
            let (ref a_name, a_rect) = screen_items[i];
            let (ref b_name, b_rect) = screen_items[j];
            if a_rect.is_valid() && b_rect.is_valid() && a_rect.overlaps(b_rect) {
                violations.push(LayoutViolation::Overlap {
                    first: a_name.clone(),
                    second: b_name.clone(),
                    first_rect: a_rect,
                    second_rect: b_rect,
                });
            }
        }
    }

    // Virtual-space checks (even off-screen controls must not overlap each other or overflow horizontally).
    let virtual_bounds = Rect::new(
        layout.scroll_viewport.x,
        0.0,
        layout.scroll_viewport.width,
        layout.content_height.max(layout.scroll_viewport.height).max(1.0),
    );
    for (i, vc) in layout.virtual_controls.iter().enumerate() {
        let name = format!("virtual:{}", vc.control_id);
        if !vc.rect.is_valid() {
            violations.push(LayoutViolation::InvalidRect { element: name.clone(), rect: vc.rect });
        } else if !virtual_bounds.contains_rect(vc.rect) {
            violations.push(LayoutViolation::OutOfBounds {
                element: name.clone(),
                rect: vc.rect,
                bounds: virtual_bounds,
            });
        }
        check_control_internals(&name, vc, &mut violations);
        for other in layout.virtual_controls.iter().skip(i + 1) {
            if vc.rect.is_valid() && other.rect.is_valid() && vc.rect.overlaps(other.rect) {
                violations.push(LayoutViolation::Overlap {
                    first: name.clone(),
                    second: format!("virtual:{}", other.control_id),
                    first_rect: vc.rect,
                    second_rect: other.rect,
                });
            }
        }
    }

    // Ensure focused control is visible on screen.
    if let Some(focused_vc) = layout.virtual_controls.iter().find(|c| c.focused)
        && !layout.visible_controls.iter().any(|c| c.control_id == focused_vc.control_id)
    {
        violations.push(LayoutViolation::FocusedControlNotVisible { control_id: focused_vc.control_id.clone() });
    }

    violations
}

fn check_control_internals(prefix: &str, ctrl: &PlacedControl, violations: &mut Vec<LayoutViolation>) {
    check_text_box(&format!("{prefix}.label"), ctrl.label_rect, ctrl.measured_label, ctrl.rect, violations);
    if let (Some(vr), Some(vm)) = (ctrl.value_rect, ctrl.measured_value) {
        check_text_box(&format!("{prefix}.value"), vr, vm, ctrl.rect, violations);
        if ctrl.label_rect.is_valid() && vr.is_valid() && ctrl.label_rect.overlaps(vr) {
            violations.push(LayoutViolation::Overlap {
                first: format!("{prefix}.label"),
                second: format!("{prefix}.value"),
                first_rect: ctrl.label_rect,
                second_rect: vr,
            });
        }
    }
}

fn check_text_box(
    element: &str,
    box_rect: Rect,
    measured: TextMetrics,
    parent: Rect,
    violations: &mut Vec<LayoutViolation>,
) {
    if !box_rect.is_valid() {
        violations.push(LayoutViolation::InvalidRect { element: element.to_owned(), rect: box_rect });
        return;
    }
    if parent.is_valid() && !parent.contains_rect(box_rect) {
        violations.push(LayoutViolation::OutOfBounds { element: element.to_owned(), rect: box_rect, bounds: parent });
    }
    if measured.width > box_rect.width + EPS || measured.height > box_rect.height + EPS {
        violations.push(LayoutViolation::TextOverflow {
            element: element.to_owned(),
            text_w: measured.width,
            text_h: measured.height,
            box_rect,
        });
    }
}
