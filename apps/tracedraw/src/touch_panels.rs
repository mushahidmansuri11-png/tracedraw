//! The touch panel strip (a phone or tablet): a handle on the right edge
//! opens a strip of buttons that show or hide the bars (Toolbox, Palette,
//! Property, Standard, Status) one by one, and a Full button that hides them
//! all so the drawing has the screen. Full remembers which bars were shown
//! and brings them back on leaving Full. See docs/behavior/android.md.

use crate::app::App;
use crate::i18n::tr;
use crate::ui::bars::Bar;
use egui::{Context, Pos2, Ui};

/// The strip's state: whether it is open, Full mode, and the bars Full hid.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TouchPanels {
    pub strip_open: bool,
    pub full: bool,
    /// The visibility of each bar before Full hid them.
    pub saved: Vec<(Bar, bool)>,
}

/// The bars the strip shows buttons for.
pub const STRIP_BARS: [Bar; 5] = [Bar::Toolbox, Bar::Property, Bar::Standard, Bar::Palette, Bar::Status];

/// The language key of a bar's button on the strip.
pub fn strip_key(bar: Bar) -> &'static str {
    match bar {
        Bar::Toolbox => "touch_panels.toolbox",
        Bar::Property => "touch_panels.property",
        Bar::Standard => "touch_panels.standard",
        Bar::Palette => "touch_panels.palette",
        _ => "touch_panels.status",
    }
}

/// Full mode: hide the bars, or bring back the ones it hid.
pub fn toggle_full(app: &mut App) {
    if app.touch_panels.full {
        for (bar, on) in std::mem::take(&mut app.touch_panels.saved) {
            bar.set_visible(app, on);
        }
        app.touch_panels.full = false;
    } else {
        let saved: Vec<(Bar, bool)> = STRIP_BARS.iter().map(|b| (*b, b.visible(app))).collect();
        for b in STRIP_BARS {
            b.set_visible(app, false);
        }
        app.touch_panels.saved = saved;
        app.touch_panels.full = true;
    }
}

/// The handle on the right edge and, open, the strip of buttons beside it.
pub fn on_drawing(app: &mut App, ui: &mut Ui, canvas: egui::Rect) {
    let handle_at = Pos2::new(canvas.right() - 14.0, canvas.center().y);
    let open = app.touch_panels.strip_open;
    egui::Area::new(egui::Id::new("touch_panels_handle"))
        .order(egui::Order::Foreground)
        .fixed_pos(handle_at - egui::vec2(14.0, 22.0))
        .show(ui.ctx(), |ui| {
            let label = if open { "\u{bb}" } else { "\u{ab}" };
            if ui.add(egui::Button::new(label).min_size(egui::vec2(28.0, 44.0))).clicked() {
                app.touch_panels.strip_open = !open;
            }
        });
    if !app.touch_panels.strip_open {
        return;
    }
    egui::Area::new(egui::Id::new("touch_panels_strip"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(canvas.right() - 110.0, canvas.top() + 16.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(96.0);
                let full = app.touch_panels.full;
                if ui
                    .add(egui::Button::new(tr("touch_panels.full")).selected(full).min_size(egui::vec2(88.0, 40.0)))
                    .clicked()
                {
                    toggle_full(app);
                }
                for bar in STRIP_BARS {
                    let on = bar.visible(app);
                    if ui
                        .add(egui::Button::new(tr(strip_key(bar))).selected(on).min_size(egui::vec2(88.0, 40.0)))
                        .clicked()
                    {
                        bar.set_visible(app, !on);
                    }
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Full hides the bars and leaving Full brings back the ones that were on.
    #[test]
    fn full_hides_the_bars_and_gives_them_back() {
        let mut app = App::headless();
        app.show_welcome = false;
        Bar::Toolbox.set_visible(&mut app, true);
        Bar::Status.set_visible(&mut app, false);
        toggle_full(&mut app);
        assert!(app.touch_panels.full);
        assert!(!Bar::Toolbox.visible(&app));
        toggle_full(&mut app);
        assert!(!app.touch_panels.full);
        assert!(Bar::Toolbox.visible(&app), "shown before, shown after");
        assert!(!Bar::Status.visible(&app), "hidden before, hidden after");
    }
}
