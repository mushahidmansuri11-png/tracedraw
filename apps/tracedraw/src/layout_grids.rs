//! Grids for designing a logo, a page of a magazine or a poster, as
//! guidelines (Layout > Grids). The geometry is pure (millimetres in,
//! guidelines out); the App methods write the lines to the page in one undo
//! step and remember them, so applying a grid again replaces the one made
//! last. See docs/behavior/rulers-grid-guidelines.md.

use crate::app::App;
use tracedraw_core::document::{Guide, GuideLine};
use tracedraw_core::geometry::{Point, Rect};
use tracedraw_core::Command;

/// The most guidelines one grid makes.
pub const MAX_LINES: usize = 200;
const INV_PHI: f64 = 0.618_033_988_749_894_9;

fn same(a: &GuideLine, b: &GuideLine) -> bool {
    let close = |p: f64, q: f64| (p - q).abs() < 1e-9;
    match (a, b) {
        (GuideLine::Horizontal { y: p }, GuideLine::Horizontal { y: q }) => close(*p, *q),
        (GuideLine::Vertical { x: p }, GuideLine::Vertical { x: q }) => close(*p, *q),
        (
            GuideLine::Angled { x: px, y: py, angle: pa },
            GuideLine::Angled { x: qx, y: qy, angle: qa },
        ) => close(*px, *qx) && close(*py, *qy) && close(*pa, *qa),
        _ => false,
    }
}

fn push(out: &mut Vec<GuideLine>, line: GuideLine) {
    if out.len() < MAX_LINES && !out.iter().any(|o| same(o, &line)) {
        out.push(line);
    }
}

fn usable(b: &Rect) -> bool {
    [b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite()) && b.x1 > b.x0 && b.y1 > b.y0
}

/// Lines every `step` mm across `b` from its top left corner.
pub fn square(b: Rect, step: f64) -> Vec<GuideLine> {
    let mut out = Vec::new();
    if !usable(&b) || !(step.is_finite() && step > 0.0) {
        return out;
    }
    let mut x = b.x0;
    while x <= b.x1 + 1e-9 && out.len() < MAX_LINES {
        push(&mut out, GuideLine::Vertical { x });
        x += step;
    }
    let mut y = b.y0;
    while y <= b.y1 + 1e-9 && out.len() < MAX_LINES {
        push(&mut out, GuideLine::Horizontal { y });
        y += step;
    }
    out
}

/// Lines at 0.382 and 0.618 of the width and the height: the golden section.
pub fn golden(b: Rect) -> Vec<GuideLine> {
    let mut out = Vec::new();
    if !usable(&b) {
        return out;
    }
    for f in [1.0 - INV_PHI, INV_PHI] {
        push(&mut out, GuideLine::Vertical { x: b.x0 + b.width() * f });
        push(&mut out, GuideLine::Horizontal { y: b.y0 + b.height() * f });
    }
    out
}

/// Vertical lines and lines at 30 and 150 degrees, `step` mm apart.
pub fn isometric(b: Rect, step: f64) -> Vec<GuideLine> {
    let mut out = Vec::new();
    if !usable(&b) || !(step.is_finite() && step > 0.0) {
        return out;
    }
    let along = step / 30f64.to_radians().cos();
    let tan = 30f64.to_radians().tan();
    let mut x = b.x0;
    while x <= b.x1 + 1e-9 && out.len() < MAX_LINES {
        push(&mut out, GuideLine::Vertical { x });
        x += step;
    }
    let mut c = b.y0 - b.width() * tan;
    while c <= b.y1 + 1e-9 && out.len() < MAX_LINES {
        push(&mut out, GuideLine::Angled { x: b.x0, y: c, angle: 30.0 });
        c += along;
    }
    let mut c = b.y0;
    while c <= b.y1 + b.width() * tan + 1e-9 && out.len() < MAX_LINES {
        push(&mut out, GuideLine::Angled { x: b.x0, y: c, angle: 150.0 });
        c += along;
    }
    out
}

/// Centre lines, edges, diagonals of the box, and a vertical and horizontal
/// through each node: the construction lines of a logo.
pub fn construction(b: Rect, nodes: &[Point]) -> Vec<GuideLine> {
    let mut out = Vec::new();
    if !usable(&b) {
        return out;
    }
    let (cx, cy) = (b.x0 + b.width() / 2.0, b.y0 + b.height() / 2.0);
    for x in [b.x0, cx, b.x1] {
        push(&mut out, GuideLine::Vertical { x });
    }
    for y in [b.y0, cy, b.y1] {
        push(&mut out, GuideLine::Horizontal { y });
    }
    let a = b.height().atan2(b.width()).to_degrees();
    push(&mut out, GuideLine::Angled { x: b.x0, y: b.y0, angle: a });
    push(&mut out, GuideLine::Angled { x: b.x0, y: b.y1, angle: -a });
    for p in nodes.iter().filter(|p| p.x.is_finite() && p.y.is_finite()) {
        push(&mut out, GuideLine::Vertical { x: p.x });
        push(&mut out, GuideLine::Horizontal { y: p.y });
    }
    out
}

/// The thirds of `b` both ways: how a logomark and its logotype are placed.
pub fn lockup(b: Rect) -> Vec<GuideLine> {
    let mut out = Vec::new();
    if !usable(&b) {
        return out;
    }
    for f in [1.0 / 3.0, 2.0 / 3.0] {
        push(&mut out, GuideLine::Vertical { x: b.x0 + b.width() * f });
        push(&mut out, GuideLine::Horizontal { y: b.y0 + b.height() * f });
    }
    out
}

/// Lines `x` mm outside each edge of `b`: the clearspace round a logo.
pub fn clearspace(b: Rect, x: f64) -> Vec<GuideLine> {
    let mut out = Vec::new();
    if !usable(&b) || !(x.is_finite() && x > 0.0) {
        return out;
    }
    push(&mut out, GuideLine::Vertical { x: b.x0 - x });
    push(&mut out, GuideLine::Vertical { x: b.x1 + x });
    push(&mut out, GuideLine::Horizontal { y: b.y0 - x });
    push(&mut out, GuideLine::Horizontal { y: b.y1 + x });
    out
}

/// Columns, rows, gutter and margin of a magazine or poster page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageGridForm {
    pub columns: u32,
    pub rows: u32,
    pub gutter: f64,
    pub margin: f64,
}

impl Default for PageGridForm {
    fn default() -> Self {
        PageGridForm {
            columns: 3,
            rows: 1,
            gutter: 5.0,
            margin: 10.0,
        }
    }
}

/// The edges of each column and row inside the margins. Empty when the
/// margins and gutters leave no room.
pub fn page_grid(page: Rect, f: PageGridForm) -> Vec<GuideLine> {
    let mut out = Vec::new();
    if !usable(&page) || f.columns == 0 || f.rows == 0 {
        return out;
    }
    let (m, g) = (f.margin.max(0.0), f.gutter.max(0.0));
    if !(m.is_finite() && g.is_finite()) {
        return out;
    }
    let (cols, rows) = (f.columns as f64, f.rows as f64);
    let cw = (page.width() - 2.0 * m - (cols - 1.0) * g) / cols;
    let rh = (page.height() - 2.0 * m - (rows - 1.0) * g) / rows;
    if cw <= 0.0 || rh <= 0.0 {
        return out;
    }
    for i in 0..f.columns {
        let left = page.x0 + m + i as f64 * (cw + g);
        push(&mut out, GuideLine::Vertical { x: left });
        push(&mut out, GuideLine::Vertical { x: left + cw });
    }
    for j in 0..f.rows {
        let top = page.y0 + m + j as f64 * (rh + g);
        push(&mut out, GuideLine::Horizontal { y: top });
        push(&mut out, GuideLine::Horizontal { y: top + rh });
    }
    out
}

impl App {
    /// Write `lines` to the page in one undo step, taking away the lines of
    /// the grid made last first.
    pub fn apply_grid_lines(&mut self, lines: Vec<GuideLine>, label: &'static str) -> usize {
        let page = self.page;
        let Ok(p) = self.doc().page(page) else {
            return 0;
        };
        let mut guides: Vec<Guide> = p
            .guides
            .iter()
            .filter(|g| !self.grid_lines.iter().any(|l| same(l, &g.line)))
            .cloned()
            .collect();
        let mut added = 0;
        for l in &lines {
            if !guides.iter().any(|g| same(&g.line, l)) {
                guides.push(Guide::from(*l));
                added += 1;
            }
        }
        let cmds = vec![Command::SetGuides { page, guides }];
        if let Err(e) = self.engine.run_batch(label, &cmds) {
            self.status = format!("{label}: {e}");
            return 0;
        }
        self.grid_lines = lines;
        added
    }

    /// Take away the grid made last.
    pub fn clear_grid_lines(&mut self) -> usize {
        let n = self.grid_lines.len();
        if n > 0 {
            self.apply_grid_lines(Vec::new(), "Clear Grid");
        }
        n
    }

    /// The page's box in millimetres.
    pub fn page_box(&self) -> Option<Rect> {
        let p = self.doc().page(self.page).ok()?;
        Some(Rect::new(0.0, 0.0, p.size.width, p.size.height))
    }

    /// The selection's box and node positions, for the construction grid.
    pub fn selection_geometry(&self) -> Option<(Rect, Vec<Point>)> {
        let bounds = self.selection_bounds()?;
        let mut nodes = Vec::new();
        for s in self.selected_shapes() {
            for n in tracedraw_core::nodes::nodes(&s.page_path()) {
                nodes.push(n.pos);
            }
        }
        Some((bounds, nodes))
    }
}

/// The magazine and poster grid window: columns, rows, gutter, margin.
pub fn page_grid_window(app: &mut App, ctx: &egui::Context) {
    if !app.show_page_grid {
        return;
    }
    let mut open = true;
    let (mut apply, mut clear) = (false, false);
    egui::Window::new(crate::i18n::tr("layout_grids.title"))
        .open(&mut open)
        .resizable(false)
        .show(ctx, |ui| {
            let f = &mut app.page_grid;
            ui.add(egui::Slider::new(&mut f.columns, 1..=24).text(crate::i18n::tr("layout_grids.columns")));
            ui.add(egui::Slider::new(&mut f.rows, 1..=24).text(crate::i18n::tr("layout_grids.rows")));
            ui.add(egui::Slider::new(&mut f.gutter, 0.0..=50.0).suffix(" mm").text(crate::i18n::tr("layout_grids.gutter")));
            ui.add(egui::Slider::new(&mut f.margin, 0.0..=80.0).suffix(" mm").text(crate::i18n::tr("layout_grids.margin")));
            ui.horizontal_wrapped(|ui| {
                apply = ui.button(crate::i18n::tr("layout_grids.apply")).clicked();
                clear = ui.button(crate::i18n::tr("layout_grids.clear")).clicked();
            });
        });
    if apply {
        if let Some(b) = app.page_box() {
            let lines = page_grid(b, app.page_grid);
            app.apply_grid_lines(lines, "Page Grid");
        }
    }
    if clear {
        app.clear_grid_lines();
    }
    if !open {
        app.show_page_grid = false;
    }
}

/// The Layout > Grids entries (called from the Layout menu).
pub fn grids_menu(ui: &mut egui::Ui, app: &mut App) {
    use crate::ui::menus::{item, sep, sub};
    sub(ui, "menu.layout.grids", |ui| {
        let page = app.page_box();
        let geom = app.selection_geometry();
        let (cell, clear_mm) = (app.logo_cell, app.clearspace_mm);
        if item(ui, "menu.layout.grid_square", "", page.is_some()) {
            if let Some(b) = page {
                app.apply_grid_lines(square(b, cell), "Square Grid");
            }
        }
        if item(ui, "menu.layout.grid_isometric", "", page.is_some()) {
            if let Some(b) = page {
                app.apply_grid_lines(isometric(b, 20.0), "Isometric Grid");
            }
        }
        if item(ui, "menu.layout.grid_golden", "", page.is_some()) {
            if let Some(b) = page {
                app.apply_grid_lines(golden(b), "Golden Ratio Grid");
            }
        }
        sep(ui);
        if item(ui, "menu.layout.grid_construction", "", geom.is_some()) {
            if let Some((b, nodes)) = &geom {
                app.apply_grid_lines(construction(*b, nodes), "Construction Grid");
            }
        }
        if item(ui, "menu.layout.grid_lockup", "", geom.is_some()) {
            if let Some((b, _)) = &geom {
                app.apply_grid_lines(lockup(*b), "Lockup Grid");
            }
        }
        if item(ui, "menu.layout.grid_clearspace", "", geom.is_some()) {
            if let Some((b, _)) = &geom {
                app.apply_grid_lines(clearspace(*b, clear_mm), "Clearspace Grid");
            }
        }
        sep(ui);
        if item(ui, "menu.layout.grid_page", "", true) {
            app.show_page_grid = true;
        }
        if item(ui, "menu.layout.grid_clear", "", !app.grid_lines.is_empty()) {
            app.clear_grid_lines();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a4() -> Rect {
        Rect::new(0.0, 0.0, 210.0, 297.0)
    }

    /// A magazine grid of 3 columns, 5 mm gutters, 10 mm margins on A4 wide.
    #[test]
    fn page_grid_makes_columns_inside_the_margins() {
        let g = page_grid(a4(), PageGridForm { columns: 3, rows: 1, gutter: 5.0, margin: 10.0 });
        for x in [10.0, 70.0, 75.0, 135.0, 140.0, 200.0] {
            assert!(g.contains(&GuideLine::Vertical { x }), "{x}");
        }
        assert!(g.contains(&GuideLine::Horizontal { y: 10.0 }));
        assert!(page_grid(a4(), PageGridForm { columns: 0, rows: 1, gutter: 5.0, margin: 10.0 }).is_empty());
    }

    /// Square cells, golden lines, lockup thirds and clearspace land where
    /// they should.
    #[test]
    fn logo_grids_place_their_lines() {
        let s = square(Rect::new(0.0, 0.0, 30.0, 20.0), 10.0);
        assert!(s.contains(&GuideLine::Vertical { x: 20.0 }));
        assert!(square(a4(), f64::NAN).is_empty());
        let l = lockup(Rect::new(10.0, 10.0, 40.0, 25.0));
        assert!(l.contains(&GuideLine::Vertical { x: 20.0 }));
        let c = clearspace(Rect::new(10.0, 10.0, 40.0, 25.0), 5.0);
        assert_eq!(c.len(), 4);
        assert!(c.contains(&GuideLine::Vertical { x: 5.0 }));
        assert!(golden(a4()).iter().any(|l| matches!(l, GuideLine::Vertical { x } if (x - 210.0 * 0.381_966).abs() < 0.01)));
    }

    /// The line count stays under the cap however small the cells.
    #[test]
    fn a_grid_stops_at_the_cap() {
        assert!(square(Rect::new(0.0, 0.0, 1000.0, 1000.0), 0.5).len() <= MAX_LINES);
    }
}
