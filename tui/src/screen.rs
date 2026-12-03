//! La ventana principal sobre la rejilla de [`crate::layout`]: cabecera
//! con el transporte y el master, la regla de pasos con la línea de
//! tiempo, los paneles en su sitio, las pestañas con lo que no cabe, el
//! mensaje y las teclas del panel con el foco. Cada panel sigue siendo su
//! widget de `ui`; aquí solo se decide dónde va y se apunta, para el
//! ratón, dónde quedó.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Widget};

use crate::app::{App, PanelAreas};
use crate::focus::Panel;
use crate::layout::{self, Dock, Needs, Size, Tab};
use crate::model::ViewModel;
use crate::ui::{self, accent, dim, error_color};

/// Lo que pide la vista a la rejilla.
pub fn needs(view: &ViewModel) -> Needs {
    Needs {
        editor: !view.editor_outside,
        roll: view.roll.is_some(),
        mixer_width: ui::MixerPanel::width(view.tracks.len()),
        dock_want: 0,
        menu: view.menu_bar,
        master_viz: view.master_viz,
        occupancy: view.occupancy.is_some(),
        viz: view.viz.iter().any(|p| p.line.is_none()),
        sidechain: view.sidechain.is_some(),
        clash: view.clash_table.is_some(),
        explorer: view.files.0,
        explorer_overlay: view.files.1,
        explorer_width: view.files.2,
        editor_place: view.editor_layout.0,
        editor_rows: view.editor_layout.1,
    }
}

/// La pestaña que se ve en `dock`: la del panel con el foco si está ahí;
/// si no, la elegida; si tampoco está, la primera.
pub fn shown_tab(view: &ViewModel, dock: &Dock) -> Tab {
    let focus = Tab::Panel(view.focus);
    if dock.tabs.contains(&focus) {
        focus
    } else if dock.tabs.contains(&view.dock_tab) {
        view.dock_tab
    } else {
        dock.tabs.first().copied().unwrap_or_default()
    }
}

/// Filas que pide `tab` para verse entera (0: se adapta a las que haya).
fn tab_height(view: &ViewModel, tab: Tab) -> u16 {
    match tab {
        // Los efectos: el título, el volumen, el nivel, los de la pista que
        // más tenga (y la línea de los de los cortes) y los bordes.
        Tab::Panel(Panel::Fx) => {
            let most = view.tracks.iter().map(|t| t.fx.len()).max().unwrap_or(0);
            let slices = view.tracks.iter().any(|t| !t.slice_fx.is_empty());
            (most.max(1) + 3 + usize::from(slices) + 2) as u16
        }
        Tab::Panel(Panel::Lanes) => view.lanes.as_ref().map_or(0, |l| l.height()),
        Tab::Panel(Panel::Occupancy) => ui::OccupancyPanel::height(view),
        Tab::Sidechain => view.sidechain.as_ref().map_or(0, |s| s.height()),
        Tab::Viz => crate::viz::total_height(&ui::stacked_viz(view)),
        // El scope y el espectro del master: bordes, sus filas y, en el
        // espectro, el eje (con menos de tres, el espectrograma no cabe).
        Tab::Panel(Panel::Scope) => 7,
        Tab::Panel(Panel::Spectrum) => 9,
        Tab::Clash => view.clash_table.as_ref().map_or(0, |t| match &t.matrix {
            Some(m) => m.height() + 2 + u16::from(t.stale),
            None => t.rows.len().max(t.clashes.len()) as u16 + 5,
        }),
        _ => 0,
    }
}

/// La rejilla de `screen` para `view`: con el alto que pida la pestaña
/// que se va a ver.
pub fn grid_of(view: &ViewModel, screen: Rect) -> layout::Grid {
    let mut needs = needs(view);
    let first = layout::grid(screen, &needs);
    let Some(dock) = &first.dock else {
        return first;
    };
    needs.dock_want = tab_height(view, shown_tab(view, dock));
    if needs.dock_want == 0 {
        return first;
    }
    layout::grid(screen, &needs)
}

/// Dibuja la ventana principal.
pub fn draw(frame: &mut Frame, app: &mut App) {
    app.frame_viz();
    app.frame_bar();
    let view = app.view();
    let screen = frame.area();
    let grid = grid_of(&view, screen);
    let mut panels = PanelAreas::default();
    app.editor_area = None;
    app.wave_layout = None;
    app.clash.layout = None;
    let mut roll_area = None;
    let mut lanes_area = None;

    if grid.size == Size::Tiny {
        if let Some(area) = grid.header {
            Header(&view).render(area, frame.buffer_mut());
        }
        if let Some(area) = grid.message {
            let text = format!(
                "terminal demasiado pequeña ({}×{}) · el audio sigue · {}",
                screen.width, screen.height, view.message
            );
            Paragraph::new(text)
                .wrap(ratatui::widgets::Wrap { trim: true })
                .fg(dim())
                .render(area, frame.buffer_mut());
        }
        app.set_roll_area(None);
        app.set_lanes_area(None);
        app.clear_files_layout();
        app.panels = panels;
        // La rejilla también: el ratón no debe llegar a lo que ya no se ve.
        app.set_grid(grid);
        return;
    }

    if let Some(area) = grid.menu {
        draw_menu_bar(&view, area, frame.buffer_mut());
    }
    if let Some(area) = grid.header {
        Header(&view).render(area, frame.buffer_mut());
    }
    if let Some(area) = grid.ruler {
        Ruler(&view).render(area, frame.buffer_mut());
    }
    // El explorador en su columna.
    match grid.explorer {
        Some(area) if !grid.explorer_overlay => {
            panels.focus.push((area, Panel::Files));
            let files = app.place_files(area, false);
            crate::files_panel::FilesPanel(&files).render(area, frame.buffer_mut());
        }
        Some(_) => {}
        None => app.clear_files_layout(),
    }
    // Lo que flota, primero en la lista del foco: el ratón lo encuentra
    // antes que lo que tapa.
    for (area, panel) in grid.overlays() {
        panels.focus.push((area, panel));
    }
    let mut popup = match grid.editor.filter(|_| !grid.floating) {
        Some(area) => {
            panels.focus.push((area, Panel::Code));
            ui::draw_editor(frame, app, &view, area)
        }
        None => None,
    };
    if let Some(area) = grid.wave {
        panels.focus.push((area, Panel::Wave));
        draw_wave(&view, area, frame.buffer_mut());
        let window = view
            .selected
            .and_then(|i| view.tracks.get(i))
            .map(|t| t.window.clone().unwrap_or(0..t.sample_frames));
        app.wave_layout =
            window.map(|w| crate::ui::WaveLayout::new(Block::bordered().inner(area), w));
    }
    let mut place = |panel: Panel, area: Rect, frame: &mut Frame, panels: &mut PanelAreas| {
        panels.focus.push((area, panel));
        draw_panel(
            &view,
            panel,
            area,
            frame,
            panels,
            &mut roll_area,
            &mut lanes_area,
        );
    };
    for panel in [Panel::Tracker, Panel::Mixer, Panel::Fx, Panel::Lanes] {
        if let Some(area) = grid.area_of(panel) {
            place(panel, area, frame, &mut panels);
        }
    }
    if let Some(dock) = &grid.dock {
        let tab = shown_tab(&view, dock);
        let (strip, body) = take_strip(dock.area);
        panels.tabs = tab_strip(dock, tab, strip, frame.buffer_mut());
        match tab {
            Tab::Panel(panel) => place(panel, body, frame, &mut panels),
            Tab::Viz => {
                let stacked = ui::stacked_viz(&view);
                frame.render_widget(crate::viz::VizPanels(&stacked), body);
            }
            Tab::Sidechain => {
                if let Some(sidechain) = &view.sidechain {
                    frame.render_widget(crate::sidechain::SidechainPanel(sidechain), body);
                }
            }
            Tab::Clash => {
                app.clash.layout =
                    ui::ClashPanel(&view).render_with_layout(body, frame.buffer_mut());
            }
            Tab::None => {}
        }
    }
    if let Some(area) = grid.reference {
        Reference(&view).render(area, frame.buffer_mut());
    }
    if let Some(area) = grid.message {
        MessageLine(&view).render(area, frame.buffer_mut());
    }
    if let Some(area) = grid.keys {
        KeysLine(&view).render(area, frame.buffer_mut());
    }
    // Encima de lo demás: el explorador abierto a mano en una terminal
    // estrecha y, encima de todo, el editor flotante (tapan sin borrar lo
    // de detrás, que ya está dibujado).
    if let Some(area) = grid.explorer.filter(|_| grid.explorer_overlay) {
        let files = app.place_files(area, true);
        crate::files_panel::FilesPanel(&files).render(area, frame.buffer_mut());
    }
    if let Some(area) = grid.editor.filter(|_| grid.floating) {
        frame.render_widget(crate::theme::ClearPopup, area);
        popup = ui::draw_editor(frame, app, &view, area);
    }
    app.set_roll_area(roll_area);
    app.set_lanes_area(lanes_area);
    app.panels = panels;
    ui::draw_popups(frame, &view, popup);
    // El menú abierto, encima de todo; sin fila propia (terminal pequeña),
    // su barra tapa la de arriba mientras está abierto.
    if let Some(menu) = &view.menu {
        let bar = grid.menu.unwrap_or(Rect {
            height: 1,
            ..screen
        });
        draw_menu_bar(&view, bar, frame.buffer_mut());
        let area = crate::menu::dropdown_area(screen, bar, menu);
        crate::menu::Dropdown(menu).draw(screen, area, frame.buffer_mut());
    }
    app.set_grid(grid);
    if crate::theme::ascii() {
        to_ascii(frame.buffer_mut());
    }
}

/// El dibujo de cajas, los bloques y los símbolos, en ASCII (para una
/// terminal sin Unicode: `[interfaz] ascii` o un `LANG` sin UTF-8). Lo que
/// no está en la tabla (las letras con tilde del texto) se queda.
pub fn to_ascii(buf: &mut Buffer) {
    for cell in buf.content.iter_mut() {
        let mut chars = cell.symbol().chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            continue;
        };
        if c.is_ascii() {
            continue;
        }
        if let Some(plain) = ascii_of(c) {
            cell.set_char(plain);
        }
    }
}

/// El equivalente en ASCII de un símbolo de la interfaz.
fn ascii_of(c: char) -> Option<char> {
    Some(match c {
        '┌' | '┐' | '└' | '┘' | '├' | '┤' | '┬' | '┴' | '┷' | '┼' | '╭' | '╮' | '╯' | '╰' => {
            '+'
        }
        '─' | '━' | '╾' | '╌' | '┄' | '−' | '–' => '-',
        '│' | '┃' | '┊' | '┆' | '╎' | '▏' | '▎' | '▍' => '|',
        '█' | '▇' | '▆' | '▓' | '■' | '▙' | '▛' | '▜' | '▟' => '#',
        '▅' | '▄' | '▃' | '▒' | '▌' | '▋' | '▊' | '▉' | '▐' | '▚' | '▞' => {
            '='
        }
        '▂' | '▁' | '░' | '▖' | '▗' | '▘' | '▝' => '.',
        '▀' | '▔' => '\'',
        '▶' | '▸' | '›' | '→' | '»' => '>',
        '◀' | '◂' | '‹' | '←' | '«' | '⏮' => '<',
        '▲' | '↑' => '^',
        '▼' | '↓' => 'v',
        '·' | '•' | '●' | '◉' | '◇' | '◆' | '▣' => '*',
        '✗' | '×' => 'x',
        '⚠' => '!',
        'ⓘ' => 'i',
        '…' => '~',
        '∿' | '⟳' => '~',
        '±' => '+',
        '÷' => '/',
        '❄' => '*',
        '♪' | '♩' => 'o',
        _ => return None,
    })
}
fn draw_menu_bar(view: &ViewModel, area: Rect, buf: &mut Buffer) {
    crate::menu::MenuBar {
        open: view.menu.as_ref().map(|m| m.open),
        hint: "F10 menú · F1 paleta ",
    }
    .render(area, buf);
}

/// La primera fila de `area` (las pestañas) y lo demás.
fn take_strip(area: Rect) -> (Rect, Rect) {
    let strip = Rect { height: 1, ..area };
    let body = Rect {
        y: area.y + 1,
        height: area.height.saturating_sub(1),
        ..area
    };
    (strip, body)
}

/// La onda del sample: la grande si hay alto, la compacta si no; con el
/// foco en el explorador, la del sample que se preescucha.
fn draw_wave(view: &ViewModel, area: Rect, buf: &mut Buffer) {
    if let Some(preview) = &view.files.3 {
        let block = ui::panel_block(view, Panel::Wave).title(format!(
            " sample · vista previa · {} · {} ",
            preview.name, preview.info
        ));
        let inner = block.inner(area);
        block.render(area, buf);
        ui::draw_waveform(&preview.waveform, inner, buf, ui::wave_color());
        return;
    }
    if area.height >= 9 {
        ui::BigSamplePanel(view).render(area, buf);
    } else {
        ui::SamplePanel(view).render(area, buf);
    }
}

/// Un panel en `area`, y lo que el ratón necesita saber de él.
fn draw_panel(
    view: &ViewModel,
    panel: Panel,
    area: Rect,
    frame: &mut Frame,
    panels: &mut PanelAreas,
    roll_area: &mut Option<Rect>,
    lanes_area: &mut Option<Rect>,
) {
    let buf = frame.buffer_mut();
    match panel {
        Panel::Tracker => match &view.roll {
            Some(roll) => {
                crate::roll_panel::RollPanel(roll).render(area, buf);
                *roll_area = Some(area);
            }
            None => {
                ui::FullTrackerPanel(view).render(area, buf);
                panels.tracker = Some(ui::TrackerLayout::new(view, area));
            }
        },
        Panel::Mixer => {
            ui::MixerPanel(view).render(area, buf);
            panels.mixer = Some(ui::MixerLayout::new(view, area));
        }
        Panel::Fx => ui::FxPanel(view).render(area, buf),
        Panel::Lanes => match &view.lanes {
            Some(lanes) => {
                crate::lanes_panel::LanesPanel(lanes).render(area, buf);
                *lanes_area = Some(area);
            }
            None => empty(view, panel, "sin pistas", area, buf),
        },
        Panel::Spectrum if view.master_spectrum.is_some() => {
            let spectrum = view.master_spectrum.as_ref().unwrap();
            let title = format!(" {} · master · {} ", panel.title(), spectrum.style.name());
            crate::viz::master::MasterSpectrumPanel {
                view: spectrum,
                block: ui::panel_block(view, panel).title(title),
            }
            .render(area, buf);
        }
        Panel::Scope | Panel::Spectrum => match master_viz(view, panel) {
            // Tan alto como su sitio.
            Some(viz) => {
                let mut viz = viz.clone();
                let rows = area.height.saturating_sub(2);
                match &mut viz {
                    crate::viz::VizView::Scope(s) => s.size = rows,
                    crate::viz::VizView::Spectrum(s) => s.size = rows,
                    _ => {}
                }
                crate::viz::VizPanels(std::slice::from_ref(&viz)).render(area, buf);
            }
            None => empty(
                view,
                panel,
                "esperando audio del master (suena al dar marcha)",
                area,
                buf,
            ),
        },
        Panel::Occupancy => {
            ui::OccupancyPanel(view).render(area, buf);
            panels.occupancy = ui::OccupancyLayout::new(view, area);
        }
        Panel::Code | Panel::Wave | Panel::Files => {}
    }
}

/// La visualización del master de `panel`.
fn master_viz(view: &ViewModel, panel: Panel) -> Option<&crate::viz::VizView> {
    let index = usize::from(panel == Panel::Spectrum);
    view.master_views.get(index)
}

/// Un panel sin nada que enseñar: su borde y por qué.
fn empty(view: &ViewModel, panel: Panel, why: &str, area: Rect, buf: &mut Buffer) {
    Paragraph::new(Line::from(why.to_string()).fg(dim()))
        .block(ui::panel_block(view, panel).title(format!(" {} ", panel.title())))
        .render(area, buf);
}

/// Las pestañas del dock en `strip`, con la que se ve resaltada. Si no
/// caben todas, empiezan más adelante para que se vea la elegida, con `‹`
/// y `›` donde hay más. Devuelve dónde quedó cada una (para el ratón).
fn tab_strip(dock: &Dock, shown: Tab, strip: Rect, buf: &mut Buffer) -> Vec<(Rect, Tab)> {
    let theme = crate::theme::get();
    buf.set_style(strip, Style::new().bg(theme.header));
    let labels: Vec<String> = dock
        .labels()
        .into_iter()
        .map(|l| format!(" {l} "))
        .collect();
    let widths: Vec<u16> = labels
        .iter()
        .map(|l| l.chars().count() as u16 + 1)
        .collect();
    let room = strip.width.saturating_sub(2);
    let chosen = dock.tabs.iter().position(|t| *t == shown).unwrap_or(0);
    // La primera que se ve: la menor que deja ver la elegida.
    let mut first = 0;
    while first < chosen && widths[first..=chosen].iter().sum::<u16>() > room {
        first += 1;
    }
    let mut x = strip.x;
    if first > 0 {
        buf.set_string(x, strip.y, "‹", Style::new().fg(theme.dim).bg(theme.header));
        x += 1;
    }
    let mut hits = Vec::new();
    for (i, (tab, label)) in dock.tabs.iter().zip(&labels).enumerate().skip(first) {
        let width = label.chars().count() as u16;
        if x + width
            > strip
                .right()
                .saturating_sub(u16::from(i + 1 < dock.tabs.len()))
        {
            buf.set_string(
                strip.right() - 1,
                strip.y,
                "›",
                Style::new().fg(theme.dim).bg(theme.header),
            );
            break;
        }
        let style = if *tab == shown {
            Style::new().fg(ui::on_accent()).bg(accent()).bold()
        } else {
            Style::new().fg(dim()).bg(theme.header)
        };
        buf.set_string(x, strip.y, label, style);
        hits.push((
            Rect {
                x,
                y: strip.y,
                width,
                height: 1,
            },
            *tab,
        ));
        x += width + 1;
    }
    hits
}

/// La cabecera: el transporte (con los avisos) a la izquierda y el
/// master a la derecha.
pub struct Header<'a>(pub &'a ViewModel);

impl Widget for Header<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let theme = crate::theme::get();
        buf.set_style(area, Style::new().bg(theme.header).fg(theme.header_fg));
        let mut left = ui::transport_line(view);
        if let Some(error) = &view.error {
            let at = error.line.map_or(String::new(), |l| format!(" l.{l}"));
            left.push_span(
                Span::from(format!("   ✗ error{at}"))
                    .fg(error_color())
                    .bold(),
            );
        }
        // Los diagnósticos del texto, por gravedad.
        if !view.problems.is_empty() {
            use script::lint::Severity;
            left.push_span(Span::from("  "));
            for severity in [Severity::Error, Severity::Warning, Severity::Hint] {
                let n = view
                    .problems
                    .iter()
                    .filter(|p| p.severity == severity)
                    .count();
                if n > 0 {
                    let (mark, color) = ui::problem_mark(severity);
                    left.push_span(Span::from(format!(" {mark}{n}")).fg(color));
                }
            }
        }
        // Con el editor en su ventana, el archivo y el enlace (aquí no hay
        // borde del editor que los diga).
        if view.editor_outside {
            let dirty = if view.dirty { " ●" } else { "" };
            let link = view.link.as_deref().unwrap_or_default();
            left.push_span(Span::from(format!("   {}{dirty} · {link}", view.file)).fg(dim()));
        }
        let right = ui::master_line(&view.master);
        let right_width = right.width() as u16;
        let left_width = left.width() as u16;
        left.render(area, buf);
        // El master, a la derecha, si cabe detrás del transporte.
        if left_width + 2 + right_width <= area.width {
            let x = area.right() - right_width;
            right.render(
                Rect {
                    x,
                    width: right_width,
                    ..area
                },
                buf,
            );
        }
    }
}

/// La regla: la línea del compás ([`crate::bar_line`]) y, detrás, la
/// línea de tiempo de las secciones. Sin línea de tiempo, la línea ocupa
/// todo el ancho; con ella, lo que le deje el ancho más largo que puede
/// tener la línea de tiempo (así no cambia de largo con cada compás), y al
/// menos [`crate::bar_line::MIN_WITH_TIMELINE`]. Por debajo de
/// [`crate::bar_line::MIN_WIDTH`], solo la línea de tiempo.
pub struct Ruler<'a>(pub &'a ViewModel);

impl Ruler<'_> {
    /// Las columnas de la línea en una regla de `width`.
    pub fn line_width(view: &ViewModel, width: u16) -> u16 {
        use crate::bar_line::{GAP, MIN_WIDTH, MIN_WITH_TIMELINE};
        let line = match &view.timeline {
            None => width,
            Some(timeline) => {
                let reserved = ui::TimelineBar::widest(timeline).min(u16::MAX as usize) as u16;
                width
                    .saturating_sub(reserved.saturating_add(GAP))
                    .max(MIN_WITH_TIMELINE)
                    .min(width)
            }
        };
        if line < MIN_WIDTH { 0 } else { line }
    }
}

impl Widget for Ruler<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let width = Self::line_width(view, area.width);
        if width > 0 {
            view.bar.render(Rect { width, ..area }, buf);
        }
        if let Some(timeline) = &view.timeline {
            let x = if width > 0 {
                area.x + width + crate::bar_line::GAP
            } else {
                area.x
            };
            if x < area.right() {
                ui::TimelineBar(timeline).render(
                    Rect {
                        x,
                        width: area.right() - x,
                        ..area
                    },
                    buf,
                );
            }
        }
    }
}

/// La línea del mensaje.
pub struct MessageLine<'a>(pub &'a ViewModel);

impl Widget for MessageLine<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Line::from(self.0.message.clone()).render(area, buf);
    }
}

/// Lo que tiene las teclas ahora (un popup o el panel con el foco), en
/// mayúsculas, para el principio de la línea de las teclas.
pub fn keys_owner(view: &ViewModel) -> String {
    if ui::popup_keys(view).is_some() {
        return String::new();
    }
    match view.focus {
        Panel::Code => "EDITOR".into(),
        Panel::Wave => "TOCAR".into(),
        panel => panel.name().to_uppercase(),
    }
}

/// La línea de las teclas del foco (o la de órdenes, abierta).
pub struct KeysLine<'a>(pub &'a ViewModel);

impl Widget for KeysLine<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        if view.prompt.is_some() {
            ui::prompt_line(view).render(area, buf);
            return;
        }
        let keys = ui::keys_text(view);
        // Si las teclas ya dicen de quién son («TOCAR: ...»), no se repite.
        let labelled = keys.split_once(": ").is_some_and(|(head, _)| {
            !head.is_empty() && head.chars().all(|c| c.is_uppercase() || c == ' ')
        });
        let owner = if labelled {
            String::new()
        } else {
            keys_owner(view)
        };
        let mut spans = Vec::new();
        if !owner.is_empty() {
            spans.push(Span::from(format!("{owner}  ")).fg(accent()).bold());
        }
        spans.push(Span::from(keys).fg(dim()));
        Line::from(spans).render(area, buf);
    }
}

/// La referencia de teclas: las del foco, una por fila.
pub struct Reference<'a>(pub &'a ViewModel);

impl Widget for Reference<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let view = self.0;
        let owner = keys_owner(view);
        let title = if owner.is_empty() {
            " referencia ".to_string()
        } else {
            format!(" referencia · {owner} ")
        };
        let block = Block::bordered()
            .border_style(Style::new().fg(crate::theme::get().border))
            .title(title);
        let inner = block.inner(area);
        block.render(area, buf);
        let lines: Vec<Line> = reference_items(&ui::keys_text(view))
            .into_iter()
            .map(|(keys, what)| {
                Line::from(vec![
                    Span::from(format!("{keys:<14}")).fg(accent()),
                    Span::raw(what),
                ])
            })
            .collect();
        Paragraph::new(lines).render(inner, buf);
    }
}

/// Parte una línea de teclas («Ctrl-S guardar · Esc tocar») en (teclas,
/// qué hacen). La tecla es la primera palabra, o las que llevan `-` o son
/// flechas y signos (`↑↓ elegir`, `Ctrl-S o F5 cargar`).
pub fn reference_items(keys: &str) -> Vec<(String, String)> {
    keys.split(" · ")
        .filter(|item| !item.trim().is_empty())
        .map(|item| {
            let item = item.trim();
            // Lo que va delante de los dos puntos de un título
            // («TRACKER: ...»), fuera.
            let item = match item.split_once(": ") {
                Some((head, rest)) if head.chars().all(|c| c.is_uppercase() || c == ' ') => rest,
                _ => item,
            };
            let words: Vec<&str> = item.split(' ').collect();
            let mut n = 1;
            while n < words.len() && (words[n] == "o" || words[n] == "y") && n + 1 < words.len() {
                n += 2;
            }
            let (keys, what) = words.split_at(n.min(words.len()));
            (keys.join(" "), what.join(" "))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_splits_keys_and_what_they_do() {
        let items = reference_items("Ctrl-S guardar y cargar · Ctrl-L o F5 cargar · Esc tocar");
        assert_eq!(
            items,
            vec![
                ("Ctrl-S".into(), "guardar y cargar".into()),
                ("Ctrl-L o F5".into(), "cargar".into()),
                ("Esc".into(), "tocar".into()),
            ]
        );
        let items = reference_items("TRACKER: ↑↓ elegir · Enter escribir");
        assert_eq!(items[0], ("↑↓".into(), "elegir".into()));
    }
}
