//! Colores de la interfaz: un tema (los de siempre por defecto, o los de
//! `[colores]` del archivo de configuración). Los widgets leen el tema del
//! hilo que dibuja; `main` lo pone al arrancar.
//!
//! Sin truecolor (`COLORTERM` no dice `truecolor` ni `24bit`), los colores
//! `#rrggbb` se cambian por el más cercano de la paleta de 256 colores: se
//! ven parecidos en cualquier terminal.

use std::cell::Cell;
use std::str::FromStr;

use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Bordes, la pista elegida, la paleta...
    pub accent: Color,
    /// Texto secundario.
    pub dim: Color,
    pub error: Color,
    /// Fondo de la línea con error.
    pub error_line: Color,
    /// Paso con error en `steps("...")`.
    pub diagnostic: Color,
    pub warning: Color,
    /// Forma de onda y marcas de los cortes.
    pub wave: Color,
    pub slice: Color,
    /// Fondo del paso que suena en el tracker.
    pub playing: Color,
    /// Medidores de nivel.
    pub meter: Color,
    /// Resaltado en vivo del código al sonar: un color por pista (en el
    /// orden del script, y vuelta a empezar) y su versión apagada, para
    /// las pistas que no están seleccionadas.
    pub highlight: [Color; HIGHLIGHT_COLORS],
    pub highlight_dim: [Color; HIGHLIGHT_COLORS],
    /// Cómo se marca lo que suena (`[resaltado] estilo`).
    pub highlight_mode: HighlightMode,
    /// Vista de ocupación: fondo de los pasos donde no suena nada y de los
    /// huecos que se sugiere rellenar.
    pub gap: Color,
    pub suggestion: Color,
    /// Piano roll: fondo de las filas de la tónica y de la escala de
    /// `key()`, notas fuera de la escala, variaciones de `every`/`chance`,
    /// lo generado y la selección.
    pub roll_tonic: Color,
    pub roll_scale: Color,
    pub roll_outside: Color,
    pub roll_variation: Color,
    pub roll_generated: Color,
    pub roll_selection: Color,
    /// Bordes de los paneles sin el foco, el del panel con el foco y la
    /// cabecera de arriba (transporte, menús).
    pub border: Color,
    pub border_focus: Color,
    pub header: Color,
    /// La línea del compás bajo la cabecera: lo lleno y lo vacío (`None`:
    /// el acento y el tenue, también si se cambian).
    pub ruler: Option<Color>,
    pub ruler_empty: Option<Color>,
    /// Colores de sintaxis del editor (`[editor] paleta` y
    /// `[colores.sintaxis]`), ya resueltos para la terminal.
    pub syntax: crate::syntax::SyntaxTheme,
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

/// Los de siempre: rosa, celeste, amarillo, verde, lila, naranja, azul y
/// rojo de la paleta de 256 (se ven en cualquier terminal).
const HIGHLIGHT: [Color; HIGHLIGHT_COLORS] = [
    Color::Indexed(205),
    Color::Indexed(81),
    Color::Indexed(221),
    Color::Indexed(120),
    Color::Indexed(141),
    Color::Indexed(209),
    Color::Indexed(75),
    Color::Indexed(167),
];

impl Default for Theme {
    fn default() -> Self {
        Theme {
            accent: Color::Cyan,
            dim: Color::DarkGray,
            error: Color::Red,
            error_line: Color::Indexed(52),
            diagnostic: Color::LightRed,
            warning: Color::Yellow,
            wave: Color::Gray,
            slice: Color::Yellow,
            playing: Color::Blue,
            meter: Color::Green,
            highlight: HIGHLIGHT,
            highlight_dim: HIGHLIGHT.map(|c| dimmed(c, false)),
            highlight_mode: HighlightMode::Background,
            gap: Color::Indexed(88),
            suggestion: Color::Indexed(28),
            roll_tonic: Color::Indexed(238),
            roll_scale: Color::Indexed(235),
            roll_outside: Color::Indexed(203),
            roll_variation: Color::Indexed(180),
            roll_generated: Color::Indexed(245),
            roll_selection: Color::Indexed(24),
            border: Color::Indexed(240),
            border_focus: Color::Cyan,
            header: Color::Indexed(236),
            ruler: None,
            ruler_empty: None,
            syntax: crate::syntax::SyntaxTheme::default(),
        }
    }
}

/// Nombres de los colores del tema en `[colores]`, con su campo.
pub const NAMES: &[&str] = &[
    "acento",
    "tenue",
    "error",
    "linea_error",
    "aviso_pasos",
    "aviso",
    "onda",
    "cortes",
    "sonando",
    "nivel",
    "hueco",
    "sugerencia",
    "roll_tonica",
    "roll_escala",
    "roll_fuera",
    "roll_variacion",
    "roll_generado",
    "roll_seleccion",
    "borde",
    "borde_foco",
    "cabecera",
    "regla",
    "regla_vacia",
];

/// Qué pinta cada color de [`NAMES`] (para la guía).
#[cfg(test)]
pub const DESCRIPTIONS: &[&str] = &[
    "bordes, la pista elegida, la paleta",
    "texto secundario",
    "errores",
    "fondo de la línea con error",
    "paso con error en `steps(\"...\")`",
    "avisos (limitador, cambios fuera del editor)",
    "forma de onda",
    "marcas de los cortes",
    "fondo del paso que suena en el tracker",
    "medidores de nivel",
    "fondo de los pasos donde no suena nada en la vista de ocupación",
    "fondo de los huecos que se sugiere rellenar en la vista de ocupación",
    "piano roll: fondo de las filas de la tónica (o de los do, sin `key()`)",
    "piano roll: fondo de las filas de las notas de la escala de `key()`",
    "piano roll: notas fuera de la escala de `key()`",
    "piano roll: variaciones de `every`, `chance` y `fill` (en cursiva)",
    "piano roll: lo generado (`euclid`, `rotate`, `mutate`, `shuffle`...), que no se edita",
    "piano roll: fondo de la selección",
    "bordes de los paneles sin el foco",
    "borde y título del panel con el foco",
    "fondo de la cabecera y de la barra de menús",
    "lo lleno de la línea del compás bajo la cabecera (sin ponerlo, el de `acento`; grabando, el de `error`)",
    "lo vacío de la línea del compás (sin ponerlo, el de `tenue`)",
];

impl Theme {
    pub fn set(&mut self, name: &str, color: Color) -> bool {
        match name {
            "regla" => {
                self.ruler = Some(color);
                return true;
            }
            "regla_vacia" => {
                self.ruler_empty = Some(color);
                return true;
            }
            _ => {}
        }
        let slot = match name {
            "acento" => &mut self.accent,
            "tenue" => &mut self.dim,
            "error" => &mut self.error,
            "linea_error" => &mut self.error_line,
            "aviso_pasos" => &mut self.diagnostic,
            "aviso" => &mut self.warning,
            "onda" => &mut self.wave,
            "cortes" => &mut self.slice,
            "sonando" => &mut self.playing,
            "nivel" => &mut self.meter,
            "hueco" => &mut self.gap,
            "sugerencia" => &mut self.suggestion,
            "roll_tonica" => &mut self.roll_tonic,
            "roll_escala" => &mut self.roll_scale,
            "roll_fuera" => &mut self.roll_outside,
            "roll_variacion" => &mut self.roll_variation,
            "roll_generado" => &mut self.roll_generated,
            "roll_seleccion" => &mut self.roll_selection,
            "borde" => &mut self.border,
            "borde_foco" => &mut self.border_focus,
            "cabecera" => &mut self.header,
            _ => return false,
        };
        *slot = color;
        true
    }
}

thread_local! {
    static THEME: Cell<Theme> = Cell::new(Theme::default());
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

impl Theme {
    /// Los colores del resaltado (uno o más; si son menos que las pistas,
    /// se repiten) y sus versiones apagadas.
    pub fn set_highlight(&mut self, colors: &[Color], truecolor: bool) {
        if colors.is_empty() {
            return;
        }
        for i in 0..HIGHLIGHT_COLORS {
            self.highlight[i] = colors[i % colors.len()];
            self.highlight_dim[i] = dimmed(self.highlight[i], truecolor);
        }
    }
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
mod tests {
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
