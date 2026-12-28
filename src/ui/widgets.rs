//! Small drawing helpers: the panel frame, the splitter, the header, the icons
//! and the buttons. Every panel uses these, so the shell looks the same
//! everywhere.

use crate::app::Panel;
use crate::theme::{self, Theme};
use eframe::egui;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

// ---- metrics ---------------------------------------------------------------

pub(super) const SPLIT: f32 = 8.0;
pub(super) const HEADER_H: f32 = 36.0;
pub(super) const TAB_H: f32 = 42.0;
pub(super) const STATUS_H: f32 = 46.0;

pub(super) const LEFT_MIN: f32 = 240.0;
pub(super) const LEFT_MAX: f32 = 480.0;
pub(super) const RIGHT_MIN: f32 = 320.0;
pub(super) const RIGHT_MAX: f32 = 640.0;
pub(super) const GEN_MIN: f32 = 150.0;
pub(super) const GEN_MAX: f32 = 620.0;
pub(super) const MAT_MIN: f32 = 200.0;
pub(super) const MAT_MAX: f32 = 900.0;
pub(super) const TL_MIN: f32 = 132.0;
pub(super) const TL_MAX: f32 = 420.0;
pub(super) const CENTRE_MIN: f32 = 300.0;

// ---- small helpers ---------------------------------------------------------

pub(super) fn panel(ui: &mut egui::Ui, rect: Rect, theme: &Theme, add: impl FnOnce(&mut egui::Ui)) {
    if rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    let t = crate::ui::tokens::tokens(ui);
    ui.painter()
        .rect_filled(rect, 0.0, theme.palette.bg_surface);
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(t.core.border.thin, theme.palette.border_subtle),
        StrokeKind::Inside,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(1.0))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect);
    add(&mut child);
}

/// A split-pane handle: drag, double-click to reset, arrow keys when focused.
/// Updates `value` in place and returns true when it changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn splitter(
    ui: &mut egui::Ui,
    rect: Rect,
    vertical: bool,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    default: f32,
    invert: bool,
) -> bool {
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return false;
    }
    crate::ui::kit::split_pane(ui, rect, vertical, label, value, min, max, default, invert)
}

/// A panel header: title on the left, a gear and a close button on the right.
/// Its height follows the density, its inset is the shared toolbar pad and
/// its buttons use the density control height and icon size.
pub(super) fn header(
    ui: &mut egui::Ui,
    theme: &Theme,
    title: &str,
    gear: Option<&str>,
    close: Option<Panel>,
) -> (bool, bool) {
    let t = crate::ui::tokens::tokens(ui);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let height = crate::theme::bar_height(&t, HEADER_H);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme.palette.bg_raised);
    let mut gear_clicked = false;
    let mut close_clicked = false;
    let hit_size = scale.control_h.max(22.0);
    let button_radius = egui::CornerRadius::same(t.components.button.radius.max(0.0) as u8);
    let mut x = rect.right() - tb.pad;
    if let Some(panel) = close {
        x -= hit_size;
        let hit = Rect::from_min_size(
            pos2(x, rect.center().y - hit_size * 0.5),
            vec2(hit_size, hit_size),
        );
        let response = ui.interact(hit, egui::Id::unique(("close", panel)), Sense::click());
        if response.hovered() {
            ui.painter()
                .rect_filled(hit, button_radius, theme.palette.bg_hover);
        }
        let color = if response.hovered() {
            theme.palette.text_primary
        } else {
            theme.palette.text_secondary
        };
        icon(
            ui.painter(),
            Rect::from_center_size(hit.center(), vec2(scale.icon, scale.icon)),
            Icon::Close,
            color,
        );
        let label = format!("Close {}", panel.label());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
        close_clicked = response.clicked();
        x -= tb.gap;
    }
    if let Some(label) = gear {
        x -= hit_size;
        let hit = Rect::from_min_size(
            pos2(x, rect.center().y - hit_size * 0.5),
            vec2(hit_size, hit_size),
        );
        let response = ui.interact(hit, egui::Id::unique(("gear", title)), Sense::click());
        if response.hovered() {
            ui.painter()
                .rect_filled(hit, button_radius, theme.palette.bg_hover);
        }
        let color = if response.hovered() {
            theme.palette.text_primary
        } else {
            theme.palette.text_secondary
        };
        icon(
            ui.painter(),
            Rect::from_center_size(hit.center(), vec2(scale.icon, scale.icon)),
            Icon::Gear,
            color,
        );
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.to_owned()));
        gear_clicked = response.clicked();
        response.on_hover_text(label);
        x -= tb.gap;
    }
    // The title uses the Title role and truncates with an ellipsis before the
    // buttons on the right, so it never wraps and never covers a control.
    let title_left = rect.left() + tb.pad;
    let title_right = (x - tb.gap).max(title_left);
    let title_rect = Rect::from_min_max(
        pos2(title_left, rect.top()),
        pos2(title_right, rect.bottom()),
    );
    crate::ui::typography::paint_in(
        ui.painter(),
        ui.ctx(),
        title_rect,
        title,
        crate::ui::typography::TypeRole::Title,
        theme.palette.text_primary,
        Align2::LEFT_CENTER,
        true,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(rect.left(), rect.bottom() - t.core.border.thin),
            vec2(rect.width(), t.core.border.thin),
        ),
        0.0,
        theme.palette.border_subtle,
    );
    (gear_clicked, close_clicked)
}

pub(super) fn text_width(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            FontId::proportional(size),
            theme::IMAGE_TINT,
        )
        .size()
        .x
}

// ---- icons -----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Icon {
    Gear,
    Close,
    Plus,
    Play,
    Pause,
    StepBack,
    StepForward,
    SkipStart,
    SkipEnd,
    Loop,
    Wind,
    Sun,
    Gizmo,
    Circle,
    Eye,
    Zoom,
    Half,
    Dashed,
    Cube,
    Node,
    Squiggle,
    Leaf,
    Bars,
    Doc,
    Video,
    Shuffle,
    Grid,
    List,
}

pub(super) fn icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let p = |x: f32, y: f32| {
        pos2(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };
    let s = Stroke::new(1.4, color);
    let thin = Stroke::new(1.0, color);
    match icon {
        Icon::Gear => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.2, s);
            for i in 0..6 {
                let a = i as f32 * std::f32::consts::TAU / 6.0;
                painter.line_segment(
                    [
                        p(0.5 + 0.28 * a.cos(), 0.5 + 0.28 * a.sin()),
                        p(0.5 + 0.42 * a.cos(), 0.5 + 0.42 * a.sin()),
                    ],
                    s,
                );
            }
        }
        Icon::Close => {
            painter.line_segment([p(0.2, 0.2), p(0.8, 0.8)], s);
            painter.line_segment([p(0.8, 0.2), p(0.2, 0.8)], s);
        }
        Icon::Plus => {
            painter.line_segment([p(0.5, 0.15), p(0.5, 0.85)], s);
            painter.line_segment([p(0.15, 0.5), p(0.85, 0.5)], s);
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.3, 0.18), p(0.82, 0.5), p(0.3, 0.82)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            painter.rect_filled(Rect::from_min_max(p(0.28, 0.2), p(0.44, 0.8)), 0.0, color);
            painter.rect_filled(Rect::from_min_max(p(0.56, 0.2), p(0.72, 0.8)), 0.0, color);
        }
        Icon::StepBack | Icon::StepForward => {
            let flip = icon == Icon::StepBack;
            let x = |v: f32| if flip { 1.0 - v } else { v };
            painter.add(egui::Shape::convex_polygon(
                vec![p(x(0.3), 0.2), p(x(0.72), 0.5), p(x(0.3), 0.8)],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_min_max(p(x(0.2), 0.2), p(x(0.28), 0.8)),
                0.0,
                color,
            );
        }
        Icon::SkipStart | Icon::SkipEnd => {
            let flip = icon == Icon::SkipStart;
            let x = |v: f32| if flip { 1.0 - v } else { v };
            painter.add(egui::Shape::convex_polygon(
                vec![p(x(0.2), 0.2), p(x(0.5), 0.5), p(x(0.2), 0.8)],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![p(x(0.5), 0.2), p(x(0.8), 0.5), p(x(0.5), 0.8)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Loop => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.28, s);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.62, 0.12), p(0.86, 0.26), p(0.62, 0.38)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Wind => {
            for (index, y) in [0.3f32, 0.5, 0.7].iter().enumerate() {
                let end = 0.85 - index as f32 * 0.12;
                painter.line_segment([p(0.12, *y), p(end, *y)], thin);
            }
        }
        Icon::Sun => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.18, s);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                painter.line_segment(
                    [
                        p(0.5 + 0.28 * a.cos(), 0.5 + 0.28 * a.sin()),
                        p(0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin()),
                    ],
                    thin,
                );
            }
        }
        Icon::Gizmo => {
            painter.line_segment([p(0.5, 0.5), p(0.85, 0.5)], thin);
            painter.line_segment([p(0.5, 0.5), p(0.5, 0.15)], thin);
            painter.line_segment([p(0.5, 0.5), p(0.22, 0.78)], thin);
        }
        Icon::Circle => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.3, s);
        }
        Icon::Eye => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.1, 0.5), p(0.5, 0.22), p(0.9, 0.5), p(0.5, 0.78)],
                Color32::TRANSPARENT,
                thin,
            ));
            painter.circle_filled(p(0.5, 0.5), rect.width() * 0.09, color);
        }
        Icon::Zoom => {
            painter.circle_stroke(p(0.45, 0.45), rect.width() * 0.24, s);
            painter.line_segment([p(0.62, 0.62), p(0.88, 0.88)], s);
        }
        Icon::Half => {
            painter.circle_stroke(p(0.5, 0.5), rect.width() * 0.3, thin);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.5, 0.2), p(0.5, 0.8), p(0.78, 0.62), p(0.78, 0.38)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Dashed => {
            for i in 0..4 {
                let t = i as f32 * 0.25;
                painter.line_segment([p(0.15 + t, 0.15), p(0.15 + t + 0.1, 0.15)], thin);
                painter.line_segment([p(0.15 + t, 0.85), p(0.15 + t + 0.1, 0.85)], thin);
            }
            painter.line_segment([p(0.15, 0.15), p(0.15, 0.85)], thin);
            painter.line_segment([p(0.85, 0.15), p(0.85, 0.85)], thin);
        }
        Icon::Cube => {
            painter.line_segment([p(0.2, 0.35), p(0.5, 0.18)], thin);
            painter.line_segment([p(0.5, 0.18), p(0.8, 0.35)], thin);
            painter.line_segment([p(0.2, 0.35), p(0.2, 0.68)], thin);
            painter.line_segment([p(0.8, 0.35), p(0.8, 0.68)], thin);
            painter.line_segment([p(0.2, 0.68), p(0.5, 0.85)], thin);
            painter.line_segment([p(0.8, 0.68), p(0.5, 0.85)], thin);
            painter.line_segment([p(0.5, 0.5), p(0.5, 0.85)], thin);
        }
        Icon::Node => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.1, 0.15), p(0.42, 0.45)),
                2.0,
                thin,
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.58, 0.55), p(0.9, 0.85)),
                2.0,
                thin,
                StrokeKind::Inside,
            );
            painter.line_segment([p(0.42, 0.3), p(0.58, 0.7)], thin);
        }
        Icon::Squiggle => {
            let points: Vec<egui::Pos2> = (0..=8)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    p(t, 0.5 + 0.22 * (t * 9.0).sin())
                })
                .collect();
            painter.add(egui::Shape::line(points, s));
        }
        Icon::Leaf => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.2, 0.8), p(0.3, 0.3), p(0.7, 0.2), p(0.8, 0.6)],
                Color32::TRANSPARENT,
                thin,
            ));
            painter.line_segment([p(0.25, 0.85), p(0.6, 0.4)], thin);
        }
        Icon::Bars => {
            painter.rect_filled(Rect::from_min_max(p(0.15, 0.2), p(0.85, 0.34)), 0.0, color);
            painter.rect_filled(Rect::from_min_max(p(0.15, 0.43), p(0.65, 0.57)), 0.0, color);
            painter.rect_filled(Rect::from_min_max(p(0.15, 0.66), p(0.45, 0.8)), 0.0, color);
        }
        Icon::Doc | Icon::Video => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.22, 0.12), p(0.78, 0.88)),
                2.0,
                thin,
                StrokeKind::Inside,
            );
            if icon == Icon::Doc {
                for y in [0.34f32, 0.5, 0.66] {
                    painter.line_segment([p(0.32, y), p(0.68, y)], thin);
                }
            }
            if icon == Icon::Video {
                painter.add(egui::Shape::convex_polygon(
                    vec![p(0.42, 0.36), p(0.64, 0.5), p(0.42, 0.64)],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Shuffle => {
            painter.line_segment([p(0.12, 0.3), p(0.4, 0.3)], thin);
            painter.line_segment([p(0.4, 0.3), p(0.8, 0.7)], thin);
            painter.line_segment([p(0.12, 0.7), p(0.4, 0.7)], thin);
            painter.line_segment([p(0.4, 0.7), p(0.8, 0.3)], thin);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.72, 0.2), p(0.9, 0.3), p(0.72, 0.4)],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.72, 0.6), p(0.9, 0.7), p(0.72, 0.8)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Grid => {
            for i in 0..3 {
                let t = 0.2 + i as f32 * 0.25;
                painter.line_segment([p(0.15, t), p(0.85, t)], thin);
                painter.line_segment([p(t, 0.15), p(t, 0.85)], thin);
            }
        }
        Icon::List => {
            for y in [0.25f32, 0.5, 0.75] {
                painter.circle_filled(p(0.22, y), rect.width() * 0.05, color);
                painter.line_segment([p(0.36, y), p(0.82, y)], thin);
            }
        }
    }
}

// ---- buttons ---------------------------------------------------------------

/// A small toggle in a toolbar cell. Returns true when it was clicked.
#[allow(clippy::too_many_arguments)]
pub(super) fn toggle(
    ui: &mut egui::Ui,
    theme: &Theme,
    rect: Rect,
    icon_kind: Icon,
    label: &str,
    on: bool,
    enabled: bool,
    reason: &str,
) -> bool {
    let response = toggle_response(ui, theme, rect, icon_kind, label, on, enabled, reason);
    enabled && (response.clicked() || crate::ui::kit::key_activated(ui, &response))
}

/// The same button, but the caller keeps the response so it can anchor a menu.
#[allow(clippy::too_many_arguments)]
pub(super) fn toggle_response(
    ui: &mut egui::Ui,
    _theme: &Theme,
    rect: Rect,
    icon_kind: Icon,
    label: &str,
    on: bool,
    enabled: bool,
    reason: &str,
) -> egui::Response {
    let response = crate::ui::kit::toggle_at(
        ui,
        rect,
        egui::Id::unique(("toggle", label)),
        label,
        on,
        enabled,
        |painter, icon_rect, color| icon(painter, icon_rect, icon_kind, color),
    );
    if !enabled && !reason.is_empty() {
        return response.on_hover_text(reason);
    }
    response
}

/// A square icon button, used by the transport and the material row.
#[allow(clippy::too_many_arguments)]
pub(super) fn icon_button(
    ui: &mut egui::Ui,
    _theme: &Theme,
    rect: Rect,
    icon_kind: Icon,
    label: &str,
    on: bool,
    enabled: bool,
    reason: &str,
) -> bool {
    let response = crate::ui::kit::toggle_at(
        ui,
        rect,
        egui::Id::unique(("icon", label)),
        "",
        on,
        enabled,
        |painter, icon_rect, color| icon(painter, icon_rect, icon_kind, color),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, enabled, on, label.to_owned())
    });
    let clicked = enabled && (response.clicked() || crate::ui::kit::key_activated(ui, &response));
    if !enabled && !reason.is_empty() {
        response.on_hover_text(reason);
    }
    clicked
}
