use crate::app::ui::theme;
use eframe::egui::{
    self, Color32, Frame, Id, Margin, Order, Pos2, Rect, RichText, Rounding, Stroke, Vec2,
};
use crate::app::window::*;
impl EditorApp {
    pub(in crate::app::window) fn draw_dock_drag_overlay(&mut self, ctx: &egui::Context) {
        let Some(drag_tab) = self.dragging_dock_tab else {
            return;
        };
        let ptr = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let screen = ctx.screen_rect();
        // Decide target drop side: explicit panel rects first, otherwise edge zones (even if closed!)
        let target_side = ptr.and_then(|pos| {
            if self.problems_panel_open && self.bottom_panel_rect.contains(pos) {
                Some(DockSide::Bottom)
            } else if self.terminal.open && self.right_panel_rect.contains(pos) {
                Some(DockSide::Right)
            } else if pos.y >= screen.bottom() - 130.0 && pos.x < screen.right() - 140.0 {
                Some(DockSide::Bottom)
            } else if pos.x >= screen.right() - 160.0 {
                Some(DockSide::Right)
            } else {
                None
            }
        });

        // Subtle blue drop zone preview border
        if let Some(side) = target_side {
            let preview_rect = match side {
                DockSide::Bottom => {
                    if self.problems_panel_open && self.bottom_panel_rect.is_positive() {
                        self.bottom_panel_rect
                    } else {
                        Rect::from_min_max(
                            Pos2::new(screen.left() + 60.0, screen.bottom() - 140.0),
                            Pos2::new(screen.right() - 16.0, screen.bottom() - 28.0),
                        )
                    }
                }
                DockSide::Right => {
                    if self.terminal.open && self.right_panel_rect.is_positive() {
                        self.right_panel_rect
                    } else {
                        Rect::from_min_max(
                            Pos2::new(screen.right() - 260.0, screen.top() + 40.0),
                            Pos2::new(screen.right() - 8.0, screen.bottom() - 28.0),
                        )
                    }
                }
            };
            ctx.layer_painter(egui::LayerId::new(
                Order::Foreground,
                Id::new("dock_drop_zone"),
            ))
            .rect(
                preview_rect,
                Rounding::same(8.0),
                Color32::from_rgba_unmultiplied(86, 156, 214, 28),
                Stroke::new(2.0_f32, theme::ACCENT_BLUE),
            );
        }

        // Floating ghost pill following cursor
        if let Some(pos) = ptr {
            let lbl = self.dock_tab_label(drag_tab);
            egui::Area::new(Id::new("dock_drag_ghost"))
                .order(Order::Tooltip)
                .fixed_pos(pos + Vec2::new(10.0, 10.0))
                .interactable(false)
                .show(ctx, |ui| {
                    Frame::none()
                        .fill(theme::BG_POPUP)
                        .stroke(Stroke::new(1.2_f32, theme::ACCENT_BLUE))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(10.0, 5.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(lbl).size(12.0).color(theme::TEXT_BRIGHT));
                        });
                });
        }

        if !ctx.input(|i| i.pointer.any_down()) {
            if let Some(side) = target_side {
                self.move_dock_tab(drag_tab, side);
            }
            self.dragging_dock_tab = None;
        } else {
            ctx.request_repaint();
        }
    }

}
