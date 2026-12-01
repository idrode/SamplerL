//! Resaltado de sintaxis del editor: las paletas (`[editor] paleta` y
//! `[colores.sintaxis]`), la caché de lo leído por línea y el pintado sobre
//! el texto ya dibujado, respetando las capas de encima (cursor, selección
//! y búsqueda). Qué es cada trozo lo dice [`script::syntax`].
//!
//! ## Capas
//!
//! De más a menos prioritaria: cursor, selección, resultado de búsqueda,
//! resaltado en vivo del paso que suena, error (linter y carga), línea
//! actual, pareja del delimitador y, debajo de todo, el color de sintaxis.
//! El cursor, la selección y la búsqueda los pinta el widget del editor; el
//! color de sintaxis solo cambia el color del texto (y negrita o cursiva),
//! nunca el fondo, así que las capas de fondo de encima lo conservan. En la
//! selección, el texto conserva su color si se lee sobre su fondo (contraste
//! de 3:1 o más); si no, el de la selección. Ni el cursor ni la búsqueda
//! cambian de color de texto.
//!
//! ## Caché
//!
//! [`Cache::update`] compara las líneas con las que leyó la última vez (lo
//! igual al principio y al final) y solo vuelve a leer desde la primera que
//! cambia hasta que el estado del lector coincide con el que guardaba para
//! la siguiente. Solo se miran y se leen las líneas hasta la última a la
//! vista (más un margen); las de arriba que no se ven, sin sus trozos
//! (solo el estado). Sin editar, no se lee nada.

use std::ops::Range;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use script::syntax::{self, Class, Span, State};

use crate::theme;

/// Clases de token (las de [`script::syntax::Class`]).
pub const CLASSES: usize = Class::ALL.len();

/// Un color de una paleta: el RGB y su equivalente de 16 colores.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paint {
    pub rgb: Option<(u8, u8, u8)>,
    pub ansi: Option<Color>,
}

const fn rgb_ansi(rgb: u32, ansi: Color) -> Paint {
    Paint {
        rgb: Some(((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)),
        ansi: Some(ansi),
    }
}

/// Sin color: el del texto de la terminal (o el `texto` de la paleta).
const PLAIN: Paint = Paint {
    rgb: None,
    ansi: None,
};

/// Una paleta de colores de sintaxis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub name: &'static str,
    pub description: &'static str,
    /// El fondo sobre el que se ha pensado (contra él se mide el contraste).
    pub reference: (u8, u8, u8),
    /// El fondo y el texto que pinta en el editor (`None`: los de la
    /// terminal).
    pub background: Option<(u8, u8, u8)>,
    pub text: Option<(u8, u8, u8)>,
    /// Contraste mínimo de cada color sobre `reference` (test).
    pub min_contrast: f64,
    /// Un color por clase, en el orden de [`Class::ALL`].
    pub colors: [Paint; CLASSES],
}

/// Las paletas incluidas; la primera, por defecto.
pub const PALETTES: [Palette; 3] = [
    Palette {
        name: "oscura",
        description: "la de siempre: los colores de la paleta de 256 que ya usa la interfaz (el celeste del acento en la API, los del resaltado en vivo en la notación), sobre el fondo oscuro de la terminal",
        reference: (0x1c, 0x1c, 0x1c),
        background: None,
        text: None,
        min_contrast: 4.5,
        colors: [
            rgb_ansi(0xd787ff, Color::LightMagenta), // palabra_clave
            rgb_ansi(0xff875f, Color::LightRed),     // constante
            rgb_ansi(0x8a8a8a, Color::DarkGray),     // comentario
            rgb_ansi(0xafd787, Color::Green),        // cadena
            rgb_ansi(0xffd75f, Color::Yellow),       // numero
            rgb_ansi(0xbcbcbc, Color::Gray),         // operador
            rgb_ansi(0xa8a8a8, Color::Gray),         // separador
            rgb_ansi(0xd0d0d0, Color::White),        // delimitador
            rgb_ansi(0x5fd7ff, Color::LightCyan),    // funcion_api
            rgb_ansi(0x87afff, Color::LightBlue),    // funcion
            rgb_ansi(0x5fafaf, Color::Cyan),         // biblioteca
            rgb_ansi(0xffaf87, Color::LightYellow),  // parametro
            rgb_ansi(0xd7d7af, Color::Gray),         // clave
            rgb_ansi(0x87d7af, Color::LightGreen),   // definicion
            PLAIN,                                   // variable
            rgb_ansi(0xff87d7, Color::LightMagenta), // nota
            rgb_ansi(0x949494, Color::DarkGray),     // silencio
            rgb_ansi(0xffaf5f, Color::LightRed),     // acento
            rgb_ansi(0x87d7ff, Color::LightCyan),    // legato
            rgb_ansi(0xd7ff87, Color::LightGreen),   // corte
            rgb_ansi(0xaf87ff, Color::Magenta),      // efecto_paso
            rgb_ansi(0xd7af87, Color::Yellow),       // modificador
            rgb_ansi(0xff5f5f, Color::Red),          // invalido
        ],
    },
    Palette {
        name: "clara",
        description: "colores oscuros sobre un fondo claro que pinta ella misma (#fafafa, texto #262626): se lee igual en una terminal oscura",
        reference: (0xfa, 0xfa, 0xfa),
        background: Some((0xfa, 0xfa, 0xfa)),
        text: Some((0x26, 0x26, 0x26)),
        min_contrast: 4.5,
        colors: [
            rgb_ansi(0x8700af, Color::Magenta),  // palabra_clave
            rgb_ansi(0xaf0000, Color::Red),      // constante
            rgb_ansi(0x6c6c6c, Color::DarkGray), // comentario
            rgb_ansi(0x005f00, Color::Green),    // cadena
            rgb_ansi(0x875f00, Color::Yellow),   // numero
            rgb_ansi(0x444444, Color::Black),    // operador
            rgb_ansi(0x585858, Color::DarkGray), // separador
            rgb_ansi(0x303030, Color::Black),    // delimitador
            rgb_ansi(0x005f87, Color::Blue),     // funcion_api
            rgb_ansi(0x0000af, Color::Blue),     // funcion
            rgb_ansi(0x005f5f, Color::Cyan),     // biblioteca
            rgb_ansi(0xaf005f, Color::Red),      // parametro
            rgb_ansi(0x875f5f, Color::DarkGray), // clave
            rgb_ansi(0x5f0087, Color::Magenta),  // definicion
            PLAIN,                               // variable
            rgb_ansi(0x870087, Color::Magenta),  // nota
            rgb_ansi(0x6c6c6c, Color::DarkGray), // silencio
            rgb_ansi(0xd70000, Color::Red),      // acento
            rgb_ansi(0x005faf, Color::Blue),     // legato
            rgb_ansi(0x5f5f00, Color::Green),    // corte
            rgb_ansi(0x5f00af, Color::Magenta),  // efecto_paso
            rgb_ansi(0x5f5f87, Color::Blue),     // modificador
            rgb_ansi(0xd70000, Color::Red),      // invalido
        ],
    },
    Palette {
        name: "contraste",
        description: "alto contraste: colores vivos sobre negro (que pinta ella misma), todos a 7:1 o más",
        reference: (0, 0, 0),
        background: Some((0, 0, 0)),
        text: Some((0xff, 0xff, 0xff)),
        min_contrast: 7.0,
        colors: [
            rgb_ansi(0xffff00, Color::LightYellow),  // palabra_clave
            rgb_ansi(0xff8700, Color::LightRed),     // constante
            rgb_ansi(0xbcbcbc, Color::Gray),         // comentario
            rgb_ansi(0x00ff00, Color::LightGreen),   // cadena
            rgb_ansi(0x00ffff, Color::LightCyan),    // numero
            rgb_ansi(0xffffff, Color::White),        // operador
            rgb_ansi(0xffffff, Color::White),        // separador
            rgb_ansi(0xffffff, Color::White),        // delimitador
            rgb_ansi(0x5fffff, Color::LightCyan),    // funcion_api
            rgb_ansi(0x87d7ff, Color::LightBlue),    // funcion
            rgb_ansi(0xafafff, Color::LightBlue),    // biblioteca
            rgb_ansi(0xffaf00, Color::Yellow),       // parametro
            rgb_ansi(0xffd7af, Color::White),        // clave
            rgb_ansi(0xd7ffd7, Color::White),        // definicion
            PLAIN,                                   // variable
            rgb_ansi(0xff87ff, Color::LightMagenta), // nota
            rgb_ansi(0xd0d0d0, Color::Gray),         // silencio
            rgb_ansi(0xff5f5f, Color::LightRed),     // acento
            rgb_ansi(0x87ffff, Color::LightCyan),    // legato
            rgb_ansi(0xffff87, Color::LightYellow),  // corte
            rgb_ansi(0xd7afff, Color::LightMagenta), // efecto_paso
            rgb_ansi(0xffd787, Color::Yellow),       // modificador
            rgb_ansi(0xff5f5f, Color::LightRed),     // invalido
        ],
    },
];

/// Una paleta por su nombre.
pub fn palette(name: &str) -> Option<&'static Palette> {
    PALETTES.iter().find(|p| p.name == name)
}

/// Cuántos colores tiene la terminal (para los de sintaxis).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    TrueColor,
    Colors256,
    Colors16,
}

impl Depth {
    /// Los nombres de `[editor] sintaxis_colores` (además de `"auto"`).
    pub const NAMES: [(&str, Depth); 3] = [
        ("truecolor", Depth::TrueColor),
        ("256", Depth::Colors256),
        ("16", Depth::Colors16),
    ];

    /// La de la terminal: truecolor si `COLORTERM` lo dice; 16 colores con
    /// `TERM` de consola (`linux`, `vt100`...); si no, 256 (como el resto de
    /// la interfaz).
    pub fn detect(truecolor: bool, term: Option<&str>) -> Depth {
        if truecolor {
            return Depth::TrueColor;
        }
        match term {
            Some(t) if t.contains("256") => Depth::Colors256,
            Some(t)
                if matches!(t, "linux" | "ansi" | "cons25" | "dumb")
                    || t.starts_with("vt")
                    || t.ends_with("-16color")
                    || t.ends_with("-color") && !t.contains("256") =>
            {
                Depth::Colors16
            }
            _ => Depth::Colors256,
        }
    }
}

/// Lo que se pide en la configuración.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxConfig {
    /// `[editor] sintaxis`.
    pub on: bool,
    /// `[editor] paleta`.
    pub palette: &'static Palette,
    /// `[editor] sintaxis_colores` (`None`: según la terminal).
    pub depth: Option<Depth>,
    /// `[editor] sintaxis_negrita` y `sintaxis_cursiva`.
    pub bold: bool,
    pub italic: bool,
    /// `[colores.sintaxis]`: colores sueltos por clase, y el fondo y el
    /// texto (tal cual se escribieron, sin degradar).
    pub overrides: Vec<(Class, Color)>,
    pub background: Option<Color>,
    pub text: Option<Color>,
}

impl Default for SyntaxConfig {
    fn default() -> Self {
        SyntaxConfig {
            on: true,
            palette: &PALETTES[0],
            depth: None,
            bold: true,
            italic: true,
            overrides: Vec::new(),
            background: None,
            text: None,
        }
    }
}

/// Las claves de `[colores.sintaxis]` que no son clases.
pub const EXTRA_KEYS: [(&str, &str); 2] = [
    (
        "fondo",
        "fondo del editor (sin ponerlo, el de la paleta: el de la terminal en `oscura`)",
    ),
    (
        "texto",
        "color del texto sin clase (variables, espacios), sin ponerlo el de la paleta",
    ),
];

/// Los estilos ya resueltos para la terminal: lo que lee el dibujo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyntaxTheme {
    pub on: bool,
    pub styles: [Style; CLASSES],
    /// Estilo de base del editor (fondo y texto de la paleta).
    pub base: Style,
}

impl Default for SyntaxTheme {
    fn default() -> Self {
        SyntaxTheme::build(&SyntaxConfig::default(), Depth::Colors256)
    }
}

impl SyntaxTheme {
    /// Sin colores de sintaxis.
    pub fn off() -> SyntaxTheme {
        SyntaxTheme {
            on: false,
            styles: [Style::new(); CLASSES],
            base: Style::new(),
        }
    }

    /// Resuelve la configuración para una terminal de `depth` colores.
    pub fn build(config: &SyntaxConfig, depth: Depth) -> SyntaxTheme {
        if !config.on {
            return SyntaxTheme::off();
        }
        let palette = config.palette;
        let rgb = |rgb: Option<(u8, u8, u8)>| rgb.map(|(r, g, b)| Color::Rgb(r, g, b));
        let resolve = |color: Color, ansi: Option<Color>| match depth {
            Depth::TrueColor => color,
            Depth::Colors256 => theme::downgrade(color),
            Depth::Colors16 => ansi.unwrap_or_else(|| theme::downgrade16(color)),
        };
        let mut styles = [Style::new(); CLASSES];
        for (i, class) in Class::ALL.iter().enumerate() {
            let p = palette.colors[i];
            let over = config.overrides.iter().rev().find(|(c, _)| c == class);
            let color = match over {
                Some((_, c)) => Some(resolve(*c, None)),
                None => rgb(p.rgb).map(|c| resolve(c, p.ansi)),
            };
            let mut style = Style::new();
            if let Some(color) = color {
                style = style.fg(color);
            }
            match class {
                Class::Keyword if config.bold => style = style.add_modifier(Modifier::BOLD),
                Class::Comment if config.italic => style = style.add_modifier(Modifier::ITALIC),
                Class::Invalid => style = style.add_modifier(Modifier::UNDERLINED),
                _ => {}
            }
            // En 16 colores, la API en negrita: se distingue de las demás
            // funciones aunque el color se parezca.
            if depth == Depth::Colors16 && *class == Class::Api && config.bold {
                style = style.add_modifier(Modifier::BOLD);
            }
            styles[i] = style;
        }
        let background = config
            .background
            .or_else(|| rgb(palette.background))
            .map(|c| resolve(c, None));
        let text = config
            .text
            .or_else(|| rgb(palette.text))
            .map(|c| resolve(c, None));
        let mut base = Style::new();
        if let Some(bg) = background {
            base = base.bg(bg);
        }
        if let Some(fg) = text {
            base = base.fg(fg);
        }
        SyntaxTheme {
            on: true,
            styles,
            base,
        }
    }

    pub fn style(&self, class: Class) -> Style {
        self.styles[class.index()]
    }
}

// ---------------------------------------------------------------------
// Caché

/// Lo leído de una línea.
#[derive(Debug, Clone)]
struct Entry {
    text: String,
    /// Leída con este estado (si `valid`).
    start: State,
    end: State,
    valid: bool,
    /// Sus trozos, si se pidieron.
    spans: Option<Vec<Span>>,
}

impl Entry {
    fn new(text: &str) -> Entry {
        Entry {
            text: text.to_string(),
            start: State::default(),
            end: State::default(),
            valid: false,
            spans: None,
        }
    }
}

/// Lo leído de cada línea del editor, para no volver a leerlo.
#[derive(Debug, Default)]
pub struct Cache {
    lines: Vec<Entry>,
    /// Líneas leídas en total (para medir y para los tests).
    pub lexed: u64,
    /// Si un pánico apagó el resaltado (con su mensaje).
    pub broken: Option<String>,
}

impl Cache {
    /// Pone la caché al día con `lines` y lee los trozos de las de `want`
    /// (y el estado de las de antes). Devuelve cuántas líneas se leyeron.
    pub fn update(&mut self, lines: &[String], want: Range<usize>) -> usize {
        let end = want.end.min(lines.len());
        // Lo de debajo de la vista puede haber cambiado sin que importe
        // ahora: si hasta `end` todo es igual, no se mira más (se
        // alineará cuando se vea).
        let same_above = end <= self.lines.len()
            && self.lines[..end]
                .iter()
                .zip(&lines[..end])
                .all(|(e, l)| e.text == *l);
        if !same_above {
            self.align(lines);
        }
        let mut state = State::default();
        let mut lexed = 0;
        for (row, entry) in self.lines.iter_mut().enumerate().take(end) {
            let need_spans = row >= want.start;
            if entry.valid && entry.start == state && (!need_spans || entry.spans.is_some()) {
                state = entry.end;
                continue;
            }
            entry.start = state;
            if need_spans {
                let mut out = Vec::new();
                entry.end = syntax::line(&entry.text, state, Some(&mut out));
                entry.spans = Some(out);
            } else {
                entry.end = syntax::line(&entry.text, state, None);
                entry.spans = None;
            }
            entry.valid = true;
            state = entry.end;
            lexed += 1;
        }
        self.lexed += lexed as u64;
        lexed
    }

    /// Cambia las entradas de las líneas que cambiaron (lo que no es igual
    /// al principio ni al final) por otras sin leer.
    fn align(&mut self, lines: &[String]) {
        let (old, new) = (self.lines.len(), lines.len());
        let prefix = self
            .lines
            .iter()
            .zip(lines)
            .take_while(|(e, l)| e.text == **l)
            .count();
        if prefix == old && prefix == new {
            return;
        }
        let max_suffix = old.min(new) - prefix;
        let suffix = self.lines[prefix..]
            .iter()
            .rev()
            .zip(lines[prefix..].iter().rev())
            .take(max_suffix)
            .take_while(|(e, l)| e.text == **l)
            .count();
        let fresh = lines[prefix..new - suffix].iter().map(|l| Entry::new(l));
        self.lines.splice(prefix..old - suffix, fresh);
    }

    /// Los trozos de una línea, si se leyeron.
    pub fn spans(&self, row: usize) -> Option<&[Span]> {
        self.lines.get(row)?.spans.as_deref()
    }
}

// ---------------------------------------------------------------------
// Columnas

/// Dónde empieza en la pantalla (en columnas desde el principio del texto)
/// y cuánto ocupa cada carácter de una línea, como lo dibuja el widget del
/// editor: el ancho de `unicode-width` y los tabuladores hasta el siguiente
/// múltiplo de `tab`. Se para en cuanto pasa de `upto` columnas.
pub fn columns(line: &str, tab: u8, upto: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    columns_into(line, tab, upto, &mut out);
    out
}

/// Como [`columns`], en `out` (que se vacía antes).
pub fn columns_into(line: &str, tab: u8, upto: usize, out: &mut Vec<(usize, usize)>) {
    use unicode_width::UnicodeWidthChar;
    out.clear();
    let mut x = 0usize;
    for c in line.chars() {
        if x > upto {
            break;
        }
        let w = if c == '\t' {
            if tab == 0 {
                0
            } else {
                tab as usize - x % tab as usize
            }
        } else {
            c.width().unwrap_or(0)
        };
        out.push((x, w));
        x += w;
    }
}

/// Cómo está a la vista el texto del editor.
#[derive(Debug, Clone, Copy)]
pub struct TextView {
    /// Dónde se dibujó el texto (con los números de línea).
    pub area: Rect,
    /// Primera línea y primera columna (de pantalla) a la vista.
    pub top: usize,
    pub left: usize,
    /// Ancho de los números de línea.
    pub numbers: u16,
    pub tab: u8,
}

impl TextView {
    /// Las celdas (x, ancho) de unas columnas en caracteres de una fila, ya
    /// recortadas a lo que se ve; `None` si no se ve nada.
    pub fn cells(&self, lines: &[String], row: usize, cols: &Range<usize>) -> Option<Rect> {
        let y = row
            .checked_sub(self.top)
            .filter(|r| *r < self.area.height as usize)?;
        let upto = self.left + self.area.width as usize;
        let line = lines.get(row).map_or("", String::as_str);
        let map = columns(line, self.tab, upto);
        // Más allá del final de la línea (el cursor al final, una marca
        // que se sale): una columna por carácter.
        let end_x = map.last().map_or(0, |(x, w)| x + w);
        let at = |c: usize| match map.get(c) {
            Some((x, _)) => *x,
            None => end_x + (c - map.len()),
        };
        // En columnas de pantalla desde el borde (los números de línea
        // también se desplazan con `left`).
        let numbers = self.numbers as usize;
        let clip = |d: usize| d.clamp(self.left, upto) - self.left;
        let from = clip(numbers + at(cols.start));
        let to = clip(numbers + at(cols.end.max(cols.start)));
        (to > from).then(|| {
            Rect::new(
                self.area.x + from as u16,
                self.area.y + y as u16,
                (to - from) as u16,
                1,
            )
        })
    }
}

// ---------------------------------------------------------------------
// Capas de encima

/// Lo que va encima del color de sintaxis y lo tapa: el cursor (el widget
/// lo pinta invertido), la selección y los resultados de la búsqueda.
#[derive(Debug, Clone, Default)]
pub struct Above {
    pub selection: Option<((usize, usize), (usize, usize))>,
    /// El fondo de la selección (para ver si el color de sintaxis se lee).
    pub selection_bg: Option<Color>,
    /// Por fila, las columnas de los resultados de la búsqueda a la vista.
    pub search: Vec<(usize, Range<usize>)>,
}

/// Qué capa de encima tiene una celda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Top {
    Selection,
    Search,
}

impl Above {
    /// Si no hay nada encima en ningún sitio.
    pub fn is_empty(&self) -> bool {
        self.selection.is_none() && self.search.is_empty()
    }

    pub fn at(&self, row: usize, col: usize) -> Option<Top> {
        if self
            .search
            .iter()
            .any(|(r, cols)| *r == row && cols.contains(&col))
        {
            return Some(Top::Search);
        }
        let ((r0, c0), (r1, c1)) = self.selection?;
        let inside = (row, col) >= (r0, c0) && (row, col) < (r1, c1);
        inside.then_some(Top::Selection)
    }

    /// Los resultados de la búsqueda en las filas a la vista.
    pub fn find(&mut self, lines: &[String], rows: Range<usize>, pattern: &regex::Regex) {
        for row in rows {
            let Some(line) = lines.get(row) else {
                break;
            };
            for m in pattern.find_iter(line) {
                if m.start() == m.end() {
                    continue;
                }
                let start = line[..m.start()].chars().count();
                let len = m.as_str().chars().count();
                self.search.push((row, start..start + len));
            }
        }
    }
}

/// Pinta `style` sobre las celdas de las columnas `cols` de la fila `row`
/// salvo las que tapa una capa de encima (y el cursor).
pub fn set_style_below(
    buf: &mut Buffer,
    view: &TextView,
    lines: &[String],
    above: &Above,
    row: usize,
    cols: Range<usize>,
    style: Style,
) {
    for col in cols {
        if above.at(row, col).is_some() {
            continue;
        }
        let Some(area) = view.cells(lines, row, &(col..col + 1)) else {
            continue;
        };
        for x in area.x..area.right() {
            if let Some(cell) = buf.cell_mut((x, area.y))
                && !cell.modifier.contains(Modifier::REVERSED)
            {
                cell.set_style(style);
            }
        }
    }
}

/// Pinta los colores de sintaxis de las líneas a la vista.
pub fn paint(
    buf: &mut Buffer,
    view: &TextView,
    lines: &[String],
    cache: &Cache,
    above: &Above,
    theme: &SyntaxTheme,
) {
    let rows = view.top..(view.top + view.area.height as usize).min(lines.len());
    let upto = view.left + view.area.width as usize;
    let nothing_above = above.is_empty();
    let mut map = Vec::new();
    for row in rows {
        let Some(spans) = cache.spans(row) else {
            continue;
        };
        let y = view.area.y + (row - view.top) as u16;
        columns_into(&lines[row], view.tab, upto, &mut map);
        for span in spans {
            let style = theme.style(span.class);
            if style == Style::new() {
                continue;
            }
            for col in span.cols.clone() {
                let Some(&(dx, w)) = map.get(col) else {
                    break;
                };
                let top = if nothing_above {
                    None
                } else {
                    above.at(row, col)
                };
                if top == Some(Top::Search) {
                    continue;
                }
                let mut style = style;
                if top == Some(Top::Selection) {
                    let readable = match (style.fg, above.selection_bg) {
                        (Some(fg), Some(bg)) => theme::contrast(fg, bg).is_some_and(|c| c >= 3.0),
                        _ => true,
                    };
                    if !readable {
                        style.fg = None;
                    }
                }
                for k in 0..w.max(1) {
                    let Some(x) = (view.numbers as usize + dx + k).checked_sub(view.left) else {
                        continue;
                    };
                    if x >= view.area.width as usize {
                        break;
                    }
                    if let Some(cell) = buf.cell_mut((view.area.x + x as u16, y)) {
                        // El cursor (invertido) se queda como lo pinta el widget.
                        if cell.modifier.contains(Modifier::REVERSED) {
                            continue;
                        }
                        cell.set_style(style);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

/// La tabla de clases y colores de cada paleta para `docs/GUIA.md`.
#[cfg(test)]
pub fn guide_table() -> String {
    let mut out = String::from("| Clase | Qué es |");
    for p in &PALETTES {
        out.push_str(&format!(" `{}` |", p.name));
    }
    out.push_str(" 16 colores (`oscura`) |\n| --- | --- |");
    for _ in &PALETTES {
        out.push_str(" --- |");
    }
    out.push_str(" --- |\n");
    let style = |class: Class| match class {
        Class::Keyword => " (negrita)",
        Class::Comment => " (cursiva)",
        Class::Invalid => " (subrayado)",
        _ => "",
    };
    for (i, class) in Class::ALL.iter().enumerate() {
        out.push_str(&format!("| `{}` | {} |", class.key(), class.description()));
        for p in &PALETTES {
            match p.colors[i].rgb {
                Some((r, g, b)) => {
                    out.push_str(&format!(" `#{r:02x}{g:02x}{b:02x}`{} |", style(*class)))
                }
                None => out.push_str(" el del texto |"),
            }
        }
        match PALETTES[0].colors[i].ansi {
            Some(c) => out.push_str(&format!(" {} |", format!("{c:?}").to_lowercase())),
            None => out.push_str(" el del texto |"),
        }
        out.push('\n');
    }
    for p in &PALETTES {
        let fondo = p
            .background
            .map_or("el de la terminal".to_string(), |(r, g, b)| {
                format!("`#{r:02x}{g:02x}{b:02x}`")
            });
        out.push_str(&format!("\nFondo de `{}`: {fondo}.", p.name));
    }
    out.push('\n');
    out
}
