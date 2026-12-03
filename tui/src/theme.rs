//! Colores de la interfaz: un tema (los de siempre por defecto, o los de
//! `[colores]` del archivo de configuración). Los widgets leen el tema del
//! hilo que dibuja; `main` lo pone al arrancar.
//!
//! Sin truecolor (`COLORTERM` no dice `truecolor` ni `24bit`), los colores
//! `#rrggbb` se cambian por el más cercano de la paleta de 256 colores: se
//! ven parecidos en cualquier terminal.

use std::cell::{Cell, RefCell};
use std::ops::{Deref, DerefMut};
use std::str::FromStr;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

use crate::syntax::{Depth, SyntaxConfig, SyntaxTheme};

pub mod darkvoid;
pub mod roles;
pub mod themes;

pub use roles::{Colors, Role};

/// El tema ya resuelto para la terminal: un color por rol (los campos de
/// [`Colors`], a los que se llega directamente: `theme.accent`), los de las
/// pistas y la sintaxis del editor. Es lo que lee el dibujo, sin búsquedas
/// ni conversiones por celda; se rehace solo al arrancar y al cambiar de
/// tema ([`Settings::build`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// El nombre del tema (`[tema] nombre`).
    pub name: &'static str,
    pub colors: Colors,
    /// Resaltado en vivo del código al sonar: un color por pista (en el
    /// orden del script, y vuelta a empezar) y su versión apagada, para
    /// las pistas que no están seleccionadas.
    pub highlight: [Color; HIGHLIGHT_COLORS],
    pub highlight_dim: [Color; HIGHLIGHT_COLORS],
    /// Cómo se marca lo que suena (`[resaltado] estilo`).
    pub highlight_mode: HighlightMode,
    /// Si se pinta el fondo del tema en toda la pantalla (`[tema] fondo =
    /// "tema"` con un tema que tiene fondo, y sin `NO_COLOR`).
    pub fill: bool,
    /// El tema es claro.
    pub light: bool,
    /// `[tema] realce`.
    pub glow: bool,
    /// `[tema] negrita`, `cursiva` y `subrayado`.
    pub attrs: Attrs,
    /// Colores de sintaxis del editor (`[editor] paleta` y
    /// `[colores.sintaxis]`), ya resueltos para la terminal.
    pub syntax: SyntaxTheme,
}

impl Deref for Theme {
    type Target = Colors;
    fn deref(&self) -> &Colors {
        &self.colors
    }
}

impl DerefMut for Theme {
    fn deref_mut(&mut self) -> &mut Colors {
        &mut self.colors
    }
}

/// Los atributos que se pueden apagar (`[tema] negrita`, `cursiva` y
/// `subrayado`): apagados, se quitan de todo lo dibujado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attrs {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Default for Attrs {
    fn default() -> Self {
        Attrs {
            bold: true,
            italic: true,
            underline: true,
        }
    }
}

impl Attrs {
    /// Los modificadores que hay que quitar.
    pub fn off(self) -> Modifier {
        let mut m = Modifier::empty();
        if !self.bold {
            m |= Modifier::BOLD;
        }
        if !self.italic {
            m |= Modifier::ITALIC;
        }
        if !self.underline {
            m |= Modifier::UNDERLINED;
        }
        m
    }
}

/// Dónde se pinta el fondo (`[tema] fondo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Background {
    /// El del tema, en toda la pantalla (`"tema"`).
    #[default]
    Theme,
    /// El de la terminal, con su transparencia (`"terminal"`).
    Terminal,
}

impl Background {
    pub const NAMES: [(&str, Background); 2] = [
        ("tema", Background::Theme),
        ("terminal", Background::Terminal),
    ];
}

/// Cómo se marca en el código lo que suena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HighlightMode {
    /// El fondo del color de la pista (`"fondo"`).
    #[default]
    Background,
    /// El texto subrayado en el color de la pista (`"subrayado"`).
    Underline,
    /// Los colores invertidos: el texto en el color de la pista hace de
    /// fondo (`"invertido"`).
    Reversed,
}

impl HighlightMode {
    /// Los nombres de `[resaltado] estilo`.
    pub const NAMES: [(&str, HighlightMode); 3] = [
        ("fondo", HighlightMode::Background),
        ("subrayado", HighlightMode::Underline),
        ("invertido", HighlightMode::Reversed),
    ];
}

/// Colores del resaltado en vivo (uno por pista del motor).
pub const HIGHLIGHT_COLORS: usize = engine::MAX_TRACKS;

/// Todo lo que decide el tema, como se pidió (sin resolver): `[tema]`,
/// `[colores]`, `[colores.sintaxis]`, `[editor] paleta`, `[resaltado]` y la
/// terminal. Con esto se rehace el tema al cambiarlo en vivo (también en
/// las ventanas aparte, con sus propias sobrescrituras).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// `[tema] nombre`.
    pub name: String,
    /// `[tema] fondo`.
    pub background: Background,
    /// `[tema] realce`.
    pub glow: bool,
    /// `[tema] negrita`, `cursiva` y `subrayado`.
    pub attrs: Attrs,
    /// `[colores]`: los roles fijados por el usuario, tal cual se
    /// escribieron (se pasan a la terminal al resolver).
    pub overrides: Vec<(Role, Color)>,
    /// `[resaltado] colores` (vacío: los del tema).
    pub tracks: Vec<Color>,
    /// `[resaltado] estilo`.
    pub highlight_mode: HighlightMode,
    /// `[editor] paleta`, `sintaxis*`, `fondo` y `[colores.sintaxis]`.
    pub syntax: SyntaxConfig,
    /// Cuántos colores tiene la terminal (la interfaz) y con cuántos se
    /// resuelve la sintaxis (`[editor] sintaxis_colores`).
    pub depth: Depth,
    pub syntax_depth: Depth,
    /// `NO_COLOR`: sin colores de sintaxis ni fondo pintado.
    pub no_color: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            name: themes::DEFAULT.to_string(),
            background: Background::Theme,
            glow: false,
            attrs: Attrs::default(),
            overrides: Vec::new(),
            tracks: Vec::new(),
            highlight_mode: HighlightMode::Background,
            syntax: SyntaxConfig::default(),
            depth: Depth::Colors256,
            syntax_depth: Depth::Colors256,
            no_color: false,
        }
    }
}

impl Settings {
    /// El tema pedido (o el de por defecto, si no existe).
    pub fn spec(&self) -> &'static themes::Spec {
        themes::find(&self.name).unwrap_or(themes::THEMES[0])
    }

    /// Resuelve el tema para la terminal.
    pub fn build(&self) -> Theme {
        let spec = self.spec();
        let colors = themes::resolve(spec, &self.overrides, self.depth);
        let truecolor = self.depth == Depth::TrueColor;
        let wanted: &[Color] = if self.tracks.is_empty() {
            &spec.base.tracks
        } else {
            &self.tracks
        };
        let mut highlight = [Color::Reset; HIGHLIGHT_COLORS];
        let mut highlight_dim = [Color::Reset; HIGHLIGHT_COLORS];
        for i in 0..HIGHLIGHT_COLORS {
            let raw = wanted[i % wanted.len()];
            highlight[i] = themes::at_depth(raw, self.depth, None);
            let dim = dimmed(raw, truecolor);
            highlight_dim[i] = if self.depth == Depth::Colors16 {
                downgrade16(dim)
            } else {
                dim
            };
        }
        let syntax = if self.no_color {
            SyntaxTheme::off()
        } else {
            let mut config = self.syntax.clone();
            config.bold &= self.attrs.bold;
            config.italic &= self.attrs.italic;
            config.underline &= self.attrs.underline;
            config.glow = self.glow;
            if self.background == Background::Terminal && !config.fill_set {
                config.fill = crate::syntax::Fill::Terminal;
            }
            let derived;
            let palette: &crate::syntax::Palette = if config.follow_theme {
                match spec.syntax {
                    Some(p) => p,
                    None => {
                        derived = derived_palette(spec, &self.overrides);
                        &derived
                    }
                }
            } else {
                config.palette
            };
            SyntaxTheme::build_with(&config, palette, self.syntax_depth)
        };
        Theme {
            name: spec.name,
            colors,
            highlight,
            highlight_dim,
            highlight_mode: self.highlight_mode,
            fill: self.background == Background::Theme
                && !self.no_color
                && colors.bg != Color::Reset,
            light: spec.light,
            glow: self.glow,
            attrs: self.attrs,
            syntax,
        }
    }

    /// El aviso de un tema claro sin su fondo.
    pub fn warning(&self) -> Option<String> {
        let spec = self.spec();
        (spec.light && self.background == Background::Terminal).then(|| {
            format!(
                "[tema] fondo = \"terminal\" con el tema {}: es claro y no se lee en una terminal \
                 oscura; usa fondo = \"tema\"",
                spec.name
            )
        })
    }
}

/// La paleta del editor de un tema que no trae la suya: cada clase, con el
/// color de un rol (la asignación, en «Cómo añadir un tema» de
/// `docs/TEMAS.md`).
pub fn derived_palette(spec: &themes::Spec, user: &[(Role, Color)]) -> crate::syntax::Palette {
    use crate::syntax::{CLASSES, EditorColors, Paint, Palette};
    let (raw, _) = themes::resolve_raw(spec, user);
    let get = |r: Role| raw[r.index()];
    let paint = |r: Role| {
        let c = get(r);
        Paint {
            rgb: rgb(c),
            ansi: Some(downgrade16(c)),
        }
    };
    let plain = Paint {
        rgb: None,
        ansi: None,
    };
    let order: [Option<Role>; CLASSES] = [
        Some(Role::Accent),  // palabra_clave
        Some(Role::Warning), // constante
        Some(Role::Dim),     // comentario
        Some(Role::Good),    // cadena
        Some(Role::Accent2), // numero
        Some(Role::Fg),      // operador
        Some(Role::Dim),     // separador
        Some(Role::Fg),      // delimitador
        Some(Role::Info),    // funcion_api
        Some(Role::Fg),      // funcion
        Some(Role::Info),    // biblioteca
        Some(Role::Accent2), // parametro
        Some(Role::Fg),      // clave
        Some(Role::Accent),  // definicion
        None,                // variable
        Some(Role::Accent2), // nota
        Some(Role::Dim),     // silencio
        Some(Role::Error),   // acento
        Some(Role::Info),    // legato
        Some(Role::Good),    // corte
        Some(Role::Accent),  // efecto_paso
        Some(Role::Warning), // modificador
        Some(Role::Error),   // invalido
    ];
    let colors = order.map(|r| r.map_or(plain, paint));
    let bg = rgb(get(Role::Bg));
    Palette {
        name: spec.name,
        description: spec.description,
        reference: bg.unwrap_or((0x1c, 0x1c, 0x1c)),
        background: bg,
        text: rgb(get(Role::Fg)),
        min_contrast: 4.5,
        exceptions: &[],
        light: spec.light,
        colors,
        styles: &[],
        editor: bg.map(|_| EditorColors {
            line_number: paint(Role::LineNumber),
            line_number_current: paint(Role::Accent),
            current_line: paint(Role::CurrentLine),
            cursor: paint(Role::Cursor),
            cursor_text: paint(Role::Bg),
            selection: paint(Role::Selection),
            search: paint(Role::Search),
            search_text: paint(Role::OnAccent),
            error: paint(Role::Error),
            warning: paint(Role::Warning),
            hint: paint(Role::Info),
        }),
    }
}

impl Default for Theme {
    /// `sampler`, el aspecto de siempre (el de los tests).
    fn default() -> Self {
        Settings {
            name: themes::SAMPLER.name.to_string(),
            ..Settings::default()
        }
        .build()
    }
}

/// Las claves de `[colores]` (los roles) y las demás.
pub fn names() -> Vec<&'static str> {
    Role::ALL.iter().map(|r| r.key()).collect()
}

impl Theme {
    /// El estilo de base de la pantalla: el fondo y el texto del tema (si
    /// se pinta el fondo).
    pub fn base_style(&self) -> Option<Style> {
        self.fill
            .then(|| Style::new().bg(self.colors.bg).fg(self.colors.fg))
    }
}

/// Pinta el fondo y el texto del tema en `area` (toda la pantalla, al
/// empezar cada cuadro), si se pinta.
pub fn paint_background(buf: &mut Buffer, area: Rect) {
    if let Some(style) = get().base_style() {
        buf.set_style(area, style);
    }
}

/// Al acabar cada cuadro: quita los atributos apagados (`[tema] negrita`,
/// `cursiva`, `subrayado`). Con todos encendidos, nada.
pub fn finish(buf: &mut Buffer) {
    let off = get().attrs.off();
    if off.is_empty() {
        return;
    }
    for cell in buf.content.iter_mut() {
        cell.modifier.remove(off);
    }
}

/// Como [`ratatui::widgets::Clear`], y además el fondo de los paneles del
/// tema (si se pinta).
pub struct Clear;

impl Widget for Clear {
    fn render(self, area: Rect, buf: &mut Buffer) {
        ratatui::widgets::Clear.render(area, buf);
        let theme = get();
        if theme.fill {
            buf.set_style(area, Style::new().bg(theme.bg_panel).fg(theme.fg));
        }
    }
}

/// Como [`Clear`], con el fondo de los menús y las ventanas flotantes.
pub struct ClearPopup;

impl Widget for ClearPopup {
    fn render(self, area: Rect, buf: &mut Buffer) {
        ratatui::widgets::Clear.render(area, buf);
        let theme = get();
        if theme.fill {
            buf.set_style(area, Style::new().bg(theme.bg_popup).fg(theme.fg));
        }
    }
}

thread_local! {
    static THEME: Cell<Theme> = Cell::new(Theme::default());
    /// Lo que se pidió (para rehacer el tema al cambiarlo en vivo).
    static SETTINGS: RefCell<Option<Settings>> = const { RefCell::new(None) };
    /// Cuántas veces ha cambiado el tema (la caché del dibujo en reposo
    /// lo mira: un cambio redibuja todo).
    static GENERATION: Cell<u64> = const { Cell::new(0) };
    /// Dibujar sin Braille ni bloques: solo ASCII (ver [`set_ascii`]).
    static ASCII: Cell<bool> = const { Cell::new(false) };
    /// `[interfaz] bajo_consumo`: sin Braille en el scope ni las ruedas
    /// (ni en la onda, si `onda` no se fija).
    static LOW_POWER: Cell<bool> = const { Cell::new(false) };
    /// `[interfaz] onda`, si se fija (`None`: puntos, o barras con el bajo
    /// consumo).
    static WAVE: Cell<Option<WaveStyle>> = const { Cell::new(None) };
}

/// Cómo se dibuja la onda de los samples (`[interfaz] onda`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveStyle {
    /// Puntos Braille, 2×4 por celda (`"puntos"`).
    Dots,
    /// Barras de bloques, una por columna (`"barras"`).
    Bars,
}

impl WaveStyle {
    /// Los nombres de `[interfaz] onda`.
    pub const NAMES: [(&str, WaveStyle); 2] =
        [("puntos", WaveStyle::Dots), ("barras", WaveStyle::Bars)];
}

/// La onda como se ha pedido (`None`: lo de por defecto).
pub fn set_wave(style: Option<WaveStyle>) {
    WAVE.with(|w| w.set(style));
}

/// Lo pedido en `[interfaz] onda` (o en la sesión).
pub fn wave() -> Option<WaveStyle> {
    WAVE.with(Cell::get)
}

/// Cómo se dibuja la onda de verdad (sin contar el ASCII): lo fijado o,
/// sin fijar, puntos (barras con el bajo consumo).
pub fn wave_style() -> WaveStyle {
    wave().unwrap_or(if LOW_POWER.with(Cell::get) {
        WaveStyle::Bars
    } else {
        WaveStyle::Dots
    })
}

/// Si la onda va en puntos Braille: lo de [`wave_style`] y que haya
/// Unicode (en ASCII, siempre barras de ASCII).
pub fn wave_dots() -> bool {
    !ascii() && wave_style() == WaveStyle::Dots
}

/// El modo de bajo consumo (`[interfaz] bajo_consumo`).
pub fn set_low_power(on: bool) {
    LOW_POWER.with(|a| a.set(on));
}

/// El scope y las ruedas sin Braille: con ASCII o en bajo consumo.
pub fn plain_viz() -> bool {
    ascii() || LOW_POWER.with(Cell::get)
}

/// Las visualizaciones (y lo que tenga alternativa) solo con ASCII, para
/// una terminal que no pinta Braille ni bloques.
pub fn set_ascii(on: bool) {
    ASCII.with(|a| a.set(on));
}

pub fn ascii() -> bool {
    ASCII.with(Cell::get)
}

/// Pone el tema de este hilo (el que dibuja).
pub fn set(theme: Theme) {
    THEME.with(|t| t.set(theme));
    GENERATION.with(|g| g.set(g.get() + 1));
}

/// Pone el tema que piden unos ajustes (y los guarda, para cambiarlo en
/// vivo después).
pub fn install(settings: Settings) {
    let theme = settings.build();
    SETTINGS.with(|s| *s.borrow_mut() = Some(settings));
    set(theme);
}

/// Los ajustes del tema de este hilo (los de por defecto si no se
/// pusieron).
pub fn settings() -> Settings {
    SETTINGS.with(|s| s.borrow().clone()).unwrap_or_default()
}

/// Cambia algo de los ajustes y rehace el tema.
pub fn update(change: impl FnOnce(&mut Settings)) {
    let mut settings = settings();
    change(&mut settings);
    install(settings);
}

/// Cambia al tema `name` (con las mismas sobrescrituras); si no existe, no
/// cambia nada y lo dice.
pub fn switch(name: &str) -> Result<(), String> {
    let Some(spec) = themes::find(name) else {
        return Err(format!(
            "el tema «{name}» no existe (hay: {})",
            themes::names().join(", ")
        ));
    };
    update(|s| s.name = spec.name.to_string());
    Ok(())
}

/// El tema que manda la principal a una ventana aparte (mensaje `tema`):
/// la ventana lo resuelve con sus tablas y sus propias sobrescrituras. Si
/// no lo conoce (un binario más viejo), se queda con el suyo: devuelve el
/// aviso para su línea de estado.
pub fn from_main(name: &str) -> Option<String> {
    match switch(name) {
        Ok(()) => None,
        Err(_) => Some(format!(
            "⚠ tema «{name}» desconocido aquí: sigue {}",
            self::name()
        )),
    }
}

/// Cuántas veces ha cambiado el tema en este hilo.
pub fn generation() -> u64 {
    GENERATION.with(Cell::get)
}

/// El nombre del tema de este hilo.
pub fn name() -> &'static str {
    THEME.with(|t| t.get().name)
}

pub fn get() -> Theme {
    THEME.with(Cell::get)
}

/// Si la terminal anuncia truecolor.
pub fn truecolor() -> bool {
    std::env::var("COLORTERM").is_ok_and(|v| v == "truecolor" || v == "24bit")
}

/// Lee un color: un nombre (`cyan`, `lightred`...), `#rrggbb` o un número
/// de la paleta de 256. Sin `truecolor`, un `#rrggbb` pasa al más cercano
/// de la paleta.
pub fn parse(text: &str, truecolor: bool) -> Option<Color> {
    let color = Color::from_str(text.trim()).ok()?;
    Some(if truecolor { color } else { downgrade(color) })
}

/// Un color más apagado (a menos de la mitad de luz), para el fondo de lo
/// que suena en las pistas que no están seleccionadas. Sin `truecolor`,
/// el más cercano de la paleta de 256.
pub fn dimmed(color: Color, truecolor: bool) -> Color {
    let Some((r, g, b)) = rgb(color) else {
        return color;
    };
    let scale = |v: u8| (v as f32 * 0.45).round() as u8;
    let dim = Color::Rgb(scale(r), scale(g), scale(b));
    if truecolor { dim } else { downgrade(dim) }
}

/// El RGB de un color: los de la paleta de 256 (los 16 básicos con los
/// valores de xterm) y los `#rrggbb`; `None` para el de la terminal.
pub fn rgb(color: Color) -> Option<(u8, u8, u8)> {
    const BASIC: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (205, 0, 0),
        (0, 205, 0),
        (205, 205, 0),
        (0, 0, 238),
        (205, 0, 205),
        (0, 205, 205),
        (229, 229, 229),
        (127, 127, 127),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (92, 92, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let index = match color {
        Color::Rgb(r, g, b) => return Some((r, g, b)),
        Color::Indexed(i) => i,
        Color::Black => 0,
        Color::Red => 1,
        Color::Green => 2,
        Color::Yellow => 3,
        Color::Blue => 4,
        Color::Magenta => 5,
        Color::Cyan => 6,
        Color::Gray => 7,
        Color::DarkGray => 8,
        Color::LightRed => 9,
        Color::LightGreen => 10,
        Color::LightYellow => 11,
        Color::LightBlue => 12,
        Color::LightMagenta => 13,
        Color::LightCyan => 14,
        Color::White => 15,
        Color::Reset => return None,
    };
    Some(match index {
        0..=15 => BASIC[index as usize],
        16..=231 => {
            let i = index - 16;
            (
                LEVELS[(i / 36) as usize],
                LEVELS[(i / 6 % 6) as usize],
                LEVELS[(i % 6) as usize],
            )
        }
        _ => {
            let level = 8 + 10 * (index - 232);
            (level, level, level)
        }
    })
}

/// El de los 16 colores básicos más cercano (por los valores de xterm) a
/// cualquier color; el de la terminal, igual. Para la sintaxis en una
/// terminal de 16 colores.
pub fn downgrade16(color: Color) -> Color {
    const BASIC: [Color; 16] = [
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::Gray,
        Color::DarkGray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightBlue,
        Color::LightMagenta,
        Color::LightCyan,
        Color::White,
    ];
    let Some((r, g, b)) = rgb(color) else {
        return color;
    };
    let distance = |c: &Color| {
        let (x, y, z) = rgb(*c).unwrap_or((0, 0, 0));
        let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
        d(x, r) + d(y, g) + d(z, b)
    };
    BASIC.into_iter().min_by_key(distance).unwrap_or(color)
}

/// La luminancia relativa de un color (WCAG 2), si se sabe su RGB.
pub fn luminance(color: Color) -> Option<f64> {
    let (r, g, b) = rgb(color)?;
    let lin = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    Some(0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b))
}

/// El contraste (WCAG 2, de 1 a 21) entre dos colores, si se saben.
pub fn contrast(a: Color, b: Color) -> Option<f64> {
    let (x, y) = (luminance(a)?, luminance(b)?);
    let (hi, lo) = if x > y { (x, y) } else { (y, x) };
    Some((hi + 0.05) / (lo + 0.05))
}

/// El color de la paleta de 256 más cercano a un RGB (el cubo 6×6×6 o la
/// escala de grises); los demás, igual.
pub fn downgrade(color: Color) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let nearest = |v: u8| {
        (0..6)
            .min_by_key(|&i| (LEVELS[i] as i32 - v as i32).abs())
            .unwrap()
    };
    let (ri, gi, bi) = (nearest(r), nearest(g), nearest(b));
    let cube = (LEVELS[ri], LEVELS[gi], LEVELS[bi]);
    let distance = |(x, y, z): (u8, u8, u8)| {
        let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
        d(x, r) + d(y, g) + d(z, b)
    };
    // Escala de grises: 232..=255, de 8 a 238 en pasos de 10.
    let average = (r as u32 + g as u32 + b as u32) / 3;
    let gray_index = ((average.saturating_sub(8) + 5) / 10).min(23) as u8;
    let gray_level = 8 + 10 * gray_index;
    if distance((gray_level, gray_level, gray_level)) < distance(cube) {
        Color::Indexed(232 + gray_index)
    } else {
        Color::Indexed(16 + 36 * ri as u8 + 6 * gi as u8 + bi as u8)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod basic_tests {
    use super::*;

    #[test]
    fn colors_parse_and_degrade_without_truecolor() {
        assert_eq!(parse("cyan", false), Some(Color::Cyan));
        assert_eq!(parse("45", false), Some(Color::Indexed(45)));
        assert_eq!(parse("#00d7ff", true), Some(Color::Rgb(0, 215, 255)));
        // En 256 colores: el mismo, que está en el cubo (0, 5·, 5) → 45.
        assert_eq!(parse("#00d7ff", false), Some(Color::Indexed(45)));
        // Un gris va a la escala de grises.
        assert_eq!(downgrade(Color::Rgb(128, 128, 128)), Color::Indexed(244));
        assert_eq!(downgrade(Color::Rgb(255, 0, 0)), Color::Indexed(196));
        assert_eq!(parse("rosa chicle", false), None);
    }

    #[test]
    fn dimmed_colors_keep_their_hue_with_less_light() {
        assert_eq!(dimmed(Color::Rgb(200, 100, 0), true), Color::Rgb(90, 45, 0));
        // 205 es (255, 95, 175): apagado, (115, 43, 79) → el 53 del cubo
        // (95, 0, 95).
        assert_eq!(dimmed(Color::Indexed(205), false), Color::Indexed(53));
        assert_eq!(rgb(Color::Indexed(244)), Some((128, 128, 128)));
        assert_eq!(rgb(Color::Cyan), Some((0, 205, 205)));
        assert_eq!(dimmed(Color::Reset, false), Color::Reset);
    }
}
