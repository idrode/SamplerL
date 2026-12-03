//! Dibujado de la interfaz. Cada panel es una función que lee el
//! [`ViewModel`] (o, el editor, su propio texto) y nunca el audio.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Widget, Wrap};

use crate::app::App;
use crate::model::{
    BlockPickerView, BrowserView, ClashTableView, CompletionView, PaletteView, SlotsView,
    TimelineView, ViewModel, Waveform, fx_text, fx_text_named,
};
use crate::theme;

// Colores del tema (ver `crate::theme`).
pub fn error_color() -> Color {
    theme::get().error
}
/// Fondo de la línea con error (rojo oscuro de la paleta de 256 colores).
pub fn error_line() -> Color {
    theme::get().error_line
}
/// Texto subrayado de un paso con error en `steps("...")`.
pub fn diagnostic() -> Color {
    theme::get().diagnostic
}
pub fn warning_color() -> Color {
    theme::get().warning
}
pub fn accent() -> Color {
    theme::get().accent
}
pub fn dim() -> Color {
    theme::get().dim
}
pub fn wave_color() -> Color {
    theme::get().wave
}
pub fn slice_color() -> Color {
    theme::get().slice
}
fn playing_color() -> Color {
    theme::get().playing
}
fn meter_color() -> Color {
    theme::get().meter
}
/// El texto sobre un fondo de color (lo elegido, `MUTE`, avisos...).
pub fn on_accent() -> Color {
    theme::get().on_accent
}

/// Las visualizaciones que van en su panel (no junto al código).
pub fn stacked_viz(view: &ViewModel) -> Vec<crate::viz::VizView> {
    view.viz
        .iter()
        .filter(|p| p.line.is_none())
        .map(|p| p.view.clone())
        .collect()
}

/// Las visualizaciones junto al código: a la derecha de su fila del
/// texto, si se ve, encima del editor (`area`, el de dentro de su borde,
/// con el texto desde `top`/`left` y empezando en `text_x`): detrás del
/// final de esa línea si caben al menos 16 columnas; si no, pegadas a la
/// derecha.
fn draw_inline_viz(
    frame: &mut Frame,
    view: &ViewModel,
    area: Rect,
    (top, left, text_x): (usize, usize, u16),
    lines: &[String],
) {
    let widest = crate::viz::INLINE_WIDTH.min(area.width / 2);
    if widest < 8 {
        return;
    }
    for placed in &view.viz {
        let Some(line) = placed.line else { continue };
        let Some(row) = line.checked_sub(top) else {
            continue;
        };
        let y = area.y + row as u16;
        if y >= area.bottom() {
            continue;
        }
        let end = lines
            .get(line)
            .map_or(0, |l| l.chars().count().saturating_sub(left)) as u16;
        let after = text_x.saturating_add(end).saturating_add(2);
        let x = if area.right().saturating_sub(after) >= 16 {
            after.max(area.right() - widest)
        } else {
            area.right() - widest
        };
        let height = placed.view.height().min(area.bottom() - y);
        let rect = Rect {
            x,
            y,
            width: area.right() - x,
            height,
        };
        frame.render_widget(
            crate::viz::VizPanels(std::slice::from_ref(&placed.view)),
            rect,
        );
    }
}

/// El borde de un panel: con el foco, en el color `borde_foco` y el
/// título en negrita; sin él, en `borde`.
pub fn panel_block<'a>(view: &ViewModel, panel: crate::focus::Panel) -> Block<'a> {
    let theme = crate::theme::get();
    if view.focus == panel {
        Block::bordered()
            .border_style(Style::new().fg(theme.border_focus))
            .title_style(Style::new().fg(theme.border_focus).bold())
    } else {
        Block::bordered().border_style(Style::new().fg(theme.border))
    }
}

/// Dibuja toda la interfaz (ver [`crate::screen`]).
pub fn draw(frame: &mut Frame, app: &mut App) {
    themed(frame, |frame| crate::screen::draw(frame, app));
}

/// Dibuja un cuadro con el tema: el fondo y el texto del tema en toda la
/// pantalla antes (si se pinta) y los atributos apagados quitados después.
/// Lo usan todas las ventanas.
pub fn themed(frame: &mut Frame, draw: impl FnOnce(&mut Frame)) {
    let area = frame.area();
    theme::paint_background(frame.buffer_mut(), area);
    draw(frame);
    theme::finish(frame.buffer_mut());
}

/// Tabla de choques de frecuencia del último análisis (la de
/// `--analyze-masking`), en la ventana principal sin editor: una fila por
/// pareja y una columna por banda que choca, con la puntuación en rojo si
/// es fuerte, en amarillo si es media y normal si es leve (`·` suenan las
/// dos sin chocar, `-` banda vacía), y en el acento las parejas de la
/// pista seleccionada. Si la tabla no cabe, la lista de choques del más
/// fuerte al más débil. Si se ha cargado otra cosa después, lo avisa.
pub struct ClashPanel<'a>(pub &'a ViewModel);

/// Ancho de una columna de banda (` 1.25k`).
const CLASH_COLUMN: u16 = 6;
impl ClashPanel<'_> {
    fn pair(a: &str, b: &str) -> String {
        format!("{a} × {b}")
    }

    fn names_width(table: &ClashTableView) -> u16 {
        table
            .rows
            .iter()
            .map(|r| Self::pair(&r.a, &r.b).chars().count() as u16)
            .max()
            .unwrap_or(0)
    }
}

/// Color de la puntuación de un choque según lo fuerte que es.
fn clash_style(score: f32) -> Style {
    match script::masking::strength(score) {
        "fuerte" => Style::new().fg(error_color()).bold(),
        "medio" => Style::new().fg(warning_color()),
        _ => Style::new(),
    }
}

impl ClashPanel<'_> {
    /// Lo dibuja y, con la matriz, dice dónde quedó cada cosa (para el
    /// ratón).
    pub fn render_with_layout(
        self,
        area: Rect,
        buf: &mut Buffer,
    ) -> Option<crate::clash::MatrixLayout> {
        let view = self.0;
        let table = view.clash_table.as_ref()?;
        let matrix = table.matrix.as_ref()?;
        let title = if table.live {
            format!(" choques · en vivo · {:.0} s ", table.seconds)
        } else {
            format!(" choques · {} ", script::bars_text(table.bars))
        };
        let selected = view
            .selected
            .and_then(|i| view.tracks.get(i))
            .map(|t| t.name.as_str());
        Some(
            crate::clash::MatrixPanel {
                view: matrix,
                title,
                stale: table.stale,
                selected_track: selected,
            }
            .render_with_layout(area, buf),
        )
    }
}

impl Widget for ClashPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let Some(table) = &view.clash_table else {
            return;
        };
        if table.matrix.is_some() {
            self.render_with_layout(area, buf);
            return;
        }
        let border = if table.stale {
            Style::new().fg(warning_color())
        } else {
            Style::new()
        };
        let block = Block::bordered()
            .border_style(border)
            .title(format!(" choques · {} ", script::bars_text(table.bars)));
        let mut inner = block.inner(area);
        block.render(area, buf);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        // Abajo, el aviso de que es de antes de la última carga.
        if table.stale {
            let y = inner.y + inner.height - 1;
            buf.set_stringn(
                inner.x,
                y,
                "⚠ de una carga anterior",
                inner.width as usize,
                Style::new().fg(warning_color()),
            );
            inner.height -= 1;
        }
        if table.rows.is_empty() {
            buf.set_stringn(
                inner.x,
                inner.y,
                format!("sin choques entre {} pistas", table.tracks),
                inner.width as usize,
                Style::new().fg(dim()),
            );
            return;
        }
        let selected = view
            .selected
            .and_then(|i| view.tracks.get(i))
            .map(|t| t.name.as_str());
        let name_style = |a: &str, b: &str| {
            if selected.is_some_and(|s| s == a || s == b) {
                Style::new().fg(accent()).bold()
            } else {
                Style::new()
            }
        };
        let names = ClashPanel::names_width(table);
        let grid = names + CLASH_COLUMN * table.bands.len() as u16;
        let width = inner.width as usize;
        if grid <= inner.width && table.rows.len() < inner.height as usize {
            // La tabla: cabecera con las bandas y una fila por pareja.
            for (i, band) in table.bands.iter().enumerate() {
                let x = inner.x + names + i as u16 * CLASH_COLUMN;
                buf.set_string(x, inner.y, format!(" {band:>5}"), Style::new().fg(dim()));
            }
            for (row, y) in table.rows.iter().zip(inner.y + 1..) {
                buf.set_string(
                    inner.x,
                    y,
                    ClashPanel::pair(&row.a, &row.b),
                    name_style(&row.a, &row.b),
                );
                for (i, cell) in row.cells.iter().enumerate() {
                    let x = inner.x + names + i as u16 * CLASH_COLUMN;
                    let style = match cell {
                        script::masking::Cell::Clash(score) => clash_style(*score),
                        _ => Style::new().fg(dim()),
                    };
                    buf.set_string(x, y, format!(" {:>5}", cell.text()), style);
                }
            }
            return;
        }
        // La lista, del más fuerte al más débil; si no caben, cuántos
        // faltan en la última fila.
        let rows = inner.height as usize;
        let shown = if table.clashes.len() > rows {
            rows.saturating_sub(1)
        } else {
            table.clashes.len()
        };
        let pair_width = table
            .clashes
            .iter()
            .map(|(a, b, _, _)| ClashPanel::pair(a, b).chars().count())
            .max()
            .unwrap_or(0);
        for ((a, b, band, score), y) in table.clashes.iter().take(shown).zip(inner.y..) {
            let pair = ClashPanel::pair(a, b);
            let line = Line::from(vec![
                Span::styled(format!("{pair:<pair_width$}"), name_style(a, b)),
                Span::styled(format!("  {band:>5} Hz  "), Style::new().fg(dim())),
                Span::styled(script::masking::score_text(*score), clash_style(*score)),
            ]);
            buf.set_line(inner.x, y, &line, inner.width);
        }
        if shown < table.clashes.len() && rows > 0 {
            buf.set_stringn(
                inner.x,
                inner.y + shown as u16,
                format!("… y {} más", table.clashes.len() - shown),
                width,
                Style::new().fg(dim()),
            );
        }
    }
}

/// Dibuja el editor en su propia ventana (`tui --window-editor`): con
/// alto, la barra de menús y la cabecera con lo que suena en la principal
/// arriba; el editor; las visualizaciones de su panel (las dibuja la
/// principal); la línea del enlace; y el mensaje y las teclas (en una sola
/// línea si no hay alto).
pub fn draw_editor_window(frame: &mut Frame, app: &mut App) {
    themed(frame, |frame| draw_editor_window_inner(frame, app));
}

fn draw_editor_window_inner(frame: &mut Frame, app: &mut App) {
    let view = app.view();
    let screen = frame.area();
    let roomy = screen.height >= 20;
    let stacked = stacked_viz(&view);
    let viz_height = crate::viz::total_height(&stacked).min(screen.height / 2);
    let [menu, header, main, viz, link, message, help] = Layout::vertical([
        Constraint::Length(u16::from(roomy)),
        Constraint::Length(u16::from(screen.height >= 12)),
        Constraint::Min(3),
        Constraint::Length(viz_height),
        Constraint::Length(1),
        Constraint::Length(u16::from(roomy)),
        Constraint::Length(1),
    ])
    .areas(screen);
    let mut grid = crate::layout::Grid::empty(screen);
    if menu.height > 0 {
        grid.menu = Some(menu);
        crate::menu::MenuBar {
            open: view.menu.as_ref().map(|m| m.open),
            hint: "F10 menú · F1 paleta ",
        }
        .render(menu, frame.buffer_mut());
    }
    if header.height > 0 {
        crate::screen::Header(&view).render(header, frame.buffer_mut());
    }
    if !stacked.is_empty() {
        frame.render_widget(crate::viz::VizPanels(&stacked), viz);
    }
    let popup = draw_editor(frame, app, &view, main);
    grid.editor = Some(main);
    let text = view.link.clone().unwrap_or_default();
    let color = if text.starts_with('✗') {
        warning_color()
    } else {
        accent()
    };
    frame.render_widget(Line::from(text).fg(color), link);
    if roomy {
        frame.render_widget(crate::screen::MessageLine(&view), message);
        frame.render_widget(crate::screen::KeysLine(&view), help);
    } else {
        frame.render_widget(HelpLine(&view), help);
    }
    draw_popups(frame, &view, popup);
    if let Some(open) = &view.menu {
        let bar = grid.menu.unwrap_or(Rect {
            height: 1,
            ..screen
        });
        crate::menu::MenuBar {
            open: Some(open.open),
            hint: "F10 menú · F1 paleta ",
        }
        .render(bar, frame.buffer_mut());
        let area = crate::menu::dropdown_area(screen, bar, open);
        crate::menu::Dropdown(open).draw(screen, area, frame.buffer_mut());
    }
    app.set_grid(grid);
    if crate::theme::ascii() {
        crate::screen::to_ascii(frame.buffer_mut());
    }
}

/// Lo que se abre encima de los paneles.
pub fn draw_popups(frame: &mut Frame, view: &ViewModel, popup: Option<Rect>) {
    // El autocompletado, encima de todo (puede salirse del editor).
    if let (Some(completion), Some(area)) = (&view.completion, popup) {
        frame.render_widget(CompletionPopup(completion), area);
    }
    if let Some(palette) = &view.palette {
        frame.render_widget(PalettePopup(palette), palette_area(frame.area()));
    }
    if let Some(slots) = &view.slots {
        frame.render_widget(SlotsPopup(slots), slots_area(frame.area()));
    }
    if let Some(selected) = view.macro_panel {
        frame.render_widget(
            MacrosPopup(&view.macros, selected),
            macros_area(frame.area(), view.macros.len()),
        );
    }
    if let Some(browser) = &view.browser {
        frame.render_widget(BrowserPopup(browser), palette_area(frame.area()));
    }
    if let Some(key) = &view.key {
        frame.render_widget(
            crate::key_panel::KeyPopup(key),
            crate::key_panel::popup_area(frame.area(), key),
        );
    }
    if let Some(popup) = &view.devices {
        frame.render_widget(
            crate::devices_panel::DevicesPanel {
                view: &popup.view,
                cursor: popup.cursor,
                lit: popup.lit,
                title: "dispositivos",
            },
            crate::devices_panel::popup_area(frame.area(), &popup.view),
        );
    }
    if let Some(picker) = &view.block_picker {
        frame.render_widget(BlockPickerPopup(picker), picker_area(frame.area(), picker));
    }
    if let Some(picker) = &view.versions {
        frame.render_widget(BlockPickerPopup(picker), picker_area(frame.area(), picker));
    }
    if let Some(picker) = &view.themes {
        frame.render_widget(BlockPickerPopup(picker), picker_area(frame.area(), picker));
    }
    if let Some(picker) = &view.masking {
        frame.render_widget(BlockPickerPopup(picker), picker_area(frame.area(), picker));
    }
    if let Some(picker) = &view.knob_picker {
        frame.render_widget(BlockPickerPopup(picker), picker_area(frame.area(), picker));
    }
    if let Some(knobs) = &view.knobs {
        frame.render_widget(
            KnobsPopup(knobs),
            knobs_area(frame.area(), knobs.rows.len()),
        );
    }
}

/// Sitio de las ranuras: centradas arriba, una fila por ranura.
pub fn slots_area(screen: Rect) -> Rect {
    let width = screen.width.saturating_sub(4).min(72);
    let height = (crate::app::SLOTS as u16 + 2).min(screen.height);
    Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height).min(2),
        width,
        height,
    }
}

/// Sitio del panel de las macros: centrado arriba, una fila por macro.
pub fn macros_area(screen: Rect, count: usize) -> Rect {
    let width = screen.width.saturating_sub(4).min(60);
    let height = (count as u16 + 2).min(screen.height);
    Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height).min(2),
        width,
        height,
    }
}

/// Sitio de la lista de mandos: centrada arriba, una fila por mando.
pub fn knobs_area(screen: Rect, count: usize) -> Rect {
    let width = screen.width.saturating_sub(4).min(96);
    let height = (count as u16 + 2).min(screen.height);
    Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height).min(2),
        width,
        height,
    }
}

/// Los mandos MIDI: el parámetro, el mando y el rango; el elegido,
/// marcado.
pub struct KnobsPopup<'a>(pub &'a crate::model::KnobsView);

impl Widget for KnobsPopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        theme::ClearPopup.render(area, buf);
        let block = Block::bordered()
            .border_style(Style::new().fg(accent()))
            .title(" mandos MIDI · Supr c l Enter · Esc ");
        let width = view
            .rows
            .iter()
            .map(|(t, _, _)| t.chars().count())
            .max()
            .unwrap_or(0);
        let lines: Vec<Line> = view
            .rows
            .iter()
            .enumerate()
            .map(|(i, (target, source, range))| {
                let mut name = Span::from(format!("{target:<width$}  "));
                if i == view.selected {
                    name = name.bold().fg(accent());
                }
                Line::from(vec![
                    Span::from(format!(" {} ", i + 1)).fg(accent()).bold(),
                    name,
                    Span::from(format!("{source}  ")).fg(dim()),
                    Span::raw(range.clone()),
                ])
            })
            .collect();
        Paragraph::new(lines).block(block).render(area, buf);
    }
}

/// Las macros con su valor en una barra; la elegida, marcada.
pub struct MacrosPopup<'a>(pub &'a [(String, f32)], pub usize);

impl Widget for MacrosPopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let MacrosPopup(macros, selected) = self;
        theme::ClearPopup.render(area, buf);
        let block = Block::bordered()
            .border_style(Style::new().fg(accent()))
            .title(" macros · ←→ -+ 0-9 · Esc ");
        let name_width = macros
            .iter()
            .map(|(n, _)| n.chars().count())
            .max()
            .unwrap_or(0);
        let bar = (block.inner(area).width as usize).saturating_sub(name_width + 11);
        let lines: Vec<Line> = macros
            .iter()
            .enumerate()
            .map(|(i, (name, value))| {
                let number = Span::from(format!(" {} ", i + 1)).fg(accent()).bold();
                let mut name = Span::from(format!("{name:<name_width$} "));
                if i == selected {
                    name = name.bold().fg(accent());
                }
                Line::from(vec![
                    number,
                    name,
                    Span::from(meter(*value, bar)).fg(accent()),
                    Span::raw(format!(" {value:.2}")),
                ])
            })
            .collect();
        Paragraph::new(lines).block(block).render(area, buf);
    }
}

/// Ranuras rápidas: número, cuántas líneas tiene y la primera con texto.
pub struct SlotsPopup<'a>(pub &'a SlotsView);

impl Widget for SlotsPopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        theme::ClearPopup.render(area, buf);
        let block = Block::bordered()
            .border_style(Style::new().fg(accent()))
            .title(format!(" {} · 1-9 · Esc ", view.title));
        let lines: Vec<Line> = view
            .items
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let number = Span::from(format!(" {} ", i + 1)).fg(accent()).bold();
                match slot {
                    None => Line::from(vec![number, Span::from("vacía").fg(dim())]),
                    Some(lines) => {
                        let first = lines.iter().find(|l| !l.trim().is_empty());
                        // Cuántas líneas, delante (la primera puede no caber).
                        let count = match lines.len() {
                            0 | 1 => String::new(),
                            n => format!("{n} líneas · "),
                        };
                        Line::from(vec![
                            number,
                            Span::from(count).fg(dim()),
                            Span::raw(first.map_or("", |l| l.trim()).to_string()),
                        ])
                    }
                }
            })
            .collect();
        Paragraph::new(lines).block(block).render(area, buf);
    }
}

/// Explorador de samples: lo escrito, los WAV que coinciden y lo que se sabe
/// del elegido.
pub struct BrowserPopup<'a>(pub &'a BrowserView);

impl Widget for BrowserPopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        theme::ClearPopup.render(area, buf);
        let block = Block::bordered()
            .border_style(Style::new().fg(accent()))
            .title(format!(" samples · {} · ↑↓ Tab Enter Esc ", view.folder));
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.height < 4 {
            return;
        }
        let width = inner.width as usize;
        let mut lines = vec![
            Line::from(vec![
                Span::from("› ").fg(accent()).bold(),
                Span::raw(format!("{}█", view.query)),
            ]),
            Line::from("─".repeat(width)).fg(dim()),
        ];
        let rows = (inner.height as usize).saturating_sub(4);
        let first = view.selected.saturating_sub(rows.saturating_sub(1));
        if view.items.is_empty() {
            lines.push(Line::from(" ningún WAV coincide").fg(dim()));
        }
        for (i, name) in view.items.iter().enumerate().skip(first).take(rows) {
            let line = Line::raw(format!(" {name}"));
            lines.push(if i == view.selected {
                line.style(Style::new().fg(on_accent()).bg(accent()))
            } else {
                line
            });
        }
        while lines.len() < rows + 2 {
            lines.push(Line::raw(""));
        }
        lines.push(Line::from("─".repeat(width)).fg(dim()));
        lines.push(Line::from(view.info.clone()).fg(dim()));
        Paragraph::new(lines).render(inner, buf);
    }
}

/// Filas de bloques visibles en el selector.
const PICKER_ROWS: u16 = 8;

/// Líneas de vista previa que se intentan mostrar en el selector.
const PICKER_PREVIEW: usize = 16;

/// Sitio del selector de bloques: centrado arriba, como mucho 90 columnas;
/// de alto, la lista y la vista previa del elegido (hasta
/// [`PICKER_PREVIEW`] líneas), sin salirse de la pantalla.
pub fn picker_area(screen: Rect, view: &BlockPickerView) -> Rect {
    let width = screen.width.saturating_sub(4).min(90);
    let preview = view.preview.len().clamp(3, PICKER_PREVIEW) as u16;
    let confirm = u16::from(!view.confirm.is_empty());
    let height = (PICKER_ROWS + preview + confirm + 6).min(screen.height.saturating_sub(2));
    Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height).min(1),
        width,
        height,
    }
}

/// Selector de bloques: lo escrito, los que coinciden (con su carpeta y
/// sus etiquetas), la descripción y el texto del elegido.
pub struct BlockPickerPopup<'a>(pub &'a BlockPickerView);

impl Widget for BlockPickerPopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        theme::ClearPopup.render(area, buf);
        let block = Block::bordered()
            .border_style(Style::new().fg(accent()))
            .title(format!(" {} · ↑↓ Enter Esc ", view.title));
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.height < 4 {
            return;
        }
        let width = inner.width as usize;
        let mut lines = vec![
            Line::from(vec![
                Span::from("› ").fg(accent()).bold(),
                Span::raw(format!("{}█", view.query)),
            ]),
            Line::from("─".repeat(width)).fg(dim()),
        ];
        let rows = (PICKER_ROWS as usize).min(inner.height as usize - 3);
        let first = view.selected.saturating_sub(rows.saturating_sub(1));
        if view.items.is_empty() {
            lines.push(Line::from(" ningún bloque coincide").fg(dim()));
        }
        for (i, (name, scope, tags)) in view.items.iter().enumerate().skip(first).take(rows) {
            let detail = format!("{tags} {scope} ");
            let pad = width.saturating_sub(name.chars().count() + detail.chars().count() + 1);
            let line = Line::from(vec![
                Span::raw(format!(" {name}{}", " ".repeat(pad))),
                Span::from(detail).fg(dim()),
            ]);
            lines.push(if i == view.selected {
                line.style(Style::new().fg(on_accent()).bg(accent()))
            } else {
                line
            });
        }
        while lines.len() < rows + 2 {
            lines.push(Line::raw(""));
        }
        lines.push(Line::from("─".repeat(width)).fg(dim()));
        if !view.confirm.is_empty() {
            lines.push(Line::from(view.confirm.clone()).fg(warning_color()).bold());
        }
        if !view.description.is_empty() {
            lines.push(Line::from(view.description.clone()).italic());
        }
        let room = (inner.height as usize).saturating_sub(lines.len());
        let shown = view.preview.len().min(room);
        for (i, text) in view.preview.iter().take(shown).enumerate() {
            if i + 1 == shown && shown < view.preview.len() {
                lines.push(
                    Line::from(format!("… ({} líneas más)", view.preview.len() - i)).fg(dim()),
                );
            } else {
                lines.push(Line::from(text.clone()).fg(theme::get().info));
            }
        }
        Paragraph::new(lines).render(inner, buf);
    }
}

/// Filas de opciones visibles en la paleta.
const PALETTE_ROWS: u16 = 12;

/// Sitio de la paleta: centrada arriba, como mucho 72 columnas.
pub fn palette_area(screen: Rect) -> Rect {
    let width = screen.width.saturating_sub(4).min(72);
    let height = (PALETTE_ROWS + 6).min(screen.height);
    Rect {
        x: screen.x + (screen.width - width) / 2,
        y: screen.y + (screen.height - height).min(2),
        width,
        height,
    }
}

/// Paleta de comandos: lo escrito, las acciones que coinciden (con su
/// atajo) y la descripción de la elegida.
pub struct PalettePopup<'a>(pub &'a PaletteView);

impl Widget for PalettePopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        theme::ClearPopup.render(area, buf);
        let block = Block::bordered()
            .border_style(Style::new().fg(accent()))
            .title(" paleta de comandos · ↑↓ Enter Esc ");
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.height < 3 {
            return;
        }
        let width = inner.width as usize;
        let mut lines = vec![
            Line::from(vec![
                Span::from("› ").fg(accent()).bold(),
                Span::raw(format!("{}█", view.query)),
            ]),
            Line::from("─".repeat(width)).fg(dim()),
        ];
        let rows = (inner.height as usize)
            .saturating_sub(4)
            .min(PALETTE_ROWS as usize);
        let first = view.selected.saturating_sub(rows.saturating_sub(1));
        if view.items.is_empty() {
            lines.push(Line::from(" ninguna acción coincide").fg(dim()));
        }
        for (i, (name, keys)) in view.items.iter().enumerate().skip(first).take(rows) {
            let pad = width.saturating_sub(name.chars().count() + keys.chars().count() + 2);
            let line = Line::from(vec![
                Span::raw(format!(" {name}{}", " ".repeat(pad))),
                Span::from(format!("{keys} ")).fg(dim()),
            ]);
            lines.push(if i == view.selected {
                line.style(Style::new().fg(on_accent()).bg(accent()))
            } else {
                line
            });
        }
        while lines.len() < rows + 2 {
            lines.push(Line::raw(""));
        }
        lines.push(Line::from("─".repeat(width)).fg(dim()));
        lines.push(Line::from(view.description.clone()));
        Paragraph::new(lines).render(inner, buf);
    }
}

/// Dibuja el editor y devuelve dónde va el autocompletado, si está abierto.
pub fn draw_editor(frame: &mut Frame, app: &mut App, view: &ViewModel, area: Rect) -> Option<Rect> {
    let dirty = if view.dirty { " ●" } else { "" };
    let project = view
        .project
        .as_ref()
        .map_or(String::new(), |p| format!(" · {p}"));
    let link = view
        .link
        .as_ref()
        .filter(|_| view.playing_mode)
        .map_or(String::new(), |l| format!(" · {l}"));
    let mut block = panel_block(view, crate::focus::Panel::Code)
        .title(format!(" {}{dirty}{project}{link} ", view.file));
    if view.external_change {
        block = block.title(
            Line::from(" ⚠ cambiado fuera · F3 recargar ")
                .fg(on_accent())
                .bg(warning_color()),
        );
    }
    if let Some(mode) = view.vim.filter(|_| !view.playing_mode) {
        block = block.title(Line::from(format!(" {mode} ")).fg(on_accent()).bg(accent()));
    }
    if view.playing_mode {
        // (En la principal con el editor fuera no se vuelve al editor.)
        let esc = if view.link.is_some() { "" } else { " · Esc" };
        block = block.title(
            Line::from(format!(" TOCAR · 1-0 q-i{esc} "))
                .fg(on_accent())
                .bg(warning_color()),
        );
    }
    if let Some(error) = &view.error {
        // El error se muestra en el propio editor: resumen en el borde y
        // mensaje completo al pie, en rojo.
        let summary = match error.line {
            Some(line) => format!(" ✗ error en la línea {line} · Ctrl-G "),
            None => " ✗ error ".to_string(),
        };
        block = block
            .border_style(Style::new().fg(error_color()))
            .title_bottom(Line::from(summary).fg(error_color()));
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    // El fondo y el texto de la paleta de sintaxis (la clara, la de
    // contraste y las de Catppuccin los pintan; la oscura deja los de la
    // terminal): en todo el interior del editor, también el margen, las
    // líneas vacías y las de los avisos y la ayuda de abajo.
    let syntax = theme::get().syntax;
    let syntax_on = syntax.on && !theme::ascii() && app.syntax.broken.is_none();
    let base = if syntax_on { syntax.base } else { Style::new() };
    if base.bg.is_some() {
        frame.buffer_mut().set_style(inner, base);
    }
    // Los colores del propio editor de la paleta (Catppuccin).
    let ui_colors = syntax.ui.filter(|_| syntax_on);

    let editor_area = match &view.error {
        Some(error) => {
            let text = format!("✗ {}", error.message);
            // Líneas que ocupa al ajustarse al ancho, más el borde superior.
            let lines = text.chars().count().div_ceil(inner.width.max(1) as usize);
            let height = (lines as u16 + 1).clamp(2, 6);
            let message = Paragraph::new(text)
                .wrap(Wrap { trim: false })
                .fg(error_color())
                .block(
                    Block::new()
                        .borders(Borders::TOP)
                        .border_style(Style::new().fg(error_color())),
                );
            let [editor, error_area] =
                Layout::vertical([Constraint::Min(1), Constraint::Length(height)]).areas(inner);
            frame.render_widget(message, error_area);
            editor
        }
        None => inner,
    };
    // Un número que se ajusta: su línea manda sobre el diagnóstico y la
    // ayuda.
    let adjusting = app.adjust_info();
    let editor_area = match &adjusting {
        Some(info) if editor_area.height > 3 => {
            let [editor, line] =
                Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(editor_area);
            frame.render_widget(adjust_line(info, line.width), line);
            editor
        }
        _ => editor_area,
    };
    // El diagnóstico de la línea del cursor, entero, en la línea de la
    // ayuda (manda sobre la ayuda de la función).
    let cursor_row = app.editor.cursor().0;
    let line_problem = view
        .problems
        .iter()
        .filter(|p| p.row == cursor_row)
        .min_by_key(|p| p.severity);
    let line_problem = line_problem.filter(|_| adjusting.is_none());
    let editor_area = match line_problem {
        Some(problem) if editor_area.height > 3 => {
            let [editor, line] =
                Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(editor_area);
            let (mark, color) = editor_problem_mark(problem.severity, ui_colors.as_ref());
            frame.render_widget(
                Line::from(vec![
                    Span::from(format!("{mark} {}: ", problem.severity.label())).fg(color),
                    Span::from(problem.message.clone()).fg(color),
                ]),
                line,
            );
            editor
        }
        _ => editor_area,
    };
    // Ayuda de la función bajo el cursor, en la última línea del editor.
    let editor_area = match &view.help {
        Some(help) if line_problem.is_none() && adjusting.is_none() && editor_area.height > 3 => {
            let [editor, line] =
                Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(editor_area);
            frame.render_widget(
                Line::from(vec![
                    Span::from(format!("ⓘ {}", help.signature)).fg(accent()),
                    Span::from(format!("  {}", help.description)).fg(dim()),
                ]),
                line,
            );
            editor
        }
        _ => editor_area,
    };
    // Aviso de la notación de `steps("...")`, en vivo, al pie del editor.
    let editor_area = match view.diagnostics.first() {
        Some(first) => {
            let more = match view.diagnostics.len() {
                1 => String::new(),
                n => format!(" (+{} más)", n - 1),
            };
            let text = format!("⚠ línea {}: {}{more}", first.row + 1, first.message);
            let lines = text
                .chars()
                .count()
                .div_ceil(editor_area.width.max(1) as usize);
            let height = (lines as u16).clamp(1, 3);
            let [editor, warning] =
                Layout::vertical([Constraint::Min(1), Constraint::Length(height)])
                    .areas(editor_area);
            frame.render_widget(
                Paragraph::new(text)
                    .wrap(Wrap { trim: false })
                    .fg(warning_color()),
                warning,
            );
            editor
        }
        None => editor_area,
    };
    // Los estilos del widget: los de la paleta, si los trae, o los de
    // siempre (se ponen en cada cuadro: la paleta cambia en caliente).
    match &ui_colors {
        Some(u) => {
            app.editor.set_line_number_style(u.line_number);
            app.editor.set_cursor_line_style(u.current_line);
            app.editor.set_search_style(u.search);
            app.editor.set_selection_style(u.selection);
            app.editor.set_cursor_style(u.cursor);
        }
        None => {
            app.editor.set_line_number_style(Style::new().fg(dim()));
            app.editor
                .set_cursor_line_style(Style::new().add_modifier(Modifier::UNDERLINED));
            app.editor
                .set_search_style(Style::new().fg(on_accent()).bg(theme::get().search));
            app.editor
                .set_selection_style(Style::new().bg(theme::get().selection));
            app.editor
                .set_cursor_style(Style::new().add_modifier(Modifier::REVERSED));
        }
    }
    app.editor.set_style(base);
    // Con la vista libre de la rueda y las barras; dónde quedó el texto es
    // lo que necesita el ratón para saber qué se pulsa.
    let editor_area = app.render_editor(frame, editor_area);

    // Cómo quedó el texto a la vista y lo que va encima de todo (la
    // selección y la búsqueda; el cursor, invertido): las capas de debajo
    // no lo tapan (ver «Capas» en `syntax.rs`).
    let (top, left) = app.editor.scroll_offset();
    let text_x = editor_area.x + app.editor.line_number_width();
    let text_view = crate::syntax::TextView {
        area: editor_area,
        top: top as usize,
        left: left as usize,
        numbers: app.editor.line_number_width(),
        tab: app.editor.tab_length(),
    };
    let visible = text_view.top..text_view.top + editor_area.height as usize;
    // Lo que el widget deja sin fondo (el margen de los números), con el
    // de la paleta: sin agujeros del fondo de la terminal.
    if let Some(bg) = base.bg {
        let screen_bg = theme::get().base_style().and_then(|s| s.bg);
        let buf = frame.buffer_mut();
        for y in editor_area.y..editor_area.bottom() {
            for x in editor_area.x..editor_area.right() {
                let cell = &mut buf[(x, y)];
                if (cell.bg == Color::Reset || Some(cell.bg) == screen_bg)
                    && !cell.modifier.contains(Modifier::REVERSED)
                {
                    cell.set_bg(bg);
                }
            }
        }
    }
    // La línea actual de la paleta: su fondo en la fila entera (el widget
    // solo lo pone bajo el texto), donde no hay otra capa con fondo (la
    // selección, la búsqueda, el cursor), y el número de la línea en su
    // color. Debajo de todo lo demás, salvo el color de sintaxis (que no
    // toca el fondo).
    if let Some(u) = &ui_colors {
        let row = app.editor.cursor().0;
        if let Some(y) = row
            .checked_sub(text_view.top)
            .filter(|r| *r < editor_area.height as usize)
        {
            let y = editor_area.y + y as u16;
            let numbers_end = text_x.min(editor_area.right());
            let buf = frame.buffer_mut();
            for x in editor_area.x..editor_area.right() {
                let cell = &mut buf[(x, y)];
                if cell.modifier.contains(Modifier::REVERSED) {
                    continue;
                }
                if let Some(bg) = u.current_line.bg
                    && Some(cell.bg) == base.bg
                {
                    cell.set_bg(bg);
                }
                if x < numbers_end
                    && let Some(fg) = u.line_number_current.fg
                {
                    cell.set_fg(fg);
                }
            }
        }
    }
    let mut above = crate::syntax::Above {
        selection: app.editor.selection_range(),
        selection_bg: app.editor.selection_style().bg,
        search: Vec::new(),
    };
    if let Some(pattern) = app.editor.search_pattern() {
        above.find(app.editor.lines(), visible.clone(), pattern);
    }
    // Los colores de sintaxis, debajo de todo lo demás.
    if syntax_on {
        app.paint_syntax(frame.buffer_mut(), &text_view, &above, &syntax);
    }
    let lines = app.editor.lines();
    let cells = |row: usize, cols: &std::ops::Range<usize>| text_view.cells(lines, row, cols);
    // Las guías de sangría: una línea fina por nivel, en los espacios.
    if app.editor_config.indent_guides {
        let unit = indent_unit(lines);
        let symbol = if theme::ascii() { "|" } else { "│" };
        let first = top as usize;
        for (row, line) in lines
            .iter()
            .enumerate()
            .skip(first)
            .take(editor_area.height as usize)
        {
            let lead = line.chars().take_while(|c| *c == ' ').count();
            if lead == line.chars().count() {
                continue;
            }
            for col in (0..lead).step_by(unit) {
                if let Some(area) = cells(row, &(col..col + 1)) {
                    frame
                        .buffer_mut()
                        .set_string(area.x, area.y, symbol, Style::new().fg(dim()));
                }
            }
        }
    }
    // Números de línea relativos al cursor (con los números enteros a la
    // vista: sin desplazar de lado).
    let numbers = app.editor.line_number_width();
    if app.editor_config.relative_numbers && left == 0 && numbers > 2 {
        let digits = (numbers - 2) as usize;
        let cursor_row = app.editor.cursor().0;
        let rows = lines.len();
        for y in 0..editor_area.height {
            let row = top as usize + y as usize;
            if row >= rows {
                break;
            }
            let (n, style) = match &ui_colors {
                Some(u) if row == cursor_row => (row + 1, u.line_number_current),
                Some(u) => (row.abs_diff(cursor_row), u.line_number),
                None if row == cursor_row => (row + 1, Style::new().fg(accent())),
                None => (row.abs_diff(cursor_row), Style::new().fg(dim())),
            };
            frame.buffer_mut().set_string(
                editor_area.x + 1,
                editor_area.y + y,
                format!("{n:>digits$}"),
                style,
            );
        }
    }
    // Las capas de debajo de la selección, de menos a más prioritaria:
    // pareja del delimitador, línea del error, linter y lo que suena.
    let below = |buf: &mut Buffer, row: usize, cols: std::ops::Range<usize>, style: Style| {
        crate::syntax::set_style_below(buf, &text_view, lines, &above, row, cols, style);
    };
    // La pareja del paréntesis, corchete o llave junto al cursor.
    if app.editor_config.match_pairs && !view.playing_mode {
        let cursor = app.editor.cursor();
        if let Some(pair) = crate::brackets::matching(lines, (cursor.0, cursor.1)) {
            for (row, col) in pair {
                below(
                    frame.buffer_mut(),
                    row,
                    col..col + 1,
                    Style::new()
                        .fg(on_accent())
                        .bg(accent())
                        .add_modifier(Modifier::BOLD),
                );
            }
        }
    }
    // Resaltar la línea del error de carga si está a la vista: el fondo de
    // la fila entera (también tras el final del texto).
    if let Some(line) = view.error.as_ref().and_then(|e| e.line) {
        let row = line.saturating_sub(1);
        if visible.contains(&row) {
            let y = editor_area.y + (row - top as usize) as u16;
            let style = Style::new().bg(error_line());
            let width = editor_area.width as usize;
            let len = lines.get(row).map_or(0, |l| l.chars().count());
            // Los números de línea, enteros; el texto, por debajo de la
            // selección y la búsqueda.
            let numbers_end = text_x.min(editor_area.right());
            frame.buffer_mut().set_style(
                Rect::new(editor_area.x, y, numbers_end - editor_area.x, 1),
                style,
            );
            below(
                frame.buffer_mut(),
                row,
                0..len + width + text_view.left,
                style,
            );
        }
    }
    // Subrayar lo que dicen el linter y la notación (en orden de
    // gravedad: el más grave, encima) y marcarlo en el margen.
    let mut marks: Vec<(usize, script::lint::Severity)> = Vec::new();
    for p in view.problems.iter().rev() {
        let (_, color) = editor_problem_mark(p.severity, ui_colors.as_ref());
        let mut style = Style::new()
            .underline_color(color)
            .add_modifier(Modifier::UNDERLINED);
        if p.severity != script::lint::Severity::Hint {
            style = style.fg(color);
        }
        below(frame.buffer_mut(), p.row, p.cols.clone(), style);
        match marks.iter_mut().find(|(row, _)| *row == p.row) {
            Some((_, s)) => *s = (*s).min(p.severity),
            None => marks.push((p.row, p.severity)),
        }
    }
    // En la primera columna de los números de línea (si se ven).
    if (left as usize) < app.editor.line_number_width() as usize {
        for (row, severity) in marks {
            let Some(y) = row
                .checked_sub(top as usize)
                .filter(|r| *r < editor_area.height as usize)
            else {
                continue;
            };
            let (mark, color) = editor_problem_mark(severity, ui_colors.as_ref());
            frame.buffer_mut().set_string(
                editor_area.x,
                editor_area.y + y as u16,
                mark,
                Style::new().fg(color).add_modifier(Modifier::BOLD),
            );
        }
    }
    // Lo que suena, sobre el propio texto (en orden: el último manda).
    for h in &view.highlights {
        below(
            frame.buffer_mut(),
            h.row,
            h.cols.clone(),
            highlight_style(h),
        );
    }
    // El número que se ajusta (o el que hay bajo el puntero con Ctrl): es
    // un gesto en curso, encima de todo.
    if let Some((row, cols)) = app.adjust_mark()
        && let Some(area) = cells(row, &cols)
    {
        frame.buffer_mut().set_style(
            area,
            Style::new()
                .fg(on_accent())
                .bg(accent())
                .add_modifier(Modifier::BOLD),
        );
    }
    // Las visualizaciones junto al código, a la derecha de su línea.
    draw_inline_viz(
        frame,
        view,
        editor_area,
        (top as usize, left as usize, text_x),
        app.editor.lines(),
    );

    view.completion.as_ref().map(|completion| {
        // Posición del cursor en pantalla (tras dibujar, con el desplazamiento
        // y los números de línea).
        let cursor = app.editor.screen_cursor();
        let (top, left) = app.editor.scroll_offset();
        let x = editor_area.x
            + app.editor.line_number_width()
            + (cursor.col.saturating_sub(left as usize) as u16);
        let y = editor_area.y + cursor.row.saturating_sub(top as usize) as u16;
        let x = x.saturating_sub(completion.prefix_len as u16);
        completion_area(completion, x, y, frame.area())
    })
}

/// Celdas del fader de la línea de un número que se ajusta.
const ADJUST_FADER: u16 = 16;

/// La línea de un número que se ajusta: qué es, el valor, el rango con un
/// fader y cuándo se oye; lo que no cabe en `width`, fuera (primero el
/// fader y después el rango).
fn adjust_line(info: &crate::app::AdjustInfo, width: u16) -> Line<'static> {
    let ascii = theme::ascii();
    let mark = if ascii { "#" } else { "◆" };
    let head = format!("{mark} {} = {}", info.label, info.value);
    let when = format!("  {} · Esc cancela", info.when);
    let range = if info.range.is_empty() {
        String::new()
    } else {
        format!("  {}", info.range)
    };
    let used = head.chars().count() + when.chars().count();
    let fits_range = used + range.chars().count() <= width as usize;
    let fits_fader = info.fraction.is_some()
        && fits_range
        && used + range.chars().count() + ADJUST_FADER as usize + 2 <= width as usize;
    let mut spans = vec![Span::from(head).fg(accent()).add_modifier(Modifier::BOLD)];
    if fits_fader {
        spans.push(Span::from("  "));
        let bar = crate::bar_line::BarLine {
            fraction: info.fraction,
            ..Default::default()
        };
        for (c, part) in crate::bar_line::cells(&bar, ADJUST_FADER, ascii) {
            let color = match part {
                crate::bar_line::Part::Empty => dim(),
                _ => accent(),
            };
            spans.push(Span::from(c.to_string()).fg(color));
        }
    }
    if fits_range {
        spans.push(Span::from(range).fg(dim()));
    }
    spans.push(Span::from(when).fg(dim()));
    Line::from(spans)
}

/// Los espacios de un nivel de sangría del texto: la menor sangría que
/// hay (entre 2 y 8; sin sangría, 2).
fn indent_unit(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.chars().take_while(|c| *c == ' ').count())
        .filter(|n| *n > 0)
        .min()
        .unwrap_or(2)
        .clamp(2, 8)
}

/// [`problem_mark`] en el editor: con una paleta que trae los colores del
/// linter (error, aviso y pista), los suyos.
fn editor_problem_mark(
    severity: script::lint::Severity,
    ui: Option<&crate::syntax::EditorStyles>,
) -> (&'static str, Color) {
    use script::lint::Severity;
    let (mark, color) = problem_mark(severity);
    let color = match (ui, severity) {
        (Some(u), Severity::Error) => u.error,
        (Some(u), Severity::Warning) => u.warning,
        (Some(u), Severity::Hint) => u.hint,
        (None, _) => color,
    };
    (mark, color)
}

/// La marca del margen y el color de cada gravedad (en ASCII, una letra).
pub fn problem_mark(severity: script::lint::Severity) -> (&'static str, Color) {
    use script::lint::Severity;
    let ascii = theme::ascii();
    match severity {
        Severity::Error => (if ascii { "E" } else { "●" }, error_color()),
        Severity::Warning => (if ascii { "W" } else { "▲" }, diagnostic()),
        Severity::Hint => (if ascii { "i" } else { "•" }, accent()),
    }
}

/// Estilo de un token que suena, según `[resaltado] estilo`, con el color
/// de su pista. Con fondo: la pista seleccionada, con el color entero, el
/// texto en negro y en negrita; las demás, con el color apagado. Subrayado:
/// la seleccionada, también con el texto de su color y en negrita.
/// Invertido: el texto de la seleccionada en su color (de fondo al
/// invertirse) y en negrita; el de las demás, apagado.
pub fn highlight_style(h: &crate::highlight::Highlight) -> Style {
    use theme::HighlightMode;
    let theme = theme::get();
    let full = theme.highlight[h.color % theme::HIGHLIGHT_COLORS];
    // Sobre el fondo de una paleta con colores del editor, el apagado es el
    // color de la pista mezclado con ese fondo (en Latte, oscurecerlo
    // dejaría una mancha oscura sobre el claro).
    let palette_dim = if theme.syntax.on && !theme::ascii() {
        theme.syntax.live_dim(full)
    } else {
        None
    };
    let dim = palette_dim.unwrap_or(theme.highlight_dim[h.color % theme::HIGHLIGHT_COLORS]);
    let bold = if h.selected {
        Modifier::BOLD
    } else {
        Modifier::empty()
    };
    match theme.highlight_mode {
        HighlightMode::Background if h.selected => {
            Style::new().bg(full).fg(theme.on_accent).add_modifier(bold)
        }
        HighlightMode::Background => Style::new().bg(dim),
        HighlightMode::Underline => {
            let style = Style::new()
                .underline_color(full)
                .add_modifier(Modifier::UNDERLINED | bold);
            if h.selected { style.fg(full) } else { style }
        }
        HighlightMode::Reversed => Style::new()
            .fg(if h.selected { full } else { dim })
            .add_modifier(Modifier::REVERSED | bold),
    }
}

/// Opciones visibles a la vez en el autocompletado.
const COMPLETION_ROWS: usize = 8;
/// Líneas de detalle (firma y descripción) del autocompletado, como mucho.
const COMPLETION_DETAIL: usize = 5;

/// Sitio del popup: debajo del cursor (`x`, `y`) si cabe; si no, encima.
/// Siempre dentro de `screen`.
pub fn completion_area(view: &CompletionView, x: u16, y: u16, screen: Rect) -> Rect {
    let widest = view
        .items
        .iter()
        .map(|(label, kind)| label.chars().count() + kind.chars().count() + 3)
        .chain([view.signature.chars().count()])
        .max()
        .unwrap_or(0);
    let width = (widest as u16 + 2).clamp(44, 72).min(screen.width);
    // Detalle: la firma y la descripción ajustadas al ancho.
    let inner = width.saturating_sub(2).max(1) as usize;
    let detail: usize = std::iter::once(view.signature.as_str())
        .chain(view.description.lines())
        .map(|l| l.chars().count().div_ceil(inner).max(1))
        .sum();
    let rows = view.items.len().min(COMPLETION_ROWS) as u16;
    let detail = detail.min(COMPLETION_DETAIL) as u16;
    let height = (rows + 1 + detail + 2).min(screen.height);
    let x = x.min(screen.right().saturating_sub(width));
    let y = if y + 1 + height <= screen.bottom() {
        y + 1
    } else {
        y.saturating_sub(height).max(screen.y)
    };
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Popup de autocompletado: opciones (con la elegida resaltada) y, debajo,
/// la firma y la descripción de la elegida.
pub struct CompletionPopup<'a>(pub &'a CompletionView);

impl Widget for CompletionPopup<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        theme::ClearPopup.render(area, buf);
        let block = Block::bordered()
            .border_style(Style::new().fg(accent()))
            .title(" completar · Tab · ↑↓ Enter · Esc ");
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.height == 0 {
            return;
        }
        let rows = view.items.len().min(COMPLETION_ROWS);
        // Ventana de opciones que contiene la elegida.
        let first = view.selected.saturating_sub(rows.saturating_sub(1));
        let width = inner.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        for (i, (label, kind)) in view.items.iter().enumerate().skip(first).take(rows) {
            let pad = width.saturating_sub(label.chars().count() + kind.chars().count() + 2);
            let line = Line::from(vec![
                Span::raw(format!(" {label}{}", " ".repeat(pad))),
                Span::from(format!("{kind} ")).fg(dim()),
            ]);
            lines.push(if i == view.selected {
                line.style(Style::new().fg(on_accent()).bg(accent()))
            } else {
                line
            });
        }
        lines.push(Line::from("─".repeat(width)).fg(dim()));
        let mut detail = vec![Line::from(view.signature.clone()).bold()];
        detail.extend(view.description.lines().map(|l| Line::from(l.to_string())));
        let [list, info] =
            Layout::vertical([Constraint::Length(lines.len() as u16), Constraint::Min(0)])
                .areas(inner);
        Paragraph::new(lines).render(list, buf);
        Paragraph::new(detail)
            .wrap(Wrap { trim: false })
            .render(info, buf);
    }
}

/// Medidor de nivel en texto: `███░░░`.
pub fn meter(level: f32, width: usize) -> String {
    let filled = ((level.clamp(0.0, 1.0) * width as f32).round() as usize).min(width);
    format!("{}{}", "█".repeat(filled), "░".repeat(width - filled))
}

/// La parte del medidor (de 0 a 1) a partir de la que el nivel normal se
/// pinta en `nivel_alto`: el último cuarto.
const METER_HIGH_FROM: f32 = 0.75;

/// El medidor en texto con sus tramos: si `color` es el del nivel normal,
/// el último cuarto lleno va en `nivel_alto` (en `sampler`, el mismo
/// color); limitando o saturando, todo en el suyo.
pub fn meter_spans(level: f32, width: usize, color: Color) -> Vec<Span<'static>> {
    let theme = theme::get();
    let text = meter(level, width);
    if color != theme.meter || theme.meter_high == theme.meter {
        return vec![Span::from(text).fg(color)];
    }
    let low = (width as f32 * METER_HIGH_FROM).round() as usize;
    let filled = text.chars().filter(|&c| c == '█').count();
    let (normal, high) = (filled.min(low), filled.saturating_sub(low));
    vec![
        Span::from("█".repeat(normal)).fg(color),
        Span::from("█".repeat(high)).fg(theme.meter_high),
        Span::from("░".repeat(width - filled)).fg(color),
    ]
}

/// Línea del master: medidor (antes del limitador), nivel en dB y avisos.
pub fn master_line(master: &crate::model::MasterView) -> Line<'static> {
    let db = master
        .db()
        .map_or("  -∞ dB".to_string(), |db| format!("{db:+5.1} dB"));
    let theme = theme::get();
    let color = if master.clipping {
        theme.meter_clip
    } else if master.limiting {
        theme.meter_mid
    } else {
        theme.meter
    };
    let mut spans = vec![Span::from(format!(" {:<10}", "master")).bold()];
    spans.extend(meter_spans(master.level, 8, color));
    spans.push(Span::raw(format!(" {db}")));
    if master.limiting {
        spans.push(Span::raw(" "));
        spans.push(
            Span::from(" LIMITADOR ")
                .fg(theme.on_accent)
                .bg(theme.meter_mid),
        );
    }
    if master.clipping {
        spans.push(Span::raw(" "));
        spans.push(
            Span::from(" SATURA ")
                .fg(theme.on_accent)
                .bg(theme.meter_clip),
        );
    }
    Line::from(spans)
}

/// Transporte: marcha, tempo, compás y paso, metrónomo, grabación y
/// variante.
pub fn transport_line(view: &ViewModel) -> Line<'static> {
    let t = view.transport;
    let state = if t.running {
        Span::from("▶ en marcha").fg(meter_color())
    } else {
        Span::from("■ parado").fg(dim())
    };
    let step = t.step.map_or("--".into(), |s| format!("{s:02}"));
    Line::from(vec![
        state,
        Span::raw(format!(
            "   {:.1} BPM   compás {}   paso {step}",
            t.bpm, t.bar
        )),
        match &view.cue {
            Some(cue) => Span::from(format!("   ⏮ cue {cue}")).fg(accent()),
            None => Span::raw(""),
        },
        if view.metronome {
            Span::from("   ♩ clic").fg(theme::get().accent2)
        } else {
            Span::raw("")
        },
        match &view.recording {
            Some(rec) => Span::from(format!("   ● {rec}")).fg(error_color()).bold(),
            None => Span::raw(""),
        },
        match view.variant {
            Some(letter) => Span::from(format!("   variante {letter}"))
                .fg(on_accent())
                .bg(accent()),
            None => Span::raw(""),
        },
        if t.hushed {
            Span::from("   PÁNICO: pausa ")
                .fg(on_accent())
                .bg(error_color())
        } else {
            Span::raw("")
        },
    ])
}

/// Estado del motor: transporte y pistas.
/// La línea de tiempo en una fila: cada entrada con su nombre y sus
/// compases (la que suena, resaltada y con el compás por el que va: `drop
/// 3/8`; `⟳` si se repite). Si no cabe, empieza más adelante para que se
/// vea la que suena.
pub struct TimelineBar<'a>(pub &'a TimelineView);

impl TimelineBar<'_> {
    /// Lo más ancho que puede llegar a ser (cada entrada como si sonara en
    /// su último compás, con `⟳`, y los separadores): lo que se le reserva
    /// junto a la línea del compás para que esta no cambie de largo.
    pub fn widest(view: &TimelineView) -> usize {
        let entries = view.entries.iter().enumerate().map(|(i, (name, bars))| {
            let cue = if view.cue == Some(i) { 2 } else { 0 };
            cue + format!("▶ {name} {bars}/{bars} ⟳").chars().count()
        });
        entries.sum::<usize>() + 3 * view.entries.len().saturating_sub(1)
    }

    /// El texto de cada entrada.
    pub fn labels(view: &TimelineView) -> Vec<String> {
        view.entries
            .iter()
            .enumerate()
            .map(|(i, (name, bars))| {
                // El cue, delante de su entrada.
                let cue = if view.cue == Some(i) { "⏮ " } else { "" };
                if i == view.current {
                    let mark = if view.looping { " ⟳" } else { "" };
                    format!("{cue}▶ {name} {}/{bars}{mark}", view.bar + 1)
                } else {
                    format!("{cue}{name} {bars}")
                }
            })
            .collect()
    }
}

impl Widget for TimelineBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let labels = Self::labels(view);
        // Desde dónde: la primera entrada que deja ver entera la que suena
        // (cada separador ocupa 3; el «… » del principio, 2).
        let upto = |from: usize| -> usize {
            let prefix = if from > 0 { 2 } else { 0 };
            prefix
                + labels[from..=view.current.min(labels.len() - 1)]
                    .iter()
                    .map(|l| l.chars().count() + 3)
                    .sum::<usize>()
        };
        let room = area.width as usize;
        let mut first = 0;
        while first < view.current && upto(first) > room {
            first += 1;
        }
        let mut spans = Vec::new();
        if first > 0 {
            spans.push(Span::from("… ").fg(dim()));
        }
        for (i, label) in labels.iter().enumerate().skip(first) {
            if i > first {
                spans.push(Span::from(" │ ").fg(dim()));
            }
            let span = Span::from(label.clone());
            spans.push(if i == view.current {
                span.fg(on_accent()).bg(theme::get().section)
            } else {
                span
            });
        }
        Line::from(spans).render(area, buf);
    }
}

/// Resumen de una pista: el corte que suena, sus cortes (o el synth, o
/// si está congelada), su ciclo, su longitud si no es la del compás y su
/// ranura: `amen ▶02 · 3 cortes · ciclo 4 · pista 3`.
pub fn track_summary(track: &crate::model::TrackView) -> String {
    let slice = track
        .playing_slice
        .map_or("--".into(), |s| format!("{:02}", s + 1));
    let what = match (track.frozen, &track.synth) {
        (Some(false), _) => "❄ congelada".to_string(),
        (Some(true), _) => "❄ congelada (ha cambiado)".to_string(),
        (None, Some(s)) => format!("synth {}", s.kind),
        (None, None) => format!("{} cortes", track.slices.len()),
    };
    let length = if track.length == engine::STEPS || track.length == 0 {
        String::new()
    } else {
        format!(" · {} pasos", track.length)
    };
    format!(
        "{} ▶{slice} · {what} · ciclo {}{length} · pista {}",
        track.name,
        track.cycle,
        track.slot.map_or("-".into(), |s| (s + 1).to_string()),
    )
}

/// Las teclas de un popup abierto (la paleta, el explorador...), si hay
/// uno.
pub fn popup_keys(view: &ViewModel) -> Option<&'static str> {
    Some(if view.menu.is_some() {
        "MENÚ: ←→ menú · ↑↓ entrada · Enter ejecutar · letra: entrada o menú · Esc cerrar"
    } else if view.palette.is_some() {
        "PALETA: escribe para filtrar · ↑↓ elegir · Enter ejecutar · Esc cerrar"
    } else if view.slots.is_some() {
        "RANURA: pulsa 1-9 · cualquier otra tecla cancela"
    } else if view.macro_panel.is_some() {
        "MACROS: ↑↓ elegir · ←→ ±0.05 · - + ±0.01 · 0-9 valor · Inicio 0 · Fin 1 · Esc cerrar"
    } else if view.knob_picker.is_some() {
        "MIDI LEARN: escribe para filtrar · ↑↓ elegir · Enter y mueve el mando · Esc cerrar"
    } else if view.knobs.is_some() {
        "MANDOS: ↑↓ elegir · Supr borrar · c curva · l otro mando · Enter rango · Esc cerrar"
    } else if view.key.is_some() {
        "TONALIDAD: ↑↓ elegir · r raíz del instrumento · i insertar instrumento · k proponer key() · Esc cerrar"
    } else if view.browser.is_some() {
        "SAMPLES: escribe para filtrar · ↑↓ elegir y preescuchar · Tab preescuchar · Enter insertar · Ctrl-K tonalidad · Esc cerrar"
    } else if view.block_picker.is_some() {
        "BLOQUES: escribe para filtrar (nombre, #etiqueta, descripción) · ↑↓ elegir · \
         Enter · Esc cerrar"
    } else if view.completion.is_some() {
        "COMPLETAR: Tab aceptar · ↑↓ elegir y Enter aceptar · Esc cerrar · Enter sin elegir: salto de línea"
    } else {
        return None;
    })
}

/// Las teclas de lo que tiene la entrada ahora: un popup, un cursor (su
/// `key_help`) o el modo.
pub fn keys_text(view: &ViewModel) -> String {
    if let Some(keys) = popup_keys(view) {
        keys.into()
    } else if let Some(keys) = crate::app::panel_keys(view.focus) {
        keys.into()
    } else if !view.key_help.is_empty() {
        view.key_help.clone()
    } else if view.playing_mode && view.editor_outside {
        "TOCAR: 1-0 q-i cortes · ←→ elegir · espacio oír · , . mover (b qué) · m mute · s solo · Ctrl-O pista · Ctrl-Espacio marcha/paro · F1 paleta".into()
    } else if view.playing_mode {
        "TOCAR: 1-0 q-i cortes · ←→ elegir · espacio oír · , . mover (b qué) · m mute · s solo · Ctrl-O pista · Ctrl-Espacio marcha/paro · F1 paleta · Esc editor".into()
    } else {
        "Ctrl-S guardar y cargar · Ctrl-L cargar · Ctrl-Espacio marcha/paro · \
         Ctrl-G ir al error · Ctrl-O pista · Esc tocar · F1 paleta · F2 órdenes · \
         F4 completar · Ctrl-Q salir"
            .into()
    }
}

/// La línea de órdenes abierta (F2).
pub fn prompt_line(view: &ViewModel) -> Line<'static> {
    let prompt = view.prompt.clone().unwrap_or_default();
    Line::from(vec![
        Span::from("orden> ").fg(accent()).bold(),
        Span::raw(format!("{prompt}█  ")),
        Span::from(
            "exportar [archivo.wav] [compases] · guardar [proyecto] · \
             abrir proyecto · muestras carpeta · etiquetar corte nombre · bpm N · \
             bloque nombre [etiquetas] [-- descripción] · remuestrear [pista] · Esc cancelar",
        )
        .fg(dim()),
    ])
}

/// Línea inferior de la ventana del editor: mensaje y atajos.
pub struct HelpLine<'a>(pub &'a ViewModel);

impl Widget for HelpLine<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.0.prompt.is_some() {
            prompt_line(self.0).render(area, buf);
            return;
        }
        let keys = keys_text(self.0);
        let message = &self.0.message;
        let line = if message.is_empty() {
            Line::from(keys).fg(dim())
        } else {
            Line::from(vec![
                Span::raw(format!("{message}  ")),
                Span::from(keys).fg(dim()),
            ])
        };
        line.render(area, buf);
    }
}

/// Forma de onda del sample de la pista seleccionada, en puntos o en barras
/// (`[interfaz] onda`), con los cortes marcados y el que está sonando
/// resaltado.
pub struct SamplePanel<'a>(pub &'a ViewModel);

impl Widget for SamplePanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let Some(track) = view.selected.and_then(|i| view.tracks.get(i)) else {
            Paragraph::new(Line::from("sin pistas").fg(dim()))
                .block(panel_block(view, crate::focus::Panel::Wave).title(" sample "))
                .render(area, buf);
            return;
        };
        if let Some(synth) = &track.synth {
            synth_panel(track, synth, area, buf);
            return;
        }
        let block = slice_warning(
            view,
            panel_block(view, crate::focus::Panel::Wave).title(sample_title(view, track)),
        );
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.width < 2 || inner.height < 2 || track.sample_frames == 0 {
            return;
        }
        draw_wave(track, inner, buf);
        // Los números, en lo alto de las marcas (encima de la onda).
        slice_numbers(track, view.selected_slice, false, inner, buf);
    }
}

/// Un sintetizador no tiene sample: en su lugar, su tipo y sus
/// parámetros (`∿` en los que se mueven).
fn synth_panel(
    track: &crate::model::TrackView,
    synth: &crate::model::SynthView,
    area: Rect,
    buf: &mut Buffer,
) {
    let title = format!(" sintetizador · {} · {} ", track.name, synth.kind);
    Paragraph::new(Line::from(synth.params.clone()).fg(dim()))
        .wrap(Wrap { trim: true })
        .block(Block::bordered().title(title))
        .render(area, buf);
}

/// El motivo de que el último cambio de cortes no se fijara, en el borde de
/// abajo del panel del sample y en el color de los avisos (se queda: la
/// línea de mensajes la pisa el siguiente clic).
fn slice_warning<'a>(view: &ViewModel, block: Block<'a>) -> Block<'a> {
    match &view.slice_warning {
        Some(warning) => block.title_bottom(
            Line::from(format!(" ⚠ {warning} ")).style(Style::new().fg(warning_color()).bold()),
        ),
        None => block,
    }
}

/// Título del panel del sample: pista, archivo, duración, cortes y el
/// corte elegido.
fn sample_title(view: &ViewModel, track: &crate::model::TrackView) -> String {
    let seconds = track.sample_frames as f64 / track.sample_rate.max(1) as f64;
    // Con stretch, la posición va en ms del sample original (la de los
    // ajustes y del proyecto) y se dice de qué tempo a cuál.
    let chosen = view.selected_slice.map_or(String::new(), |i| {
        format!(
            " · corte {} {:.1}–{:.1} ms",
            slice_mark(track, i),
            slice_ms(track, i),
            slice_end_ms(track, i)
        )
    });
    // Los cortes independientes pueden dejar huecos o solaparse: se dice
    // con palabras (sin color también se entiende).
    let (gaps, overlaps) = gaps_and_overlaps(&track.slices);
    let plural = |n: usize, one: &str, many: &str| match n {
        0 => String::new(),
        1 => format!(" · 1 {one}"),
        n => format!(" · {n} {many}"),
    };
    let chosen = format!(
        "{}{}{chosen}",
        plural(gaps, "hueco", "huecos"),
        plural(overlaps, "solape", "solapes")
    );
    let stretch = track.stretch.map_or(String::new(), |(source, ratio)| {
        let round = |b: f64| ((b * 10.0).round() / 10.0).to_string();
        format!(" · {}→{} BPM", round(source), round(source / ratio))
    });
    // Con zoom, el trozo que se ve (en ms del original).
    let zoom = track.window.as_ref().map_or(String::new(), |w| {
        let ratio = track.stretch.map_or(1.0, |(_, r)| r);
        let ms = |f: usize| f as f64 * 1000.0 / track.sample_rate.max(1) as f64 / ratio;
        format!(
            " · zoom ×{:.0} {:.0}-{:.0} ms",
            track.sample_frames as f64 / w.len().max(1) as f64,
            ms(w.start),
            ms(w.end)
        )
    });
    // Congelada, delante de todo (es lo que suena).
    let frozen = match track.frozen {
        Some(false) => "❄ congelada · ",
        Some(true) => "❄ congelada (ha cambiado) · ",
        None => "",
    };
    format!(
        " sample · {}{} · {frozen}{}{stretch} · {seconds:.2} s{zoom} · {} cortes{chosen} ",
        track.name,
        if track.frozen.is_some() { "❄" } else { "" },
        track.sample_name,
        track.slices.len()
    )
}

/// Cuántos huecos (trozos sin corte entre el primero y el último) y
/// cuántos solapes (un corte que empieza antes de que acabe otro) hay.
pub fn gaps_and_overlaps(slices: &[std::ops::Range<usize>]) -> (usize, usize) {
    let mut sorted: Vec<&std::ops::Range<usize>> = slices.iter().collect();
    sorted.sort_by_key(|r| (r.start, r.end));
    let (mut gaps, mut overlaps) = (0, 0);
    let mut reach = None;
    for r in sorted {
        match reach {
            Some(end) if r.start > end => gaps += 1,
            Some(end) if r.start < end => overlaps += 1,
            _ => {}
        }
        reach = Some(reach.map_or(r.end, |e: usize| e.max(r.end)));
    }
    (gaps, overlaps)
}

/// Dónde acaba el corte `i`, en ms del sample original.
fn slice_end_ms(track: &crate::model::TrackView, i: usize) -> f64 {
    let ratio = track.stretch.map_or(1.0, |(_, r)| r);
    track.slices.get(i).map_or(0.0, |r| {
        r.end as f64 * 1000.0 / track.sample_rate.max(1) as f64 / ratio
    })
}

/// Cuántos cortes cubren lo que se ve entre las fracciones `from` y `to`.
fn coverage(track: &crate::model::TrackView, from: f64, to: f64) -> usize {
    track
        .slices
        .iter()
        .filter(|r| shown_fraction(track, r.start) < to && shown_fraction(track, r.end) > from)
        .count()
}

/// El color de la onda en un trozo con `covered` cortes encima: apagado en
/// un hueco y el de los avisos donde se solapan.
fn coverage_color(covered: usize) -> Color {
    match covered {
        0 => theme::get().slice_gap,
        1 => wave_color(),
        _ => theme::get().slice_overlap,
    }
}

/// Columna (desde 0) donde acaba el corte `i` (la de su último frame), si
/// se ve y no empieza otro justo ahí: un final suelto, que se marca con
/// `]`.
fn slice_end_column(track: &crate::model::TrackView, i: usize, width: u16) -> Option<u16> {
    let end = track.slices.get(i)?.end;
    if track.slices.iter().any(|r| r.start == end) || end == 0 {
        return None;
    }
    let column = (shown_fraction(track, end - 1) * width as f64).floor();
    (column >= 0.0 && column < width as f64).then_some(column as u16)
}

/// Dónde empieza el corte `i`, en ms del sample original.
fn slice_ms(track: &crate::model::TrackView, i: usize) -> f64 {
    let ratio = track.stretch.map_or(1.0, |(_, r)| r);
    track.slices.get(i).map_or(0.0, |r| {
        r.start as f64 * 1000.0 / track.sample_rate.max(1) as f64 / ratio
    })
}

/// Los frames del sample que se ven: con zoom, su trozo; si no, entero.
fn shown(track: &crate::model::TrackView) -> std::ops::Range<usize> {
    track.window.clone().unwrap_or(0..track.sample_frames)
}

/// Fracción (0 a 1 dentro de lo que se ve) del frame `frame`.
fn shown_fraction(track: &crate::model::TrackView, frame: usize) -> f64 {
    let shown = shown(track);
    (frame as f64 - shown.start as f64) / shown.len().max(1) as f64
}

/// Columna (desde 0, dentro de `width`) donde empieza el corte `i`, si se
/// ve (con zoom, puede quedar fuera).
fn slice_column(track: &crate::model::TrackView, i: usize, width: u16) -> Option<u16> {
    let start = track.slices.get(i)?.start;
    let column = (shown_fraction(track, start) * width as f64).floor();
    (column >= 0.0 && column < width as f64).then_some(column as u16)
}

/// Los puntos Braille de una onda en `width`×`rows` celdas: dos columnas
/// de puntos por celda (cada una con su trozo del sample) y cuatro filas,
/// encendidos de lo más bajo a lo más alto de su trozo (con el centro
/// dentro: como las barras, desde el 0); un trozo en silencio es un punto
/// en el centro. Un byte por celda, fila a fila, con los bits de Braille
/// (el carácter es `U+2800 + bits`).
pub fn wave_dots(wave: &Waveform, width: u16, rows: u16) -> Vec<u8> {
    // Bit de cada punto: [columna][fila].
    const BIT: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
    let (w, h) = (width as usize, rows as usize);
    let mut cells = vec![0u8; w * h];
    let dots = (h * 4) as f32;
    let subs = 2 * w;
    for s in 0..subs {
        let (lo, hi) = wave.range(s as f64 / subs as f64, (s + 1) as f64 / subs as f64);
        let (lo, hi) = (lo.clamp(-1.0, 0.0), hi.clamp(0.0, 1.0));
        let top = ((1.0 - hi) / 2.0 * dots).floor() as usize;
        let bottom = ((1.0 - lo) / 2.0 * dots).ceil() as usize;
        let (top, bottom) = if bottom <= top + 1 {
            // Silencio (o casi): el punto del centro.
            let centre = (h * 4).saturating_sub(1) / 2;
            (centre, centre + 1)
        } else {
            (top, bottom.min(h * 4))
        };
        for d in top..bottom {
            cells[(d / 4) * w + s / 2] |= BIT[s % 2][d % 4];
        }
    }
    cells
}

/// Una onda ya pasada a puntos: de qué resumen (su dirección, su largo y
/// unos tramos, por si la dirección se reutiliza) y de qué tamaño.
#[derive(Clone, Copy, PartialEq)]
struct DotsKey {
    wave: usize,
    len: usize,
    probe: [(u32, u32); 3],
    width: u16,
    rows: u16,
}

impl DotsKey {
    fn of(wave: &Waveform, width: u16, rows: u16) -> DotsKey {
        let b = &wave.buckets;
        let at = |i: usize| b.get(i).map_or((0, 0), |(l, h)| (l.to_bits(), h.to_bits()));
        DotsKey {
            wave: wave as *const Waveform as usize,
            len: b.len(),
            probe: [at(0), at(b.len() / 2), at(b.len().saturating_sub(1))],
            width,
            rows,
        }
    }
}

/// Ondas en puntos ya calculadas (el panel, el grande y la vista previa
/// pueden verse a la vez): cada resumen (que es por sample y por zoom) se
/// pasa a puntos una vez por tamaño, no en cada cuadro.
const DOTS_CACHE: usize = 4;

thread_local! {
    static DOTS: std::cell::RefCell<Vec<(DotsKey, std::rc::Rc<[u8]>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// Cuántas veces se ha pasado una onda a puntos (para los tests).
    static DOTS_BUILT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// [`wave_dots`], de la caché si ya se calculó para ese resumen y tamaño.
pub fn wave_dots_cached(wave: &Waveform, width: u16, rows: u16) -> std::rc::Rc<[u8]> {
    let key = DotsKey::of(wave, width, rows);
    DOTS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(i) = cache.iter().position(|(k, _)| *k == key) {
            // Lo último usado, al final.
            let entry = cache.remove(i);
            let cells = entry.1.clone();
            cache.push(entry);
            return cells;
        }
        DOTS_BUILT.with(|n| n.set(n.get() + 1));
        let cells: std::rc::Rc<[u8]> = wave_dots(wave, width, rows).into();
        if cache.len() >= DOTS_CACHE {
            cache.remove(0);
        }
        cache.push((key, cells.clone()));
        cells
    })
}

/// Cuántas ondas se han pasado a puntos en este hilo.
#[cfg(test)]
pub fn wave_dots_built() -> u64 {
    DOTS_BUILT.with(std::cell::Cell::get)
}

/// El carácter Braille con esos puntos (la onda, el espectro y el scope).
pub fn braille(bits: u8) -> char {
    char::from_u32(0x2800 + bits as u32).unwrap_or(' ')
}

/// La columna izquierda de puntos entera: la marca de un corte en la onda
/// de puntos.
const MARK_DOTS: u8 = 0x01 | 0x02 | 0x04 | 0x40;

/// La forma de onda (en puntos Braille o, con `[interfaz] onda =
/// "barras"`, el bajo consumo o sin Unicode, en barras), las marcas de los
/// cortes y el corte que suena resaltado.
fn draw_wave(track: &crate::model::TrackView, inner: Rect, buf: &mut Buffer) {
    if theme::wave_dots() {
        draw_wave_dots(track, inner, buf);
    } else {
        draw_wave_bars(track, inner, buf);
    }
}

/// La onda en puntos: cada marca de corte, una columna de puntos de arriba
/// abajo en su color, junto a los de la onda; el color de cada columna, el
/// mismo que en barras (la cobertura: apagado en un hueco y el de los
/// avisos en un solape; el corte que suena, en el acento).
fn draw_wave_dots(track: &crate::model::TrackView, inner: Rect, buf: &mut Buffer) {
    let columns = inner.width as usize;
    let playing = track
        .playing_slice
        .and_then(|i| track.slices.get(i))
        .map(|r| (shown_fraction(track, r.start), shown_fraction(track, r.end)));
    let marks: Vec<usize> = (0..track.slices.len())
        .filter_map(|i| slice_column(track, i, inner.width))
        .map(usize::from)
        .collect();
    let cells = wave_dots_cached(&track.waveform, inner.width, inner.height);
    for x in 0..columns {
        let from = x as f64 / columns as f64;
        let to = (x + 1) as f64 / columns as f64;
        let lit = playing.is_some_and(|(a, b)| from < b && to > a);
        let mark = marks.contains(&x);
        let color = if mark {
            slice_color()
        } else if lit {
            theme::get().slice_playing
        } else {
            coverage_color(coverage(track, from, to))
        };
        for y in 0..inner.height as usize {
            let mut bits = cells[y * columns + x];
            if mark {
                bits |= MARK_DOTS;
            }
            if bits == 0 {
                continue;
            }
            buf[(inner.x + x as u16, inner.y + y as u16)]
                .set_char(braille(bits))
                .set_fg(color);
        }
    }
}

/// La forma de onda en barras (una por columna, de lo más bajo a lo más
/// alto de su trozo, con octavos de celda en los bordes), las marcas de
/// los cortes y el corte que suena resaltado.
fn draw_wave_bars(track: &crate::model::TrackView, inner: Rect, buf: &mut Buffer) {
    let columns = inner.width as usize;
    let playing = track
        .playing_slice
        .and_then(|i| track.slices.get(i))
        .map(|r| (shown_fraction(track, r.start), shown_fraction(track, r.end)));
    let marks: Vec<usize> = (0..track.slices.len())
        .filter_map(|i| slice_column(track, i, inner.width))
        .map(usize::from)
        .collect();
    let wave = &track.waveform;
    for x in 0..columns {
        let from = x as f64 / columns as f64;
        let to = (x + 1) as f64 / columns as f64;
        let (lo, hi) = wave.range(from, to);
        let lit = playing.is_some_and(|(a, b)| from < b && to > a);
        let mark = marks.contains(&x);
        let color = if mark {
            slice_color()
        } else if lit {
            theme::get().slice_playing
        } else {
            coverage_color(coverage(track, from, to))
        };
        // Desde el centro hasta el pico, aunque el trozo no cruce el 0.
        let cells = wave_bar(lo.min(0.0), hi.max(0.0), inner.height);
        for (y, cell) in cells.into_iter().enumerate() {
            let symbol = match cell {
                Some(c) => c,
                // La marca de un corte cruza el panel entero.
                None if mark => '│',
                None => continue,
            };
            buf[(inner.x + x as u16, inner.y + y as u16)]
                .set_char(symbol)
                .set_fg(color);
        }
    }
}

/// Un sample entero en `area` (la vista previa del explorador), sin
/// cortes: el mismo dibujo que la onda de las pistas.
pub fn draw_waveform(wave: &Waveform, area: Rect, buf: &mut Buffer, color: Color) {
    let columns = area.width as usize;
    if theme::wave_dots() {
        let cells = wave_dots_cached(wave, area.width, area.height);
        for (i, &bits) in cells.iter().enumerate() {
            if bits != 0 {
                buf[(area.x + (i % columns) as u16, area.y + (i / columns) as u16)]
                    .set_char(braille(bits))
                    .set_fg(color);
            }
        }
        return;
    }
    for x in 0..columns {
        let from = x as f64 / columns as f64;
        let to = (x + 1) as f64 / columns as f64;
        let (lo, hi) = wave.range(from, to);
        let cells = wave_bar(lo.min(0.0), hi.max(0.0), area.height);
        for (y, cell) in cells.into_iter().enumerate() {
            if let Some(c) = cell {
                buf[(area.x + x as u16, area.y + y as u16)]
                    .set_char(c)
                    .set_fg(color);
            }
        }
    }
}

/// Número de cada corte (desde 1) en la primera fila de `area`, en la
/// columna de su marca, con su etiqueta si la tiene (`1 kick`; la marca
/// siguiente la puede tapar). El seleccionado, encima y resaltado; con
/// `playing`, el que suena también.
fn slice_numbers(
    track: &crate::model::TrackView,
    selected: Option<usize>,
    playing: bool,
    area: Rect,
    buf: &mut Buffer,
) {
    let put = |i: usize, style: Style, buf: &mut Buffer| {
        if let Some(column) = slice_column(track, i, area.width) {
            let text = slice_mark(track, i);
            let room = (area.width - column) as usize;
            buf.set_string(
                area.x + column,
                area.y,
                text.chars().take(room).collect::<String>(),
                style,
            );
        }
    };
    for i in 0..track.slices.len() {
        put(i, Style::new().fg(slice_color()).bold(), buf);
    }
    // Los finales sueltos (un hueco o un solape detrás), con `]`.
    for i in 0..track.slices.len() {
        if let Some(column) = slice_end_column(track, i, area.width) {
            let style = if selected == Some(i) {
                Style::new().fg(on_accent()).bg(slice_color()).bold()
            } else {
                Style::new().fg(slice_color())
            };
            buf.set_string(area.x + column, area.y, "]", style);
        }
    }
    if playing && let Some(i) = track.playing_slice.filter(|&i| i < track.slices.len()) {
        put(
            i,
            Style::new()
                .fg(on_accent())
                .bg(theme::get().slice_playing)
                .bold(),
            buf,
        );
    }
    if let Some(i) = selected.filter(|&i| i < track.slices.len()) {
        put(
            i,
            Style::new().fg(on_accent()).bg(slice_color()).bold(),
            buf,
        );
    }
}

/// La forma de onda grande de la ventana principal sin editor: una fila
/// con los números de los cortes (el que suena y el elegido resaltados),
/// la onda debajo, sin números encima, y al pie dónde empieza cada corte
/// (en ms, los que quepan sin pisarse).
pub struct BigSamplePanel<'a>(pub &'a ViewModel);

impl Widget for BigSamplePanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let Some(track) = view.selected.and_then(|i| view.tracks.get(i)) else {
            Paragraph::new(Line::from("sin pistas").fg(dim()))
                .block(panel_block(view, crate::focus::Panel::Wave).title(" sample "))
                .render(area, buf);
            return;
        };
        if let Some(synth) = &track.synth {
            synth_panel(track, synth, area, buf);
            return;
        }
        let block = slice_warning(
            view,
            panel_block(view, crate::focus::Panel::Wave).title(sample_title(view, track)),
        );
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.width < 2 || track.sample_frames == 0 {
            return;
        }
        // Poco alto: como el panel pequeño.
        if inner.height < 5 {
            if inner.height >= 2 {
                draw_wave(track, inner, buf);
                slice_numbers(track, view.selected_slice, true, inner, buf);
            }
            return;
        }
        let [numbers, wave, times] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .areas(inner);
        slice_numbers(track, view.selected_slice, true, numbers, buf);
        draw_wave(track, wave, buf);
        // Al pie, los ms de cada corte que quepan (sin pisar al anterior).
        let mut free = 0u16;
        // Con mucho zoom, con un decimal.
        let decimals =
            usize::from(track.window.as_ref().is_some_and(|w| {
                w.len() as f64 * 1000.0 / (track.sample_rate.max(1) as f64) < 200.0
            }));
        for i in 0..track.slices.len() {
            let Some(column) = slice_column(track, i, times.width) else {
                continue;
            };
            let text = format!("{:.*}", decimals, slice_ms(track, i));
            let width = text.chars().count() as u16;
            if column < free || column + width > times.width {
                continue;
            }
            let style = if view.selected_slice == Some(i) {
                Style::new().fg(slice_color()).bold()
            } else {
                Style::new().fg(dim())
            };
            buf.set_string(times.x + column, times.y, text, style);
            free = column + width + 1;
        }
    }
}

/// Celdas de una barra de la forma de onda que va de `lo` a `hi` (en
/// [-1, 1], arriba el 1) en una columna de `rows` filas: `None` donde no
/// llega. Los bordes van con octavos de celda (`▁`…`▇` por abajo de la
/// celda; por arriba solo hay `▔` y `▀`); una barra que no llena ni un
/// octavo (silencio) es una raya en el centro.
pub fn wave_bar(lo: f32, hi: f32, rows: u16) -> Vec<Option<char>> {
    const LOWER: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let eighths = rows as f32 * 8.0;
    // Octavos desde arriba: el 1 es 0 y el −1, `eighths`.
    let to_eighths = |v: f32| ((1.0 - v.clamp(-1.0, 1.0)) / 2.0 * eighths).round() as i32;
    let (top, bottom) = (to_eighths(hi.max(lo)), to_eighths(lo.min(hi)));
    let mut cells = vec![None; rows as usize];
    if bottom - top < 1 {
        let centre = (rows as usize).saturating_sub(1) / 2;
        if let Some(cell) = cells.get_mut(centre) {
            *cell = Some('─');
        }
        return cells;
    }
    for (row, cell) in cells.iter_mut().enumerate() {
        let (cell_top, cell_bottom) = (row as i32 * 8, row as i32 * 8 + 8);
        let a = top.max(cell_top);
        let b = bottom.min(cell_bottom);
        if b <= a {
            continue;
        }
        let filled = (b - a) as usize;
        *cell = Some(if filled == 8 {
            '█'
        } else if b == cell_bottom {
            // Llega al fondo de la celda: borde de arriba de la barra.
            LOWER[filled - 1]
        } else if a == cell_top {
            // Sale del techo de la celda: borde de abajo.
            if filled >= 6 {
                '█'
            } else if filled >= 3 {
                '▀'
            } else {
                '▔'
            }
        } else if (a + b) / 2 >= cell_top + 4 {
            '▄'
        } else {
            '▀'
        });
    }
    cells
}

/// Texto de la marca de un corte en la vista del sample: `3`, `3 snare`,
/// `3 C#4` o `3 snare C#4` (con la nota detectada, si la tiene).
fn slice_mark(track: &crate::model::TrackView, i: usize) -> String {
    // Un `*` marca los cortes ajustados a mano.
    let star = if track.adjusted.get(i).copied().unwrap_or(false) {
        "*"
    } else {
        ""
    };
    let mut mark = format!("{}{star}", i + 1);
    for word in [track.label(i).map(str::to_string), track.note(i)]
        .into_iter()
        .flatten()
    {
        mark.push(' ');
        mark.push_str(&word);
    }
    mark
}

/// Columnas a cada lado de un borde de corte en las que un clic lo agarra.
pub const WAVE_GRAB_COLUMNS: f64 = 1.5;

/// La geometría de la onda de la pista seleccionada tal como se dibujó: su
/// área (dentro del borde) y los frames que se ven (con zoom, un trozo).
/// El ratón la usa para saber qué hay bajo cada celda, y los tests, para
/// pedir dónde pulsar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveLayout {
    pub area: Rect,
    pub window: std::ops::Range<usize>,
}

/// Qué hay en la onda bajo el ratón.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveHit {
    /// Un borde del corte `slice` (desde 0): el final con `end`.
    Edge { slice: usize, end: bool },
    /// Dentro del corte `slice`, lejos de sus bordes.
    Body { slice: usize },
    /// En un hueco: ningún corte.
    Gap,
}

impl WaveLayout {
    pub fn new(area: Rect, window: std::ops::Range<usize>) -> WaveLayout {
        WaveLayout { area, window }
    }

    pub fn contains(&self, x: u16, y: u16) -> bool {
        self.area.contains(ratatui::layout::Position::new(x, y))
    }

    /// Frames por columna.
    pub fn frames_per_column(&self) -> f64 {
        self.window.len() as f64 / self.area.width.max(1) as f64
    }

    /// El frame del centro de la columna `x` de la terminal.
    pub fn frame_at(&self, x: u16) -> f64 {
        let column = x.saturating_sub(self.area.x) as f64 + 0.5;
        self.window.start as f64 + column * self.frames_per_column()
    }

    /// La columna (desde el borde izquierdo del área, fraccionaria) del
    /// frame `frame`: la frontera entre `frame - 1` y `frame`.
    pub fn column_of(&self, frame: usize) -> f64 {
        (frame as f64 - self.window.start as f64) / self.frames_per_column().max(f64::MIN_POSITIVE)
    }

    /// La celda de la terminal donde se dibuja la marca del frame `frame`
    /// (en la fila de la onda bajo la de los números).
    #[cfg(test)]
    pub fn point_of(&self, frame: usize) -> (u16, u16) {
        let column = self.column_of(frame).floor().max(0.0) as u16;
        (
            (self.area.x + column).min(self.area.right().saturating_sub(1)),
            self.area.y + 1.min(self.area.height.saturating_sub(1)),
        )
    }

    /// Lo que hay en la columna `x` con estos cortes: el borde más cercano a
    /// menos de [`WAVE_GRAB_COLUMNS`] (si un inicio y un final caen juntos,
    /// el inicio pulsando en la marca o a su derecha y el final a su
    /// izquierda), el corte de ahí (el seleccionado, si también lo cubre;
    /// si no, el que empieza más tarde) o un hueco.
    pub fn hit(
        &self,
        x: u16,
        slices: &[std::ops::Range<usize>],
        selected: Option<usize>,
    ) -> WaveHit {
        let column = x.saturating_sub(self.area.x) as f64 + 0.5;
        let mut edges: Vec<(usize, bool, f64, f64)> = Vec::new();
        for (i, r) in slices.iter().enumerate() {
            for (end, frame) in [(false, r.start), (true, r.end)] {
                let at = self.column_of(frame);
                let distance = (at - column).abs();
                if distance <= WAVE_GRAB_COLUMNS {
                    edges.push((i, end, distance, at));
                }
            }
        }
        let cell = x.saturating_sub(self.area.x) as f64;
        let side = |&(_, end, _, at): &(usize, bool, f64, f64)| {
            // Un inicio se agarra en la celda de su marca o a la derecha; un
            // final, a su izquierda.
            u8::from(end != (cell < at.floor()))
        };
        // A la misma distancia (un final y un inicio juntos), el lado; y
        // después, el corte seleccionado.
        let best = edges.iter().min_by(|a, b| {
            a.2.total_cmp(&b.2)
                .then(side(a).cmp(&side(b)))
                .then((Some(b.0) == selected).cmp(&(Some(a.0) == selected)))
        });
        if let Some(&(slice, end, _, _)) = best {
            return WaveHit::Edge { slice, end };
        }
        let frame = self.frame_at(x);
        let inside = |r: &std::ops::Range<usize>| (r.start as f64) <= frame && frame < r.end as f64;
        if let Some(i) = selected.filter(|&i| slices.get(i).is_some_and(inside)) {
            return WaveHit::Body { slice: i };
        }
        slices
            .iter()
            .enumerate()
            .filter(|(_, r)| inside(r))
            .max_by_key(|(_, r)| r.start)
            .map_or(WaveHit::Gap, |(slice, _)| WaveHit::Body { slice })
    }
}

/// Dónde cae el ratón en el tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerHit {
    /// El nombre de la pista `i`, en la cabecera.
    Header(usize),
    /// La celda de la pista `i` en el paso `step`.
    Cell(usize, usize),
}

/// La geometría del tracker tal como se dibuja: el dibujo y el ratón la
/// sacan de aquí, así que siempre coinciden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackerLayout {
    /// Dentro del borde.
    pub inner: Rect,
    /// Ancho de cada columna y cuántas pistas se ven.
    pub column: usize,
    pub shown: usize,
    /// Primer paso que se ve y cuántos pasos tiene la más larga.
    pub first: usize,
    pub rows: usize,
}

impl TrackerLayout {
    /// El tracker en `area` (con el borde): todas las pistas que quepan,
    /// con las columnas tan anchas como se pueda.
    pub fn new(view: &ViewModel, area: Rect) -> Self {
        let inner = Block::bordered().inner(area);
        let (column, shown) = FullTrackerPanel::columns(view.tracks.len(), inner.width);
        let rows = view
            .tracks
            .iter()
            .map(|t| t.steps.len())
            .max()
            .unwrap_or(engine::STEPS)
            .max(1);
        // La fila que se sigue al desplazarse: la del cursor de edición, o
        // la de la pista seleccionada (o la primera que suene).
        let positions: Vec<Option<usize>> = view.tracks.iter().map(|t| t.position).collect();
        let t = view.transport;
        let current = view
            .tracker_cursor
            .map(|(_, row)| row)
            .or_else(|| {
                view.selected
                    .and_then(|i| positions.get(i).copied().flatten())
            })
            .or_else(|| positions.iter().flatten().next().copied())
            .or(t.step.filter(|_| t.running && view.tracks.is_empty()));
        // Si no caben todas las filas, se desplaza para ver la que suena.
        let visible = (inner.height.saturating_sub(1)) as usize;
        let first = if visible >= rows {
            0
        } else {
            current
                .map_or(0, |s| s.saturating_sub(visible / 2))
                .min(rows - visible)
        };
        TrackerLayout {
            inner,
            column,
            shown,
            first,
            rows,
        }
    }

    /// Filas de pasos que se ven.
    pub fn visible(&self) -> usize {
        (self.inner.height.saturating_sub(1)) as usize
    }

    /// Qué hay en la celda (`x`, `y`) de la terminal.
    pub fn hit(&self, x: u16, y: u16) -> Option<TrackerHit> {
        let inner = self.inner;
        if inner.height < 2 || !inner.contains(ratatui::layout::Position::new(x, y)) {
            return None;
        }
        // Los números de paso ocupan las tres primeras columnas.
        let dx = (x - inner.x).checked_sub(3)? as usize;
        let track = dx / self.column.max(1);
        if track >= self.shown {
            return None;
        }
        if y == inner.y {
            return Some(TrackerHit::Header(track));
        }
        let step = self.first + (y - inner.y - 1) as usize;
        (step < self.rows).then_some(TrackerHit::Cell(track, step))
    }
}

/// Ancho mínimo y máximo de cada columna del tracker con todas las pistas.
const FULL_TRACKER_MIN: usize = 6;
const FULL_TRACKER_MAX: usize = 16;

/// Tracker vertical: un paso por fila y una columna por pista, con el paso
/// que suena en cada pista resaltado. Tiene tantas filas como la pista más
/// larga; una pista más corta deja en blanco las que no tiene. Si todas
/// están en la misma fila (las de 16 pasos), se resalta la fila entera.
/// Todas las pistas a la vez, con las columnas tan anchas como quepan (de
/// 6 a 16); si aun así no caben, el título dice cuántas se ven.
pub struct FullTrackerPanel<'a>(pub &'a ViewModel);

impl FullTrackerPanel<'_> {
    /// Ancho de cada columna y cuántas pistas caben en `width` celdas
    /// (sin el borde).
    pub fn columns(tracks: usize, width: u16) -> (usize, usize) {
        let room = (width as usize).saturating_sub(3);
        if tracks == 0 {
            return (FULL_TRACKER_MAX, 0);
        }
        let column = (room / tracks).clamp(FULL_TRACKER_MIN, FULL_TRACKER_MAX);
        (column, tracks.min(room / column))
    }
}

impl Widget for FullTrackerPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let count = view.tracks.len();
        let (_, shown) = Self::columns(count, area.width.saturating_sub(2));
        // Si no caben todas, cuántas se ven.
        let tracks = if shown < count {
            format!(" · {shown} de {count} pistas")
        } else {
            String::new()
        };
        let summary = view
            .selected
            .and_then(|i| view.tracks.get(i))
            .map_or(String::new(), |t| format!(" · {}", track_summary(t)));
        let layout = TrackerLayout::new(view, area);
        let mut block = panel_block(view, crate::focus::Panel::Tracker).title(format!(
            " tracker · compás {}{tracks}{summary} ",
            view.transport.bar
        ));
        // Desplazado: cuántas filas quedan arriba y abajo.
        let below = layout.rows.saturating_sub(layout.first + layout.visible());
        if layout.first > 0 || below > 0 {
            let mut marks = Vec::new();
            if layout.first > 0 {
                marks.push(format!("▲{}", layout.first));
            }
            if below > 0 {
                marks.push(format!("▼{below}"));
            }
            block = block.title_bottom(Line::from(format!(" {} ", marks.join(" "))).fg(dim()));
        }
        block.render(area, buf);
        render_tracker(view, buf, &layout);
    }
}

/// Las filas del tracker: un paso por fila, `shown` pistas en columnas de
/// `column` celdas (ver [`TrackerLayout`]).
fn render_tracker(view: &ViewModel, buf: &mut Buffer, layout: &TrackerLayout) {
    let TrackerLayout {
        inner,
        column,
        shown,
        first,
        rows,
    } = *layout;
    if inner.height < 2 {
        return;
    }
    let positions: Vec<Option<usize>> = view.tracks.iter().map(|t| t.position).collect();

    // Cabecera con los nombres de las pistas.
    let mut header = vec![Span::raw("   ")];
    for (i, track) in view.tracks.iter().enumerate().take(shown) {
        // Con mute o solo, la marca al final del nombre.
        let mark = match (track.mute, track.solo) {
            (true, _) => " M",
            (false, true) => " S",
            _ => "",
        };
        // Congelada, su copo pegado al nombre.
        let frozen = if track.frozen.is_some() { "❄" } else { "" };
        let room = column.saturating_sub(1 + mark.len() + frozen.chars().count());
        let name: String = track.name.chars().take(room).collect();
        let span = Span::from(format!(
            "{:<column$}",
            format!("{name}{frozen}{mark}"),
            column = column
        ));
        header.push(if !view.audible(i) {
            span.fg(dim())
        } else if view.selected == Some(i) {
            span.fg(accent()).bold()
        } else {
            span.bold()
        });
    }
    Line::from(header).render(Rect { height: 1, ..inner }, buf);

    let visible = layout.visible();
    let playing = Style::new()
        .bg(playing_color())
        .fg(theme::get().on_playing)
        .bold();
    for (row, step) in (first..rows).take(visible).enumerate() {
        let here: Vec<bool> = positions.iter().map(|p| *p == Some(step)).collect();
        // Todas las pistas que suenan, en esta fila: la fila entera.
        let whole =
            here.iter().any(|h| *h) && positions.iter().zip(&here).all(|(p, h)| p.is_none() || *h);
        let number = Span::from(format!("{step:02} "));
        let mut spans = vec![if here.iter().any(|h| *h) && !whole {
            number.style(playing)
        } else {
            number.fg(dim())
        }];
        for (i, track) in view.tracks.iter().enumerate().take(shown) {
            let cell = track.steps.get(step);
            // Una fila que alarga (`_`) la nota de antes: `│`.
            let held = cell.is_some_and(Option::is_none) && track.held(step);
            let cell_text: String = cell
                .map_or(String::new(), |c| {
                    if held {
                        " │".into()
                    } else {
                        track.cell_text(c)
                    }
                })
                .chars()
                .take(column - 1)
                .collect();
            let text = format!("{cell_text:<column$}", column = column);
            // Las pistas que no se oyen (mute, o solo de otra), atenuadas.
            let span = if (held || cell.is_some_and(Option::is_some)) && view.audible(i) {
                Span::raw(text)
            } else {
                Span::from(text).fg(dim())
            };
            let cursor = view.tracker_cursor == Some((i, step));
            spans.push(if cursor {
                // El cursor de edición: invertido, encima de lo demás.
                span.add_modifier(Modifier::REVERSED).bold()
            } else if here[i] && !whole {
                span.style(playing)
            } else {
                span
            });
        }
        let mut line = Line::from(spans);
        if whole {
            line = line.style(playing);
        }
        let y = inner.y + 1 + row as u16;
        let row_area = Rect {
            y,
            height: 1,
            ..inner
        };
        if whole {
            buf.set_style(row_area, Style::new().bg(playing_color()));
        }
        line.render(row_area, buf);
    }
}

/// Vista de ocupación por paso (ver [`crate::occupancy`]): una fila por
/// pista y una columna por paso de la página, con el sombreado de la
/// intensidad de cada golpe (`░▒▓█` por su `@`), la cifra de su retrigger,
/// `─` donde sigue una nota alargada, `×` un golpe del patrón que en esta
/// vuelta no suena (`chance`, `every`) y `·` el silencio; debajo, `Σ`
/// cuántas pistas se oyen en cada paso, con los pasos vacíos sobre el
/// color de los huecos. Cada pista en su color del resaltado (apagada, la
/// que no se oye), la columna del paso que se oye sobre el color del paso
/// que suena, y arriba los compases y los tiempos. Si no caben los pasos a
/// dos celdas, a una; si ni así, se desplaza siguiendo el cursor o el paso
/// que se oye. Si no caben las pistas, las de alrededor del cursor o de la
/// elegida. El cursor para rellenar, invertido.
pub struct OccupancyPanel<'a>(pub &'a ViewModel);

/// Ancho máximo del nombre de una pista en la vista de ocupación.
const OCCUPANCY_NAME: usize = 8;

impl OccupancyPanel<'_> {
    /// Alto que pide para verse entera: una fila por pista, la de los
    /// compases, la del resumen, una por sugerencia y los bordes.
    pub fn height(view: &ViewModel) -> u16 {
        view.occupancy.as_ref().map_or(0, |grid| {
            (grid.rows.len() + view.fill_suggestions.len()) as u16 + 4
        })
    }
}

/// Primera de `shown` columnas (o filas) de `total` para que se vea
/// `focus`, en múltiplos de `align` si se puede.
fn window_start(focus: usize, shown: usize, total: usize, align: usize) -> usize {
    if shown >= total {
        return 0;
    }
    let first = focus.saturating_sub(shown / 2);
    let first = first - first % align.max(1);
    first.min(total - shown)
}

/// Dónde cae el ratón en la vista de ocupación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OccupancyHit {
    /// El nombre de la fila (pista) `r`.
    Name(usize),
    /// La celda de la fila `r` en la columna (paso de la página) `c`.
    Cell(usize, usize),
}

/// La geometría de la vista de ocupación tal como se dibuja (el dibujo y
/// el ratón la sacan de aquí).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OccupancyLayout {
    pub inner: Rect,
    /// Ancho de la columna de los nombres.
    pub label: usize,
    /// Celdas por paso (2 o 1), pasos que se ven y el primero.
    pub width: usize,
    pub shown: usize,
    pub first: usize,
    /// Filas de pistas que se ven, la primera, y cuántas pistas hay.
    pub track_rows: usize,
    pub first_track: usize,
    pub tracks: usize,
    /// Líneas de sugerencias debajo.
    pub notes: usize,
}

impl OccupancyLayout {
    /// La vista en `area` (con el borde), si se ve.
    pub fn new(view: &ViewModel, area: Rect) -> Option<Self> {
        let grid = view.occupancy.as_ref()?;
        let inner = Block::bordered().inner(area);
        let steps = grid.steps();
        let label = grid
            .rows
            .iter()
            .map(|r| r.name.chars().count())
            .max()
            .unwrap_or(1)
            .clamp(3, OCCUPANCY_NAME)
            + 1;
        let room = (inner.width as usize).saturating_sub(label);
        let (width, shown) = if steps * 2 <= room {
            (2, steps)
        } else {
            (1, steps.min(room))
        };
        let cursor = view.occupancy_cursor;
        let focus = cursor.map(|(_, c)| c).or(grid.current).unwrap_or(0);
        let first = window_start(focus, shown, steps, 4);
        let tracks = grid.rows.len();
        // Las pistas primero; las sugerencias, en lo que sobre debajo.
        let track_rows = (inner.height as usize).saturating_sub(2);
        let notes = view
            .fill_suggestions
            .len()
            .min(track_rows.saturating_sub(tracks));
        let track_rows = track_rows - notes;
        let focus_track = cursor.map(|(r, _)| r).or(view.selected).unwrap_or(0);
        let first_track = window_start(focus_track, track_rows, tracks, 1);
        Some(OccupancyLayout {
            inner,
            label,
            width,
            shown,
            first,
            track_rows,
            first_track,
            tracks,
            notes,
        })
    }

    /// Qué hay en la celda (`x`, `y`) de la terminal.
    pub fn hit(&self, x: u16, y: u16) -> Option<OccupancyHit> {
        let inner = self.inner;
        if !inner.contains(ratatui::layout::Position::new(x, y)) || y == inner.y {
            return None;
        }
        let r = (y - inner.y - 1) as usize;
        if r >= self
            .track_rows
            .min(self.tracks.saturating_sub(self.first_track))
        {
            return None;
        }
        let row = self.first_track + r;
        let dx = (x - inner.x) as usize;
        if dx < self.label {
            return Some(OccupancyHit::Name(row));
        }
        let c = (dx - self.label) / self.width.max(1);
        (c < self.shown).then_some(OccupancyHit::Cell(row, self.first + c))
    }
}

impl Widget for OccupancyPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        use crate::occupancy::Cell;
        let view = self.0;
        let (Some(grid), Some(layout)) = (&view.occupancy, OccupancyLayout::new(view, area)) else {
            return;
        };
        let theme = theme::get();
        let OccupancyLayout {
            inner,
            label,
            width,
            shown,
            first,
            track_rows,
            first_track,
            tracks,
            notes,
        } = layout;
        let steps = grid.steps();
        let cursor = view.occupancy_cursor;
        let marked = |r: usize, c: usize| {
            view.fill_suggestions
                .iter()
                .any(|s| s.bar == grid.bar && s.col == c && (r == usize::MAX || s.row == r))
        };

        let bars = steps.div_ceil(grid.bar_steps.max(1)) as u64;
        let mut title = if bars > 1 {
            format!(" ocupación · compases {}–{}", grid.bar, grid.bar + bars - 1)
        } else {
            format!(" ocupación · compás {}", grid.bar)
        };
        let gaps = grid.gaps().len();
        title.push_str(&match gaps {
            0 => " · sin huecos".to_string(),
            1 => " · 1 hueco".to_string(),
            n => format!(" · {n} huecos"),
        });
        if shown < steps {
            title.push_str(&format!(
                " · pasos {}–{} de {steps}",
                first + 1,
                first + shown
            ));
        }
        if track_rows > 0 && track_rows < tracks {
            title.push_str(&format!(
                " · pistas {}–{} de {tracks}",
                first_track + 1,
                (first_track + track_rows).min(tracks)
            ));
        }
        title.push(' ');
        panel_block(view, crate::focus::Panel::Occupancy)
            .title(title)
            .render(area, buf);
        if inner.height < 2 || inner.width as usize <= label {
            return;
        }
        let playing = playing_color();
        let column_x = |c: usize| inner.x + (label + (c - first) * width) as u16;
        let row_y = |r: usize| inner.y + r as u16;
        let put = |buf: &mut Buffer, x: u16, y: u16, text: &str, style: Style| {
            if x < inner.right() && y < inner.bottom() {
                buf.set_stringn(x, y, text, (inner.right() - x) as usize, style);
            }
        };
        // Los compases y los tiempos (el paso que se oye, `▼`).
        for c in first..first + shown {
            let at = c % grid.bar_steps.max(1);
            let (text, style) = if grid.current == Some(c) {
                ("▼".to_string(), Style::new().fg(playing).bold())
            } else if at == 0 {
                let bar = grid.bar + (c / grid.bar_steps.max(1)) as u64;
                let text = bar.to_string();
                let keep = text.len().saturating_sub(width);
                (text[keep..].to_string(), Style::new().fg(accent()))
            } else if at % 4 == 0 {
                (":".to_string(), Style::new().fg(dim()))
            } else {
                (String::new(), Style::new())
            };
            put(buf, column_x(c), row_y(0), &text, style);
        }
        // Una fila por pista.
        for (r, row) in grid
            .rows
            .iter()
            .enumerate()
            .skip(first_track)
            .take(track_rows)
        {
            let y = row_y(1 + r - first_track);
            let color = theme.highlight[row.color % theme.highlight.len()];
            let soft = theme.highlight_dim[row.color % theme.highlight_dim.len()];
            let name: String = row.name.chars().take(label - 1).collect();
            let name_style = if !row.audible {
                Style::new().fg(dim())
            } else if view.selected == Some(r) {
                Style::new().fg(accent()).bold()
            } else {
                Style::new().bold()
            };
            put(buf, inner.x, y, &name, name_style);
            for c in first..first + shown {
                let cell = row.cells[c];
                let fg = match cell {
                    _ if !row.audible => dim(),
                    Cell::Hit { .. } => color,
                    Cell::Held => soft,
                    Cell::Dropped | Cell::Silence => dim(),
                };
                let mut style = Style::new().fg(fg);
                if grid.current == Some(c) {
                    style = style.bg(playing);
                }
                if marked(r, c) {
                    style = style.bg(theme.suggestion);
                }
                if cursor == Some((r, c)) {
                    // El cursor para rellenar: invertido, encima de lo demás.
                    style = style.add_modifier(Modifier::REVERSED).bold();
                }
                put(buf, column_x(c), y, &cell.glyph().to_string(), style);
            }
        }
        // El resumen: cuántas pistas se oyen; los huecos, en su color.
        let y = row_y(1 + track_rows.min(tracks));
        put(buf, inner.x, y, "Σ", Style::new().bold());
        for c in first..first + shown {
            let count = grid.counts[c];
            let text = if count > 9 {
                "+".to_string()
            } else {
                count.to_string()
            };
            let style = if count == 0 && marked(usize::MAX, c) {
                Style::new().fg(theme.on_accent).bg(theme.suggestion).bold()
            } else if count == 0 {
                Style::new().fg(theme.on_accent).bg(theme.gap).bold()
            } else if grid.current == Some(c) {
                Style::new().bg(playing)
            } else {
                Style::new().fg(dim())
            };
            put(buf, column_x(c), y, &text, style);
        }
        // Las sugerencias de relleno, una por línea.
        for (i, s) in view.fill_suggestions.iter().take(notes).enumerate() {
            let name = grid.rows.get(s.row).map_or("", |r| r.name.as_str());
            let step = s.bar * grid.bar_steps as u64 + s.col as u64;
            let line = Line::from(vec![
                Span::from("→ ").fg(theme.suggestion).bold(),
                Span::from(format!(
                    "compás {} paso {}: {name} «{}»",
                    step / grid.bar_steps.max(1) as u64,
                    step % grid.bar_steps.max(1) as u64 + 1,
                    s.hit
                ))
                .bold(),
                Span::from(if s.why.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", s.why)
                })
                .fg(dim()),
            ]);
            line.render(
                Rect {
                    y: y + 1 + i as u16,
                    height: 1,
                    ..inner
                },
                buf,
            );
        }
    }
}

/// Ancho de cada tira del mezclador.
const STRIP: u16 = 9;

/// Medidor vertical de `rows` filas, de abajo arriba (la primera es la de
/// arriba), con octavos de celda: `level` de 0 a 1.
pub fn vertical_meter(level: f32, rows: u16) -> Vec<char> {
    const LOWER: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let eighths = (level.clamp(0.0, 1.0) * rows as f32 * 8.0).round() as u32;
    (0..rows as u32)
        .map(|row| {
            // Octavos que llenan esta fila, contando desde abajo.
            let from_bottom = rows as u32 - 1 - row;
            match eighths.saturating_sub(from_bottom * 8).min(8) {
                0 => ' ',
                n => LOWER[n as usize - 1],
            }
        })
        .collect()
}

/// Texto de un nivel en dB (`-6.0`, `-∞`).
fn db_text(level: f32) -> String {
    if level > 0.0 {
        format!("{:+.1}", 20.0 * level.log10())
    } else {
        "-∞".into()
    }
}

/// Mezclador de la ventana principal sin editor: una tira por pista con
/// su medidor vertical (en rojo si satura), el nivel en dB, el volumen,
/// mute y solo y los envíos, y una más para el master (antes del
/// limitador, con LIM y SAT). Si no caben, el título dice cuántas se ven
/// (`mezclador 6/8`).
pub struct MixerPanel<'a>(pub &'a ViewModel);

impl MixerPanel<'_> {
    /// Ancho que piden `tracks` tiras más la del master (con el borde).
    pub fn width(tracks: usize) -> u16 {
        (tracks as u16 + 1) * STRIP + 2
    }
}

/// Dónde cae el ratón en el mezclador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerHit {
    /// La tira de la pista `i` (fuera de sus botones).
    Strip(usize),
    /// Su `M` o su `S`.
    Mute(usize),
    Solo(usize),
}

/// La geometría del mezclador tal como se dibuja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixerLayout {
    pub inner: Rect,
    /// Tiras de pista que se ven (la del master va detrás).
    pub shown: usize,
    /// Filas del medidor.
    pub meter_rows: u16,
}

impl MixerLayout {
    pub fn new(view: &ViewModel, area: Rect) -> Self {
        // La del master siempre; las pistas, las que quepan.
        let room = (area.width.saturating_sub(2) / STRIP).saturating_sub(1) as usize;
        let inner = Block::bordered().inner(area);
        MixerLayout {
            inner,
            shown: view.tracks.len().min(room),
            meter_rows: inner.height.saturating_sub(5),
        }
    }

    /// La fila de los botones `M` y `S`.
    fn flags_row(&self) -> u16 {
        self.inner.y + 1 + self.meter_rows + 2
    }

    /// Qué hay en la celda (`x`, `y`) de la terminal.
    pub fn hit(&self, x: u16, y: u16) -> Option<MixerHit> {
        let inner = self.inner;
        if inner.height < 6 || !inner.contains(ratatui::layout::Position::new(x, y)) {
            return None;
        }
        let i = ((x - inner.x) / STRIP) as usize;
        if i >= self.shown {
            return None;
        }
        let at = (x - inner.x) % STRIP;
        Some(match (y == self.flags_row(), at) {
            (true, 0) => MixerHit::Mute(i),
            (true, 2) => MixerHit::Solo(i),
            _ => MixerHit::Strip(i),
        })
    }
}

impl Widget for MixerPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let count = view.tracks.len();
        let MixerLayout {
            shown, meter_rows, ..
        } = MixerLayout::new(view, area);
        let title = if shown < count {
            format!(" mezclador {shown}/{count} ")
        } else {
            " mezclador ".to_string()
        };
        let block = panel_block(view, crate::focus::Panel::Mixer).title(title);
        let inner = block.inner(area);
        block.render(area, buf);
        // Nombre, al menos una fila de medidor, dB, volumen, mute/solo y
        // envíos.
        if inner.height < 6 || inner.width < STRIP {
            return;
        }
        let strip = |i: u16| Rect {
            x: inner.x + i * STRIP,
            width: STRIP - 1,
            ..inner
        };
        for (i, track) in view.tracks.iter().enumerate().take(shown) {
            let area = strip(i as u16);
            let audible = view.audible(i);
            let name: String = track.name.chars().take(STRIP as usize - 1).collect();
            let name_style = if view.selected == Some(i) {
                Style::new().fg(accent()).bold()
            } else if audible {
                Style::new().bold()
            } else {
                Style::new().fg(dim())
            };
            buf.set_string(area.x, area.y, name, name_style);
            let color = if track.clipping {
                theme::get().meter_clip
            } else if audible {
                meter_color()
            } else {
                dim()
            };
            draw_vertical_meter(track.level, area, meter_rows, color, buf);
            let below = area.y + 1 + meter_rows;
            buf.set_string(area.x, below, db_text(track.level), Style::new().fg(dim()));
            buf.set_string(
                area.x,
                below + 1,
                format!("vol {:.2}", track.gain),
                Style::new(),
            );
            let flag = |on: bool, bg: Color| {
                if on {
                    Style::new().fg(on_accent()).bg(bg).bold()
                } else {
                    Style::new().fg(dim())
                }
            };
            buf.set_string(area.x, below + 2, "M", flag(track.mute, theme::get().mute));
            buf.set_string(
                area.x + 2,
                below + 2,
                "S",
                flag(track.solo, theme::get().solo),
            );
            if track.clipping {
                buf.set_string(
                    area.x + 4,
                    below + 2,
                    "SAT",
                    Style::new().fg(error_color()).bold(),
                );
            }
            let sends = sends_text(track.sends);
            buf.set_string(
                area.x,
                below + 3,
                sends
                    .trim_start_matches(" → ")
                    .chars()
                    .take(STRIP as usize - 1)
                    .collect::<String>(),
                Style::new().fg(dim()),
            );
        }
        // El master, a continuación.
        let area = strip(shown as u16);
        let master = &view.master;
        buf.set_string(area.x, area.y, "master", Style::new().bold());
        let theme = theme::get();
        let color = if master.clipping {
            theme.meter_clip
        } else if master.limiting {
            theme.meter_mid
        } else {
            theme.meter
        };
        draw_vertical_meter(master.level, area, meter_rows, color, buf);
        let below = area.y + 1 + meter_rows;
        buf.set_string(area.x, below, db_text(master.level), Style::new().fg(dim()));
        if master.limiting {
            buf.set_string(
                area.x,
                below + 2,
                "LIM",
                Style::new().fg(theme.on_accent).bg(theme.meter_mid),
            );
        }
        if master.clipping {
            buf.set_string(
                area.x + 4,
                below + 2,
                "SAT",
                Style::new().fg(theme.on_accent).bg(theme.meter_clip),
            );
        }
    }
}

/// El medidor vertical de una tira: dos columnas bajo el nombre.
fn draw_vertical_meter(level: f32, strip: Rect, rows: u16, color: Color, buf: &mut Buffer) {
    // El último cuarto de arriba, en `nivel_alto` si el nivel es normal.
    let theme = theme::get();
    let high = if color == theme.meter {
        theme.meter_high
    } else {
        color
    };
    let high_rows = rows - (rows as f32 * METER_HIGH_FROM).round() as u16;
    for (row, cell) in vertical_meter(level, rows).into_iter().enumerate() {
        let y = strip.y + 1 + row as u16;
        let fg = if (row as u16) < high_rows {
            high
        } else {
            color
        };
        // Lo que no llega, una guía tenue.
        let (symbol, style) = match cell {
            ' ' => ('·', Style::new().fg(dim())),
            c => (c, Style::new().fg(fg)),
        };
        for dx in 0..2 {
            buf[(strip.x + dx, y)].set_char(symbol).set_style(style);
        }
    }
}

/// Envíos de una pista a los buses, para el panel de efectos: `
/// → d0.30 r0.15` (vacío sin envíos).
pub fn sends_text(sends: [f32; 2]) -> String {
    sends_text_moving(sends, [false; 2])
}

/// Como [`sends_text`], con `∿` en los envíos que se mueven con una curva.
pub fn sends_text_moving(sends: [f32; 2], moving: [bool; 2]) -> String {
    let parts: Vec<String> = [("d", sends[0], moving[0]), ("r", sends[1], moving[1])]
        .iter()
        .filter(|(_, s, m)| *s > 0.0 || *m)
        .map(|(bus, s, m)| {
            if *m {
                format!("{bus}∿")
            } else {
                format!("{bus}{s:.2}")
            }
        })
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" → {}", parts.join(" "))
    }
}

/// El pan de una pista para el panel de efectos: ` pan -0.30`, ` pan ∿`
/// si se mueve, o nada al centro.
/// Lo que vale ahora el parámetro `target` de la pista, si tiene lane.
fn live_of<'a>(
    track: &'a crate::model::TrackView,
    target: &script::LaneTarget,
) -> Option<&'a crate::model::LiveParam> {
    track.live.iter().find(|l| &l.target == target)
}

/// Columnas de la barra de un parámetro en vivo.
const LIVE_BAR: usize = 5;

/// Lo que vale ahora un parámetro con lane, para ponerlo junto a él: el
/// valor con su unidad tras `▸` (en vivo, no lo escrito) y una barra.
fn live_spans(live: &crate::model::LiveParam) -> Vec<Span<'static>> {
    vec![
        Span::from(format!(
            " ▸{}",
            crate::units::with_unit(&live.name, live.value)
        ))
        .fg(accent())
        .bold(),
        Span::from(format!(" {}", meter(live.level, LIVE_BAR))).fg(accent()),
    ]
}

/// Los envíos con los que tienen lane en vivo: `→ d▸0.30 r0.15`.
fn sends_text_live(
    sends: [f32; 2],
    moving: [bool; engine::MIX_PARAMS],
    live: [Option<f32>; 2],
) -> String {
    let parts: Vec<String> = [("d", 0usize), ("r", 1)]
        .iter()
        .filter_map(|&(bus, i)| match live[i] {
            Some(v) => Some(format!("{bus}▸{v:.2}")),
            None if moving[engine::MIX_SEND + i] => Some(format!("{bus}∿")),
            None if sends[i] > 0.0 => Some(format!("{bus}{:.2}", sends[i])),
            None => None,
        })
        .collect();
    format!(" → {}", parts.join(" "))
}

fn pan_text(track: &crate::model::TrackView) -> String {
    pan_text_of(track.pan, track.mix_moving[engine::MIX_PAN])
}

fn pan_text_of(pan: f32, moving: bool) -> String {
    if moving {
        " pan ∿".into()
    } else if pan != 0.0 {
        format!(" pan {pan:+.2}")
    } else {
        String::new()
    }
}

/// La columna de un grupo en el panel de efectos: `▣ nombre ← pistas`,
/// volumen, nivel y su cadena.
fn group_column(group: &crate::model::GroupView, width: usize) -> Vec<Line<'static>> {
    let mut lines = vec![
        Line::from(vec![
            Span::from(format!("▣ {}", group.name)).bold().fg(accent()),
            Span::from(format!(" ← {}", group.tracks.join(", "))).fg(dim()),
        ]),
        Line::from(vec![
            Span::raw(format!(
                "vol {:.2}{} ",
                group.gain,
                if group.mix_moving[engine::MIX_GAIN] {
                    "∿"
                } else {
                    ""
                }
            )),
            Span::from(meter(
                group.gain / engine::MAX_GAIN,
                width.saturating_sub(4),
            ))
            .fg(accent()),
            Span::from(pan_text_of(group.pan, group.mix_moving[engine::MIX_PAN])).fg(dim()),
            Span::from(sends_text_moving(
                group.sends,
                [
                    group.mix_moving[engine::MIX_SEND],
                    group.mix_moving[engine::MIX_SEND + 1],
                ],
            ))
            .fg(dim()),
        ]),
        Line::from(vec![
            Span::raw("nivel "),
            Span::from(meter(group.level, width)).fg(meter_color()),
        ]),
    ];
    if group.fx.is_empty() {
        lines.push(Line::from("sin efectos").fg(dim()));
    }
    for (i, fx) in group.fx.iter().enumerate() {
        let moving: Vec<String> = group
            .automated
            .iter()
            .filter(|(f, _)| *f == i)
            .map(|(_, p)| format!("∿{p}"))
            .collect();
        lines.push(Line::from(vec![
            Span::raw(format!("› {}", fx_text(fx))),
            Span::from(if moving.is_empty() {
                String::new()
            } else {
                format!(" {}", moving.join(" "))
            })
            .fg(accent()),
        ]));
    }
    lines
}

/// Alto del panel de efectos: nombre, volumen, nivel y hasta 4 efectos
/// (los tests dibujan el panel suelto con este alto).
#[cfg(test)]
pub const FX_PANEL_HEIGHT: u16 = 3 + engine::MAX_FX as u16 + 2;
/// Alto del panel de efectos: una fila más si alguna pista tiene efectos
/// por corte (así siempre cabe al menos su línea resumida).
#[cfg(test)]
pub fn fx_panel_height(view: &ViewModel) -> u16 {
    FX_PANEL_HEIGHT + u16::from(view.tracks.iter().any(|t| !t.slice_fx.is_empty()))
}

/// Ancho mínimo de cada columna del panel de efectos.
const FX_COLUMN_MIN: u16 = 20;

/// Panel inferior: una columna por pista con su volumen, su nivel y su
/// cadena de efectos.
pub struct FxPanel<'a>(pub &'a ViewModel);

impl Widget for FxPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let mut title = " efectos por pista ".to_string();
        if !view.macros.is_empty() {
            let macros: Vec<String> = view
                .macros
                .iter()
                .map(|(name, value)| format!("{name} {value:.2}"))
                .collect();
            title.push_str(&format!("· macros: {} ", macros.join(" · ")));
        }
        let block = panel_block(view, crate::focus::Panel::Fx).title(title);
        let inner = block.inner(area);
        block.render(area, buf);
        if view.tracks.is_empty() {
            Line::from("sin pistas").fg(dim()).render(inner, buf);
            return;
        }
        // Tantas columnas como quepan (las pistas y detrás los grupos); las
        // que no caben no se dibujan.
        let fit = (inner.width / FX_COLUMN_MIN).max(1) as usize;
        let shown = (view.tracks.len() + view.groups.len()).min(fit);
        let columns =
            Layout::horizontal(vec![Constraint::Ratio(1, shown as u32); shown]).split(inner);
        for (group, column) in view
            .groups
            .iter()
            .zip(columns.iter().skip(view.tracks.len()))
        {
            let width = column.width.saturating_sub(7).clamp(4, 12) as usize;
            Paragraph::new(group_column(group, width)).render(*column, buf);
        }
        for (i, (track, column)) in view.tracks.iter().zip(columns.iter()).enumerate() {
            let width = column.width.saturating_sub(7).clamp(4, 12) as usize;
            let name = Span::from(track.name.clone()).bold();
            let name = if view.selected == Some(i) {
                name.fg(accent())
            } else {
                name
            };
            let mut title = vec![name];
            if track.mute {
                title.push(Span::from(" MUTE").fg(on_accent()).bg(theme::get().mute));
            } else if track.solo {
                title.push(Span::from(" SOLO").fg(on_accent()).bg(theme::get().solo));
            } else if !view.audible(i) {
                title.push(Span::from(" (solo de otra)").fg(dim()));
            }
            if track.swing > 50.0 {
                title.push(Span::from(format!(" · swing {}", track.swing)).fg(dim()));
            }
            if track.gate {
                title.push(Span::from(" · gate").fg(dim()));
            }
            if let Some((channel, base)) = track.midi {
                // En un instrumento, cada nota sale a su altura: sin base.
                let text = match track.instrument {
                    Some(_) => format!(" · MIDI {channel}"),
                    None => format!(" · MIDI {channel}/{base}"),
                };
                title.push(Span::from(text).fg(dim()));
            }
            if let Some(i) = track.instrument {
                let kind = track
                    .synth
                    .as_ref()
                    .map_or(String::new(), |s| format!("{} ", s.kind));
                title.push(
                    Span::from(format!(
                        " · ♪ {kind}{} {}/{}",
                        script::patterns::note_name(i.root),
                        i.sounding,
                        i.voices
                    ))
                    .fg(dim()),
                );
            }
            if let Some(formant) = track.formant {
                let text = if formant == 0.0 {
                    " · formant 0".to_string()
                } else {
                    format!(" · formant {formant:+}")
                };
                title.push(Span::from(text).fg(dim()));
            }
            if let Some(grains) = &track.grains {
                title.push(Span::from(format!(" · {grains}")).fg(dim()));
            }
            if let Some(group) = track.choke {
                title.push(Span::from(format!(" · choke {group}")).fg(dim()));
            }
            if let Some(group) = &track.group {
                title.push(Span::from(format!(" · ▣ {group}")).fg(dim()));
            }
            // El volumen, el pan y los envíos con lane: lo que valen ahora.
            let mix_live = |index: usize| live_of(track, &script::LaneTarget::Mix(index));
            let gain_live = mix_live(engine::MIX_GAIN);
            let pan_span = match mix_live(engine::MIX_PAN) {
                Some(live) => Span::from(format!(" pan ▸{:+.2}", live.value)).fg(accent()),
                None => Span::from(pan_text(track)).fg(dim()),
            };
            let send_live = [
                mix_live(engine::MIX_SEND).map(|l| l.value),
                mix_live(engine::MIX_SEND + 1).map(|l| l.value),
            ];
            let sends_span = if send_live.iter().any(Option::is_some) {
                Span::from(sends_text_live(track.sends, track.mix_moving, send_live)).fg(accent())
            } else {
                Span::from(sends_text_moving(
                    track.sends,
                    [
                        track.mix_moving[engine::MIX_SEND],
                        track.mix_moving[engine::MIX_SEND + 1],
                    ],
                ))
                .fg(dim())
            };
            let mut lines = vec![
                Line::from(title),
                Line::from(vec![
                    match gain_live {
                        Some(live) => Span::from(format!("vol ▸{:.2}∿ ", live.value))
                            .fg(accent())
                            .bold(),
                        None => Span::raw(format!(
                            "vol {:.2}{} ",
                            track.gain,
                            if track.mix_moving[engine::MIX_GAIN] {
                                "∿"
                            } else {
                                ""
                            }
                        )),
                    },
                    Span::from(meter(
                        gain_live.map_or(track.gain, |l| l.value) / engine::MAX_GAIN,
                        width.saturating_sub(4),
                    ))
                    .fg(accent()),
                    // Pan de la pista, si no está al centro (o se mueve).
                    pan_span,
                    // Envíos a los buses: `→ d0.30 r0.15`.
                    sends_span,
                ]),
                Line::from(vec![
                    Span::raw("nivel "),
                    Span::from(meter(track.level, width)).fg(if track.clipping {
                        error_color()
                    } else {
                        meter_color()
                    }),
                    if track.clipping {
                        Span::from(" SAT").fg(error_color()).bold()
                    } else {
                        Span::raw("")
                    },
                ]),
            ];
            if track.fx.is_empty() && track.slice_fx.is_empty() {
                lines.push(Line::from("sin efectos").fg(dim()));
            }
            // Los de cada corte, que suenan antes que los de la pista:
            // `◇ 3 snare › crush 6b ÷1 · LP 800 Hz q2.00 ∿cutoff`. Si no
            // caben con los de la pista, una sola línea con los cortes.
            let room = (column.height as usize).saturating_sub(lines.len() + track.fx.len());
            if track.slice_fx.len() > room && !track.slice_fx.is_empty() {
                let names: Vec<String> = track
                    .slice_fx
                    .iter()
                    .map(|c| c.name(&track.labels))
                    .collect();
                lines.push(Line::from(format!("◇ efectos en {}", names.join(", "))).fg(dim()));
            } else {
                for chain in &track.slice_fx {
                    let mut spans =
                        vec![Span::from(format!("◇ {} › ", chain.name(&track.labels))).fg(dim())];
                    for (i, fx) in chain.fx.iter().enumerate() {
                        if i > 0 {
                            spans.push(Span::from(" · ").fg(dim()));
                        }
                        spans.push(Span::raw(fx_text(fx)));
                        for (_, p) in chain.automated.iter().filter(|(f, _)| *f == i) {
                            spans.push(Span::from(format!(" ∿{p}")).fg(accent()));
                        }
                    }
                    lines.push(Line::from(spans));
                }
            }
            for (i, fx) in track.fx.iter().enumerate() {
                // Los parámetros que se mueven (ramp, lfo): `∿cutoff`.
                // Con lane, además, lo que vale ahora (en vivo, no lo
                // escrito): `∿cutoff ▸1.23 kHz ███░░`.
                let mut spans = vec![Span::raw(format!(
                    "› {}",
                    fx_text_named(
                        fx,
                        fx.sidechain().and_then(|k| view
                            .tracks
                            .iter()
                            .find(|t| t.slot == Some(k))
                            .map(|t| t.name.as_str()))
                    )
                ))];
                for (_, p) in track.automated.iter().filter(|(f, _)| *f == i) {
                    spans.push(Span::from(format!(" ∿{p}")).fg(accent()));
                    let target = script::LaneTarget::Fx { slot: i, param: p };
                    if let Some(live) = live_of(track, &target) {
                        spans.extend(live_spans(live));
                    }
                }
                lines.push(Line::from(spans));
            }
            Paragraph::new(lines).render(*column, buf);
        }
    }
}
