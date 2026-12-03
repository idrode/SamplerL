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

pub mod catppuccin;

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
    /// Las clases que se quedan por debajo de `min_contrast`, con el
    /// mínimo que sí cumplen (medido y comprobado en un test; ver
    /// «Contraste» en `docs/ESTADO.md`).
    pub exceptions: &'static [(Class, f64)],
    /// Pensada para un fondo claro: sin su fondo no se lee en una terminal
    /// oscura (con `[editor] fondo = "terminal"` se avisa).
    pub light: bool,
    /// Un color por clase, en el orden de [`Class::ALL`].
    pub colors: [Paint; CLASSES],
    /// Los colores del propio editor (números de línea, línea actual,
    /// cursor, selección, búsqueda y marcas del linter); `None`: los de
    /// siempre de la interfaz.
    pub editor: Option<EditorColors>,
    /// Atributos de más por clase (negrita o cursiva, que respetan
    /// `sintaxis_negrita` y `sintaxis_cursiva`): para separar clases del
    /// mismo color en una paleta casi monocroma.
    pub styles: &'static [(Class, Modifier)],
}

/// Los colores del editor que pone una paleta, además de los de sintaxis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorColors {
    /// Números de línea y el de la línea del cursor.
    pub line_number: Paint,
    pub line_number_current: Paint,
    /// Fondo de la línea del cursor (la fila entera).
    pub current_line: Paint,
    /// El cursor: su fondo y el color del carácter de debajo.
    pub cursor: Paint,
    pub cursor_text: Paint,
    /// Fondo de la selección.
    pub selection: Paint,
    /// Resultados de la búsqueda: fondo y texto.
    pub search: Paint,
    pub search_text: Paint,
    /// Marcas y subrayado del linter: error, aviso y pista.
    pub error: Paint,
    pub warning: Paint,
    pub hint: Paint,
}

/// Dónde se pinta el fondo del editor con una paleta que trae el suyo
/// (`[editor] fondo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fill {
    /// El de la paleta, en todo el editor (`"paleta"`).
    #[default]
    Palette,
    /// El de la terminal (`"terminal"`).
    Terminal,
}

impl Fill {
    pub const NAMES: [(&str, Fill); 2] = [("paleta", Fill::Palette), ("terminal", Fill::Terminal)];
}

/// Las paletas incluidas; la primera, la de `[editor] paleta` por defecto
/// cuando no sigue al tema.
pub const PALETTES: [Palette; 6] = [
    Palette {
        name: "oscura",
        description: "la de siempre: los colores de la paleta de 256 que ya usa la interfaz (el celeste del acento en la API, los del resaltado en vivo en la notación), sobre el fondo oscuro de la terminal",
        reference: (0x1c, 0x1c, 0x1c),
        background: None,
        text: None,
        min_contrast: 4.5,
        exceptions: &[],
        light: false,
        editor: None,
        styles: &[],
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
        exceptions: &[],
        light: true,
        editor: None,
        styles: &[],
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
        exceptions: &[],
        light: false,
        editor: None,
        styles: &[],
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
    catppuccin_palette(
        "catppuccin-latte",
        "Catppuccin Latte (clara, de github.com/catppuccin, MIT): los colores oficiales sobre su fondo `base` (#eff1f5), que pinta ella misma",
        &catppuccin::LATTE,
        true,
        LATTE_EXCEPTIONS,
        LATTE_16,
    ),
    catppuccin_palette(
        "catppuccin-frappe",
        "Catppuccin Frappé (oscura, de github.com/catppuccin, MIT): los colores oficiales sobre su fondo `base` (#303446), que pinta ella misma",
        &catppuccin::FRAPPE,
        false,
        FRAPPE_EXCEPTIONS,
        FRAPPE_16,
    ),
    DARKVOID,
];

/// La de darkvoid (<https://github.com/darkvoid-theme/darkvoid.nvim>, MIT,
/// © 2024 aliqyanabid): sus grises y sus pocos acentos sobre su fondo
/// `#1c1c1c`, que pinta ella misma. La asignación, en
/// `docs/TEMAS-ESTADO.md`; las clases del mismo color se separan con
/// negrita y cursiva.
const DARKVOID: Palette = {
    use crate::theme::darkvoid::DARKVOID as D;
    const fn p(rgb: u32, ansi: Color) -> Paint {
        rgb_ansi(rgb, ansi)
    }
    Palette {
        name: "darkvoid",
        description: "darkvoid (oscura, casi monocroma, de github.com/darkvoid-theme/darkvoid.nvim, MIT): sus grises y su verde sobre su fondo #1c1c1c, que pinta ella misma",
        reference: catppuccin::rgb(D.bg),
        background: Some(catppuccin::rgb(D.bg)),
        text: Some(catppuccin::rgb(D.fg)),
        min_contrast: 4.5,
        exceptions: DARKVOID_EXCEPTIONS,
        light: false,
        styles: &[
            (Class::Api, Modifier::BOLD),
            (Class::Definition, Modifier::ITALIC),
            (Class::Accent, Modifier::BOLD),
        ],
        colors: [
            p(D.kw, Color::White),            // palabra_clave
            p(D.bool, Color::Cyan),           // constante
            p(D.comment, Color::DarkGray),    // comentario
            p(D.string, Color::Gray),         // cadena
            p(D.constant, Color::LightCyan),  // numero
            p(D.operator, Color::LightGreen), // operador
            p(D.bracket, Color::White),       // separador
            p(D.bracket, Color::White),       // delimitador
            p(D.func, Color::Gray),           // funcion_api
            p(D.func, Color::White),          // funcion
            p(D.type_, Color::Gray),          // biblioteca
            p(D.type_builtin, Color::Gray),   // parametro
            p(D.identifier, Color::Gray),     // clave
            p(D.func, Color::White),          // definicion
            PLAIN,                            // variable
            p(D.constant, Color::Cyan),       // nota
            p(D.comment, Color::DarkGray),    // silencio
            p(D.operator, Color::LightGreen), // acento
            p(D.operator, Color::LightGreen), // legato
            p(D.bool, Color::Cyan),           // corte
            p(D.preprocessor, Color::Blue),   // efecto_paso
            p(D.operator, Color::LightGreen), // modificador
            p(D.error, Color::LightRed),      // invalido
        ],
        editor: Some(EditorColors {
            line_number: p(D.comment, Color::DarkGray),
            line_number_current: p(D.cursor, Color::LightGreen),
            current_line: p(DARKVOID_CURRENT_LINE, Color::Black),
            cursor: p(D.cursor, Color::LightGreen),
            cursor_text: p(D.bg, Color::Black),
            selection: p(D.visual, Color::DarkGray),
            search: p(D.search_highlight, Color::LightGreen),
            search_text: p(D.pmenu_bg, Color::Black),
            error: p(D.error, Color::LightRed),
            warning: p(D.warning, Color::Yellow),
            hint: p(D.hint, Color::Green),
        }),
    }
};

/// La línea del cursor de darkvoid, que no la define: la mezcla de su
/// fondo y su `visual`, a medias (derivada, no oficial).
pub const DARKVOID_CURRENT_LINE: u32 = 0x262626;

/// Las clases de darkvoid que no llegan a 4,5:1 sobre `#1c1c1c` con su
/// color oficial, con el mínimo que cumplen (en truecolor y en 256): el
/// comentario y el silencio (`comment`, `#585858`, 2,40:1) y el efecto del
/// paso (`preprocessor`, `#6a7a8a`, 3,87:1).
const DARKVOID_EXCEPTIONS: &[(Class, f64)] = &[
    (Class::Comment, 2.3),
    (Class::Rest, 2.3),
    (Class::StepFx, 3.5),
];

/// Clases de Latte que no llegan a `min_contrast` (4,5:1) sobre `base`
/// con su color oficial, y el mínimo que cumplen (medido en truecolor y
/// en 256; ver «Contraste» en `docs/ESTADO.md`). Los colores de acento de
/// Latte son claros: solo mauve, red, text y subtext1 llegan a 4,5:1 (y
/// mauve, degradado a 256, se queda en 3,6).
const LATTE_EXCEPTIONS: &[(Class, f64)] = &[
    (Class::Keyword, 3.6),
    (Class::Constant, 2.6),
    (Class::String, 2.4),
    (Class::Number, 2.6),
    (Class::Operator, 2.2),
    (Class::Separator, 2.2),
    (Class::Bracket, 3.1),
    (Class::Api, 4.3),
    (Class::Builtin, 2.2),
    (Class::Param, 2.8),
    (Class::Key, 2.4),
    (Class::Definition, 3.2),
    (Class::Note, 2.3),
    (Class::Rest, 2.6),
    (Class::Legato, 3.3),
    (Class::Slice, 2.2),
    (Class::StepFx, 2.3),
    (Class::Modifier, 2.4),
];

/// Las de Frappé: solo el silencio (`overlay1`, apagado a propósito, como
/// los números de línea).
const FRAPPE_EXCEPTIONS: &[(Class, f64)] = &[(Class::Rest, 3.5)];

/// Equivalentes de 16 colores de Latte (sobre el blanco): en el orden de
/// [`Class::ALL`]; las clases importantes, distintas entre sí.
const LATTE_16: [Color; CLASSES] = [
    Color::Magenta,  // palabra_clave
    Color::LightRed, // constante
    Color::DarkGray, // comentario
    Color::Green,    // cadena
    Color::LightRed, // numero
    Color::Cyan,     // operador
    Color::Cyan,     // separador
    Color::DarkGray, // delimitador
    Color::Blue,     // funcion_api
    Color::Black,    // funcion
    Color::Magenta,  // biblioteca
    Color::Blue,     // parametro
    Color::Red,      // clave
    Color::Red,      // definicion
    Color::Black,    // variable
    Color::Cyan,     // nota
    Color::DarkGray, // silencio
    Color::Red,      // acento
    Color::Green,    // legato
    Color::Magenta,  // corte
    Color::Blue,     // efecto_paso
    Color::Red,      // modificador
    Color::Red,      // invalido
];

/// Equivalentes de 16 colores de Frappé (sobre el negro).
const FRAPPE_16: [Color; CLASSES] = [
    Color::LightMagenta, // palabra_clave
    Color::LightRed,     // constante
    Color::DarkGray,     // comentario
    Color::LightGreen,   // cadena
    Color::LightRed,     // numero
    Color::LightCyan,    // operador
    Color::LightCyan,    // separador
    Color::Gray,         // delimitador
    Color::LightBlue,    // funcion_api
    Color::White,        // funcion
    Color::Magenta,      // biblioteca
    Color::LightBlue,    // parametro
    Color::LightRed,     // clave
    Color::LightRed,     // definicion
    Color::White,        // variable
    Color::Yellow,       // nota
    Color::DarkGray,     // silencio
    Color::Red,          // acento
    Color::Cyan,         // legato
    Color::LightMagenta, // corte
    Color::Cyan,         // efecto_paso
    Color::LightRed,     // modificador
    Color::LightRed,     // invalido
];

/// Una paleta de Catppuccin: las clases con los colores oficiales del
/// sabor (la asignación, en la tabla de la guía) y los del editor. Los
/// comentarios van en `overlay2`, o en el oficial más cercano que llegue a
/// 4,5:1 si no llega (`subtext1` en Latte); los números de línea, en
/// `overlay1`, o en `overlay2` si no llega a 3:1 (Latte).
const fn catppuccin_palette(
    name: &'static str,
    description: &'static str,
    f: &catppuccin::Flavor,
    light: bool,
    exceptions: &'static [(Class, f64)],
    ansi: [Color; CLASSES],
) -> Palette {
    let (comment, numbers) = if light {
        (f.subtext1, f.overlay2)
    } else {
        (f.overlay2, f.overlay1)
    };
    let (bg_ansi, fg_ansi) = if light {
        (Color::White, Color::Black)
    } else {
        (Color::Black, Color::White)
    };
    Palette {
        name,
        description,
        reference: catppuccin::rgb(f.base),
        background: Some(catppuccin::rgb(f.base)),
        text: Some(catppuccin::rgb(f.text)),
        min_contrast: 4.5,
        exceptions,
        light,
        styles: &[],
        colors: [
            rgb_ansi(f.mauve, ansi[0]),     // palabra_clave
            rgb_ansi(f.peach, ansi[1]),     // constante
            rgb_ansi(comment, ansi[2]),     // comentario
            rgb_ansi(f.green, ansi[3]),     // cadena
            rgb_ansi(f.peach, ansi[4]),     // numero
            rgb_ansi(f.sky, ansi[5]),       // operador
            rgb_ansi(f.sky, ansi[6]),       // separador
            rgb_ansi(f.overlay2, ansi[7]),  // delimitador
            rgb_ansi(f.blue, ansi[8]),      // funcion_api
            rgb_ansi(f.text, ansi[9]),      // funcion
            rgb_ansi(f.pink, ansi[10]),     // biblioteca
            rgb_ansi(f.lavender, ansi[11]), // parametro
            rgb_ansi(f.flamingo, ansi[12]), // clave
            rgb_ansi(f.maroon, ansi[13]),   // definicion
            PLAIN,                          // variable
            rgb_ansi(f.yellow, ansi[15]),   // nota
            rgb_ansi(f.overlay1, ansi[16]), // silencio
            rgb_ansi(f.red, ansi[17]),      // acento
            rgb_ansi(f.teal, ansi[18]),     // legato
            rgb_ansi(f.pink, ansi[19]),     // corte
            rgb_ansi(f.sapphire, ansi[20]), // efecto_paso
            rgb_ansi(f.flamingo, ansi[21]), // modificador
            rgb_ansi(f.red, ansi[22]),      // invalido
        ],
        editor: Some(EditorColors {
            line_number: rgb_ansi(numbers, Color::DarkGray),
            line_number_current: rgb_ansi(
                f.lavender,
                if light { Color::Blue } else { Color::LightBlue },
            ),
            current_line: rgb_ansi(
                f.surface0,
                if light { Color::Gray } else { Color::DarkGray },
            ),
            cursor: rgb_ansi(f.rosewater, fg_ansi),
            cursor_text: rgb_ansi(if light { f.text } else { f.crust }, bg_ansi),
            selection: rgb_ansi(
                f.surface2,
                if light { Color::Gray } else { Color::DarkGray },
            ),
            search: rgb_ansi(f.yellow, Color::Yellow),
            search_text: rgb_ansi(if light { f.text } else { f.crust }, Color::Black),
            error: rgb_ansi(f.red, if light { Color::Red } else { Color::LightRed }),
            warning: rgb_ansi(f.yellow, Color::Yellow),
            hint: rgb_ansi(f.teal, Color::Cyan),
        }),
    }
}

/// Las clases que resalta `[tema] realce` (las de `Function`, `Keyword`,
/// `Identifier` y `Operator` del `glow` de darkvoid).
pub const GLOW: [Class; 6] = [
    Class::Keyword,
    Class::Function,
    Class::Api,
    Class::Definition,
    Class::Variable,
    Class::Operator,
];

/// Un color algo más claro (un cuarto del camino al blanco): el «brillo»
/// de `[tema] realce`.
pub fn glow(color: Color) -> Color {
    crate::theme::themes::mix(Color::Rgb(255, 255, 255), color, 25)
}

/// Una paleta por su nombre.
pub fn palette(name: &str) -> Option<&'static Palette> {
    PALETTES.iter().find(|p| p.name == name)
}

/// Cuántos colores tiene la terminal (para los de sintaxis).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Depth {
    TrueColor,
    #[default]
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
    /// `[editor] paleta`: la del tema (`"tema"`, por defecto) o una con
    /// nombre (`palette`).
    pub follow_theme: bool,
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
    /// `[editor] fondo`, y si se escribió (si no, sigue a `[tema] fondo`).
    pub fill: Fill,
    pub fill_set: bool,
    /// `[tema] subrayado` (lo inválido, subrayado).
    pub underline: bool,
    /// `[tema] realce`: palabras clave, funciones, nombres y operadores en
    /// negrita y algo más claros.
    pub glow: bool,
}

impl SyntaxConfig {
    /// El aviso de una paleta clara sin su fondo (`fondo = "terminal"` sin
    /// un `fondo` propio en `[colores.sintaxis]`): no se lee en una
    /// terminal oscura.
    pub fn warning(&self) -> Option<String> {
        (self.on
            && !self.follow_theme
            && self.palette.light
            && self.fill == Fill::Terminal
            && self.background.is_none())
        .then(|| {
            format!(
                "[editor] fondo = \"terminal\" con la paleta {}: sus colores son para un fondo \
                     claro y no se leen en una terminal oscura; usa fondo = \"paleta\"",
                self.palette.name
            )
        })
    }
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
            fill: Fill::Palette,
            fill_set: false,
            underline: true,
            glow: false,
            follow_theme: true,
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
    /// Los colores del editor de la paleta, ya resueltos (`None`: los de
    /// siempre).
    pub ui: Option<EditorStyles>,
    /// Con cuántos colores se resolvió.
    pub depth: Depth,
}

/// Los colores del editor de una paleta, resueltos para la terminal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorStyles {
    pub line_number: Style,
    pub line_number_current: Style,
    /// La línea del cursor: su fondo o, si no se distingue del fondo del
    /// editor (16 colores), subrayada.
    pub current_line: Style,
    pub cursor: Style,
    pub selection: Style,
    pub search: Style,
    pub error: Color,
    pub warning: Color,
    pub hint: Color,
    /// El fondo de la paleta en RGB (si lo pinta), para el fondo apagado
    /// del resaltado en vivo de las pistas no seleccionadas: el color de la
    /// pista mezclado con este fondo, no oscurecido.
    pub live_bg: Option<(u8, u8, u8)>,
}

/// Cuánto color de la pista lleva el fondo del resaltado en vivo de las
/// pistas no seleccionadas sobre el fondo de una paleta con colores del
/// editor (el resto, el fondo).
pub const LIVE_MIX: f32 = 0.5;

impl SyntaxTheme {
    /// El fondo apagado del resaltado en vivo para el color `full` de una
    /// pista, si la paleta lo decide (ver [`EditorStyles::live_bg`]).
    pub fn live_dim(&self, full: Color) -> Option<Color> {
        let ui = self.ui?;
        let (br, bgc, bb) = ui.live_bg?;
        let (r, g, b) = theme::rgb(full)?;
        let mix = |amount: f32| {
            let m = |c: u8, bg: u8| (c as f32 * amount + bg as f32 * (1.0 - amount)).round() as u8;
            (m(r, br), m(g, bgc), m(b, bb))
        };
        // Lejos de la selección (si se pareciera, más o menos color).
        let selection = ui.selection.bg.and_then(theme::rgb);
        let far = |(r, g, b): (u8, u8, u8)| {
            selection.is_none_or(|(sr, sg, sb)| {
                (r as i32 - sr as i32).abs()
                    + (g as i32 - sg as i32).abs()
                    + (b as i32 - sb as i32).abs()
                    >= 80
            })
        };
        let (r, g, b) = [LIVE_MIX, 0.65, 0.35, 0.8]
            .into_iter()
            .map(mix)
            .find(|c| far(*c))
            .unwrap_or_else(|| mix(LIVE_MIX));
        let color = Color::Rgb(r, g, b);
        Some(match self.depth {
            Depth::TrueColor => color,
            Depth::Colors256 => theme::downgrade(color),
            Depth::Colors16 => theme::downgrade16(color),
        })
    }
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
            ui: None,
            depth: Depth::default(),
        }
    }

    /// Resuelve la configuración para una terminal de `depth` colores, con
    /// la paleta de `config.palette`.
    pub fn build(config: &SyntaxConfig, depth: Depth) -> SyntaxTheme {
        SyntaxTheme::build_with(config, config.palette, depth)
    }

    /// Como [`SyntaxTheme::build`], con otra paleta (la del tema).
    pub fn build_with(config: &SyntaxConfig, palette: &Palette, depth: Depth) -> SyntaxTheme {
        if !config.on {
            return SyntaxTheme::off();
        }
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
            let glows = config.glow && GLOW.contains(class);
            let color = match over {
                Some((_, c)) => Some(resolve(*c, None)),
                None if glows => rgb(p.rgb).map(|c| resolve(glow(c), p.ansi)),
                None => rgb(p.rgb).map(|c| resolve(c, p.ansi)),
            };
            let mut style = Style::new();
            if let Some(color) = color {
                style = style.fg(color);
            }
            match class {
                Class::Keyword if config.bold => style = style.add_modifier(Modifier::BOLD),
                Class::Comment if config.italic => style = style.add_modifier(Modifier::ITALIC),
                Class::Invalid if config.underline => {
                    style = style.add_modifier(Modifier::UNDERLINED)
                }
                _ => {}
            }
            if glows && config.bold {
                style = style.add_modifier(Modifier::BOLD);
            }
            for (_, extra) in palette.styles.iter().filter(|(c, _)| c == class) {
                let mut extra = *extra;
                if !config.bold {
                    extra.remove(Modifier::BOLD);
                }
                if !config.italic {
                    extra.remove(Modifier::ITALIC);
                }
                style = style.add_modifier(extra);
            }
            // En 16 colores, la API en negrita: se distingue de las demás
            // funciones aunque el color se parezca.
            if depth == Depth::Colors16 && *class == Class::Api && config.bold {
                style = style.add_modifier(Modifier::BOLD);
            }
            styles[i] = style;
        }
        // Con `fondo = "terminal"`, el de la paleta no (uno propio de
        // `[colores.sintaxis]`, sí).
        let palette_background = match config.fill {
            Fill::Palette => palette.background,
            Fill::Terminal => None,
        };
        let background_rgb = config
            .background
            .and_then(theme::rgb)
            .or(palette_background);
        let background = config
            .background
            .or_else(|| rgb(palette_background))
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
        let paint = |p: Paint| -> Option<Color> { rgb(p.rgb).map(|c| resolve(c, p.ansi)) };
        let ui = palette.editor.map(|e| {
            let fg = |p: Paint| paint(p).map_or(Style::new(), |c| Style::new().fg(c));
            let bg = |p: Paint| paint(p).map_or(Style::new(), |c| Style::new().bg(c));
            let current = paint(e.current_line);
            let current_line = match current {
                Some(c) if Some(c) != background => Style::new().bg(c),
                _ if config.underline => Style::new().add_modifier(Modifier::UNDERLINED),
                _ => Style::new(),
            };
            // El cursor, invertido (como el del widget: las capas lo
            // reconocen así): el color del texto hace de fondo.
            let cursor = Style::new()
                .add_modifier(Modifier::REVERSED)
                .fg(paint(e.cursor).unwrap_or(Color::Reset))
                .bg(paint(e.cursor_text).unwrap_or(Color::Reset));
            let mut search = bg(e.search);
            if let Some(c) = paint(e.search_text) {
                search = search.fg(c);
            }
            EditorStyles {
                line_number: fg(e.line_number),
                line_number_current: fg(e.line_number_current),
                current_line,
                cursor,
                selection: bg(e.selection),
                search,
                error: paint(e.error).unwrap_or(Color::Red),
                warning: paint(e.warning).unwrap_or(Color::Yellow),
                hint: paint(e.hint).unwrap_or(Color::Cyan),
                live_bg: background_rgb,
            }
        });
        SyntaxTheme {
            on: true,
            styles,
            base,
            ui,
            depth,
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

/// La tabla de clases y colores de cada paleta para `docs/GUIA.md`: una
/// con las de siempre y otra con las de Catppuccin (con el nombre oficial
/// de cada color y su contraste sobre `base`).
#[cfg(test)]
pub fn guide_table() -> String {
    let own: Vec<&Palette> = PALETTES.iter().filter(|p| p.editor.is_none()).collect();
    let ctp: Vec<(&Palette, &catppuccin::Flavor)> = [
        ("catppuccin-latte", &catppuccin::LATTE),
        ("catppuccin-frappe", &catppuccin::FRAPPE),
    ]
    .into_iter()
    .filter_map(|(n, f)| palette(n).map(|p| (p, f)))
    .collect();
    let mut out = String::from("| Clase | Qué es |");
    for p in &own {
        out.push_str(&format!(" `{}` |", p.name));
    }
    out.push_str(" 16 colores (`oscura`) |\n| --- | --- |");
    for _ in &own {
        out.push_str(" --- |");
    }
    out.push_str(" --- |\n");
    let style = |class: Class| match class {
        Class::Keyword => " (negrita)",
        Class::Comment => " (cursiva)",
        Class::Invalid => " (subrayado)",
        _ => "",
    };
    let hex = |(r, g, b): (u8, u8, u8)| format!("#{r:02x}{g:02x}{b:02x}");
    for (i, class) in Class::ALL.iter().enumerate() {
        out.push_str(&format!("| `{}` | {} |", class.key(), class.description()));
        for p in &own {
            match p.colors[i].rgb {
                Some(rgb) => out.push_str(&format!(" `{}`{} |", hex(rgb), style(*class))),
                None => out.push_str(" el del texto |"),
            }
        }
        match PALETTES[0].colors[i].ansi {
            Some(c) => out.push_str(&format!(" {} |", format!("{c:?}").to_lowercase())),
            None => out.push_str(" el del texto |"),
        }
        out.push('\n');
    }
    for p in &own {
        let fondo = p.background.map_or("el de la terminal".to_string(), |rgb| {
            format!("`{}`", hex(rgb))
        });
        out.push_str(&format!("\nFondo de `{}`: {fondo}.", p.name));
    }
    out.push_str("\n\nLas de **Catppuccin** (colores oficiales, con su nombre; el contraste, sobre su `base` en truecolor, y con ⚠ si no llega a 4,5:1):\n\n| Clase |");
    for (p, _) in &ctp {
        out.push_str(&format!(" `{}` |", p.name));
    }
    out.push_str("\n| --- |");
    for _ in &ctp {
        out.push_str(" --- |");
    }
    out.push('\n');
    let cell = |p: &Palette, f: &catppuccin::Flavor, rgb: (u8, u8, u8)| {
        let c = Color::Rgb(rgb.0, rgb.1, rgb.2);
        let bg = Color::Rgb(p.reference.0, p.reference.1, p.reference.2);
        let ratio = theme::contrast(c, bg).unwrap_or(0.0);
        let code = (rgb.0 as u32) << 16 | (rgb.1 as u32) << 8 | rgb.2 as u32;
        let mark = if ratio < 4.5 { " ⚠" } else { "" };
        format!(
            "{} `{}` {:.2}:1{mark}",
            f.name_of(code).unwrap_or("?"),
            hex(rgb),
            ratio
        )
        .replace('.', ",")
    };
    for (i, class) in Class::ALL.iter().enumerate() {
        out.push_str(&format!("| `{}` |", class.key()));
        for (p, f) in &ctp {
            match p.colors[i].rgb {
                Some(rgb) => out.push_str(&format!(" {}{} |", cell(p, f, rgb), style(*class))),
                None => out.push_str(" el del texto (`text`) |"),
            }
        }
        out.push('\n');
    }
    type Get = fn(&EditorColors) -> Paint;
    let rows: [(&str, Get); 7] = [
        ("números de línea", |e| e.line_number),
        ("número de la línea actual", |e| e.line_number_current),
        ("fondo de la línea actual", |e| e.current_line),
        ("cursor", |e| e.cursor),
        ("fondo de la selección", |e| e.selection),
        ("fondo de la búsqueda", |e| e.search),
        ("avisos / pistas del linter", |e| e.warning),
    ];
    for (name, get) in rows {
        out.push_str(&format!("| {name} |"));
        for (p, f) in &ctp {
            let e = p.editor.unwrap();
            let rgb = get(&e).rgb.unwrap();
            let code = (rgb.0 as u32) << 16 | (rgb.1 as u32) << 8 | rgb.2 as u32;
            out.push_str(&format!(
                " {} `{}` |",
                f.name_of(code).unwrap_or("?"),
                hex(rgb)
            ));
        }
        out.push('\n');
    }
    out.push_str("| fondo del editor |");
    for (p, f) in &ctp {
        let rgb = p.background.unwrap();
        let code = (rgb.0 as u32) << 16 | (rgb.1 as u32) << 8 | rgb.2 as u32;
        out.push_str(&format!(
            " {} `{}` |",
            f.name_of(code).unwrap_or("?"),
            hex(rgb)
        ));
    }
    out.push('\n');
    out
}
