//! How zones are painted: the bar over the tray while the player holds a zone.
use super::{
    Action,
    kit::{Align, Rect, Ui, id},
    sheet, theme,
};
use crate::{lang::t, tools::Brush};

const TALL: f32 = 32.0;
const WIDE: f32 = 88.0;
const PAD: f32 = 4.0;

fn brush_name(brush: Brush) -> &'static str {
    match brush {
        Brush::Small => t!("brush.small"),
        Brush::Medium => t!("brush.medium"),
        Brush::Large => t!("brush.large"),
        Brush::Block => t!("brush.block"),
    }
}

/// What to do with the pointer.
pub fn brush_note(brush: Brush) -> &'static str {
    match brush {
        Brush::Small => t!("brush.small_note"),
        Brush::Medium => t!("brush.medium_note"),
        Brush::Large => t!("brush.large_note"),
        Brush::Block => t!("brush.block_note"),
    }
}

/// Returns the top edge.
pub fn bar(ui: &mut Ui, now: Brush, cx: f32, bottom: f32, out: &mut Vec<Action>) -> f32 {
    let w = Brush::ALL.len() as f32 * WIDE + 2.0 * PAD;
    let area = Rect::new(cx - w / 2.0, bottom - TALL, w, TALL);
    ui.layer("zone bar", area, |ui| {
        ui.panel(area, sheet::CORNER);
        for (i, brush) in Brush::ALL.into_iter().enumerate() {
            let x = area.x + PAD + i as f32 * WIDE;
            let r = Rect::new(x, area.y + PAD, WIDE, TALL - 2.0 * PAD);
            let hit = ui.hit(id(("brush", brush)), r, true);
            let lit = f32::from(u8::from(brush == now));
            let lit = ui.ease(id(("brush", brush, "lit")), 0.0, lit, 18.0);
            if hit.warm > 0.01 {
                ui.pill(r, 7.0, theme::HOVER.fade(hit.warm));
            }
            if lit > 0.01 {
                ui.pill(r, 7.0, theme::MAIN.map(|p| p.fade(lit)));
            }
            let ink = theme::MUTED
                .mix(theme::WHITE, hit.warm)
                .mix(theme::INK, lit);
            let (align, style) = (Align::Centre, theme::LABEL);
            ui.line(align, r.cx(), r.cy(), style, ink, brush_name(brush));
            ui.hint(r, brush_note(brush));
            if hit.clicked {
                out.push(Action::SetBrush(brush));
            }
        }
    });
    area.y
}
