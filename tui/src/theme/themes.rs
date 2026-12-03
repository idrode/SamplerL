//! Los temas: cada uno, una paleta base ([`Base`]) y, si quiere,
//! sobrescrituras de roles, en una sola constante ([`Spec`]); la lista de
//! los que hay, [`THEMES`]. El selector, la configuración, las ventanas
//! aparte y los tests leen de aquí (con [`all`] y [`find`]).
//!
//! ## Cómo se resuelve un tema
//!
//! [`resolve`]: primero los roles primarios de la base, luego las
//! sobrescrituras del tema y las del usuario (`[colores]`), y al final, en
//! el orden de [`Role::ALL`], cada rol que nadie fijó con su regla (el
//! mismo que otro o una mezcla de dos). Después, cada color a la
//! profundidad de la terminal (truecolor, 256 o 16; en 16, el equivalente
//! que diga el tema o el más cercano).

use ratatui::style::Color;

use super::roles::{Colors, ROLES, Role, Rule};
use super::{HIGHLIGHT_COLORS, downgrade, downgrade16, rgb};
use crate::syntax::{self, Depth, Palette};

/// La paleta base de un tema: los roles primarios ([`Rule::Base`]) y los
/// colores de las pistas. Todos obligatorios.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Base {
    /// Fondo y texto (`Color::Reset`: los de la terminal).
    pub bg: Color,
    pub fg: Color,
    pub border: Color,
    pub accent: Color,
    pub accent2: Color,
    pub ok: Color,
    pub warning: Color,
    pub error: Color,
    pub info: Color,
    pub selection: Color,
    pub cursor: Color,
    /// Un color por pista (resaltado en vivo, piano roll, colores de
    /// pista), en el orden del script y vuelta a empezar.
    pub tracks: [Color; HIGHLIGHT_COLORS],
}

impl Base {
    /// El color de un rol primario (`None` si no lo es).
    pub const fn get(&self, role: Role) -> Option<Color> {
        Some(match role {
            Role::Bg => self.bg,
            Role::Fg => self.fg,
            Role::Border => self.border,
            Role::Accent => self.accent,
            Role::Accent2 => self.accent2,
            Role::Good => self.ok,
            Role::Warning => self.warning,
            Role::Error => self.error,
            Role::Info => self.info,
            Role::Selection => self.selection,
            Role::Cursor => self.cursor,
            _ => return None,
        })
    }
}

/// Un tema: todo lo que hace falta para añadir uno (ver «Cómo añadir un
/// tema» en `docs/TEMAS.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// El nombre de `[tema] nombre` y del selector.
    pub name: &'static str,
    pub description: &'static str,
    /// Pensado para un fondo claro (con `[tema] fondo = "terminal"` se
    /// avisa).
    pub light: bool,
    pub base: Base,
    /// Roles fijados a mano (los demás se derivan).
    pub roles: &'static [(Role, Color)],
    /// Equivalentes de 16 colores de algunos roles (los demás, el más
    /// cercano).
    pub ansi: &'static [(Role, Color)],
    /// La paleta del editor (`None`: una derivada de los roles).
    pub syntax: Option<&'static Palette>,
}

/// Los colores de siempre del resaltado en vivo: rosa, celeste, amarillo,
/// verde, lila, naranja, azul y rojo de la paleta de 256.
const SAMPLER_TRACKS: [Color; HIGHLIGHT_COLORS] = [
    Color::Indexed(205),
    Color::Indexed(81),
    Color::Indexed(221),
    Color::Indexed(120),
    Color::Indexed(141),
    Color::Indexed(209),
    Color::Indexed(75),
    Color::Indexed(167),
];

/// `sampler`: el aspecto de siempre, idéntico (los colores con nombre y de
/// la paleta de 256 que ya usaba la interfaz, sobre el fondo de la
/// terminal). Fija a mano todo lo que antes era un color propio; lo que
/// antes seguía a otro (la regla del compás al acento, los solapes al
/// aviso...) se sigue derivando, así que sigue igual con `[colores]`.
pub const SAMPLER: Spec = Spec {
    name: "sampler",
    description: "el aspecto de siempre: colores de la paleta de 256 sobre el fondo de la terminal",
    light: false,
    base: Base {
        bg: Color::Reset,
        fg: Color::Reset,
        border: Color::Indexed(240),
        accent: Color::Cyan,
        accent2: Color::Yellow,
        ok: Color::Green,
        warning: Color::Yellow,
        error: Color::Red,
        info: Color::Cyan,
        selection: Color::LightBlue,
        cursor: Color::Reset,
        tracks: SAMPLER_TRACKS,
    },
    roles: &[
        (Role::Dim, Color::DarkGray),
        (Role::OnAccent, Color::Black),
        (Role::BorderFocus, Color::Cyan),
        (Role::Header, Color::Indexed(236)),
        (Role::CurrentLine, Color::Reset),
        (Role::ErrorLine, Color::Indexed(52)),
        (Role::Diagnostic, Color::LightRed),
        (Role::Wave, Color::Gray),
        (Role::Slice, Color::Yellow),
        (Role::Playing, Color::Blue),
        (Role::OnPlaying, Color::White),
        (Role::Meter, Color::Green),
        (Role::MeterMid, Color::Yellow),
        (Role::Solo, Color::Yellow),
        (Role::Gap, Color::Indexed(88)),
        (Role::Suggestion, Color::Indexed(28)),
        (Role::RollTonic, Color::Indexed(238)),
        (Role::RollScale, Color::Indexed(235)),
        (Role::RollOutside, Color::Indexed(203)),
        (Role::RollVariation, Color::Indexed(180)),
        (Role::RollGenerated, Color::Indexed(245)),
        (Role::RollSelection, Color::Indexed(24)),
    ],
    ansi: &[],
    syntax: Some(&syntax::PALETTES[0]),
};

/// darkvoid (<https://github.com/darkvoid-theme/darkvoid.nvim>, MIT, © 2024
/// aliqyanabid): casi monocromo, grises sobre `#1c1c1c` con un verde y una
/// lima. Los colores, de [`super::darkvoid`]; cómo se reparten (y los
/// derivados), en `docs/TEMAS-ESTADO.md`.
pub const DARKVOID: Spec = {
    use super::darkvoid::{DARKVOID as D, c};
    Spec {
        name: "darkvoid",
        description: "oscuro y casi monocromo: grises sobre #1c1c1c con un verde y una lima (darkvoid.nvim, MIT)",
        light: false,
        base: Base {
            bg: c(D.bg),
            fg: c(D.fg),
            border: c(D.border),
            accent: c(D.operator),
            accent2: c(D.cursor),
            ok: c(D.added),
            warning: c(D.changed),
            error: c(D.error),
            info: c(D.info),
            selection: c(D.visual),
            cursor: c(D.cursor),
            tracks: [
                c(D.operator),
                c(D.cursor),
                c(D.bool),
                c(D.info),
                c(D.error),
                c(D.changed),
                c(D.constant),
                c(D.kw),
            ],
        },
        roles: &[
            (Role::BgPopup, c(D.pmenu_bg)),
            (Role::Header, c(D.line_nr)),
            (Role::HeaderFg, c(D.bracket)),
            (Role::LineNumber, c(D.comment)),
            (Role::Diagnostic, c(D.removed)),
            (Role::Search, c(D.search_highlight)),
            (Role::OnPlaying, c(D.kw)),
            (Role::MeterHigh, c(D.cursor)),
            (Role::RollScale, c(D.eob)),
        ],
        ansi: &[
            (Role::Bg, Color::Black),
            (Role::Fg, Color::Gray),
            (Role::BgPanel, Color::Black),
            (Role::BgPopup, Color::Black),
            (Role::Dim, Color::DarkGray),
            (Role::Border, Color::DarkGray),
            (Role::Accent, Color::LightGreen),
            (Role::Accent2, Color::LightYellow),
            (Role::OnAccent, Color::Black),
            (Role::BorderFocus, Color::LightGreen),
            (Role::Header, Color::DarkGray),
            (Role::HeaderFg, Color::White),
            (Role::Selection, Color::DarkGray),
            (Role::Cursor, Color::LightGreen),
            (Role::Good, Color::LightGreen),
            (Role::Warning, Color::LightYellow),
            (Role::Error, Color::LightRed),
            (Role::Info, Color::LightBlue),
            (Role::Playing, Color::Green),
            (Role::OnPlaying, Color::White),
            (Role::Gap, Color::Red),
            (Role::Suggestion, Color::Green),
            (Role::RollTonic, Color::DarkGray),
            (Role::RollScale, Color::Black),
        ],
        syntax: Some(&syntax::PALETTES[5]),
    }
};

/// Un tema de Catppuccin (<https://github.com/catppuccin/catppuccin>, MIT,
/// © Catppuccin) con los colores oficiales de un sabor y la paleta del
/// editor que ya tenía. La asignación, en `docs/TEMAS.md`.
const fn catppuccin(
    name: &'static str,
    description: &'static str,
    f: &crate::syntax::catppuccin::Flavor,
    light: bool,
    syntax: &'static Palette,
) -> Spec {
    const fn c(rgb: u32) -> Color {
        Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }
    // El borde y la información, en el oficial más cercano que se lea
    // sobre `base` (en Latte, `sky` se queda en 2,5:1).
    let (border, info) = if light {
        (f.overlay2, f.teal)
    } else {
        (f.overlay1, f.sky)
    };
    Spec {
        name,
        description,
        light,
        base: Base {
            bg: c(f.base),
            fg: c(f.text),
            border: c(border),
            accent: c(f.blue),
            accent2: c(f.mauve),
            ok: c(f.green),
            warning: c(f.yellow),
            error: c(f.red),
            info: c(info),
            // `surface2` (la de la guía de estilo) deja el texto encima en
            // 3,6:1; `surface1` lo sube (4,4 en Latte, 4,7 en Frappé) y
            // sigue distinta de la línea actual (`surface0`).
            selection: c(f.surface1),
            cursor: c(f.rosewater),
            tracks: [
                c(f.pink),
                c(f.sky),
                c(f.yellow),
                c(f.green),
                c(f.mauve),
                c(f.peach),
                c(f.blue),
                c(f.red),
            ],
        },
        roles: if light {
            &CATPPUCCIN_LATTE_ROLES
        } else {
            &CATPPUCCIN_FRAPPE_ROLES
        },
        ansi: if light { LATTE_16 } else { FRAPPE_16 },
        syntax: Some(syntax),
    }
}

/// Los roles fijados de Latte (sobre su `base` claro).
const CATPPUCCIN_LATTE_ROLES: [(Role, Color); 12] = {
    use crate::syntax::catppuccin::LATTE as F;
    const fn c(rgb: u32) -> Color {
        Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }
    [
        (Role::BgPopup, c(F.mantle)),
        (Role::Dim, c(F.subtext0)),
        (Role::OnAccent, c(F.base)),
        (Role::Header, c(F.surface0)),
        (Role::CurrentLine, c(F.surface0)),
        (Role::LineNumber, c(F.overlay2)),
        (Role::Playing, c(F.surface0)),
        (Role::OnPlaying, c(F.text)),
        (Role::MeterHigh, c(F.peach)),
        (Role::RollTonic, c(F.surface1)),
        (Role::RollScale, c(F.mantle)),
        (Role::Search, c(F.yellow)),
    ]
};

/// Los roles fijados de Frappé (sobre su `base` oscuro).
const CATPPUCCIN_FRAPPE_ROLES: [(Role, Color); 12] = {
    use crate::syntax::catppuccin::FRAPPE as F;
    const fn c(rgb: u32) -> Color {
        Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }
    [
        (Role::BgPopup, c(F.mantle)),
        (Role::Dim, c(F.overlay2)),
        (Role::OnAccent, c(F.crust)),
        (Role::Header, c(F.mantle)),
        (Role::CurrentLine, c(F.surface0)),
        (Role::LineNumber, c(F.overlay1)),
        (Role::Playing, c(F.surface1)),
        (Role::OnPlaying, c(F.text)),
        (Role::MeterHigh, c(F.peach)),
        (Role::RollTonic, c(F.surface1)),
        (Role::RollScale, c(F.surface0)),
        (Role::Search, c(F.yellow)),
    ]
};

/// Equivalentes de 16 colores de Latte (fondo blanco).
const LATTE_16: &[(Role, Color)] = &[
    (Role::Bg, Color::White),
    (Role::Fg, Color::Black),
    (Role::BgPanel, Color::White),
    (Role::BgPopup, Color::White),
    (Role::Dim, Color::DarkGray),
    (Role::Border, Color::DarkGray),
    (Role::Accent, Color::Blue),
    (Role::Accent2, Color::Magenta),
    (Role::OnAccent, Color::White),
    (Role::BorderFocus, Color::Blue),
    (Role::Header, Color::Gray),
    (Role::HeaderFg, Color::Black),
    (Role::Selection, Color::Gray),
    (Role::CurrentLine, Color::Gray),
    (Role::Good, Color::Green),
    (Role::Warning, Color::Yellow),
    (Role::Error, Color::Red),
    (Role::Info, Color::Cyan),
    (Role::Playing, Color::Gray),
    (Role::OnPlaying, Color::Black),
];

/// Equivalentes de 16 colores de Frappé (fondo negro).
const FRAPPE_16: &[(Role, Color)] = &[
    (Role::Bg, Color::Black),
    (Role::Fg, Color::White),
    (Role::BgPanel, Color::Black),
    (Role::BgPopup, Color::Black),
    (Role::Dim, Color::Gray),
    (Role::Border, Color::DarkGray),
    (Role::Accent, Color::LightBlue),
    (Role::Accent2, Color::LightMagenta),
    (Role::OnAccent, Color::Black),
    (Role::BorderFocus, Color::LightBlue),
    (Role::Header, Color::DarkGray),
    (Role::HeaderFg, Color::White),
    (Role::Selection, Color::DarkGray),
    (Role::CurrentLine, Color::DarkGray),
    (Role::Good, Color::LightGreen),
    (Role::Warning, Color::LightYellow),
    (Role::Error, Color::LightRed),
    (Role::Info, Color::LightCyan),
    (Role::Playing, Color::DarkGray),
    (Role::OnPlaying, Color::White),
];

/// Catppuccin Latte, claro.
pub const CATPPUCCIN_LATTE: Spec = catppuccin(
    "catppuccin-latte",
    "claro: Catppuccin Latte (github.com/catppuccin, MIT) con sus colores oficiales sobre #eff1f5",
    &crate::syntax::catppuccin::LATTE,
    true,
    &syntax::PALETTES[3],
);

/// Catppuccin Frappé, oscuro de contraste medio.
pub const CATPPUCCIN_FRAPPE: Spec = catppuccin(
    "catppuccin-frappe",
    "oscuro: Catppuccin Frappé (github.com/catppuccin, MIT) con sus colores oficiales sobre #303446",
    &crate::syntax::catppuccin::FRAPPE,
    false,
    &syntax::PALETTES[4],
);

/// Los temas que hay; el primero, el de por defecto.
pub const THEMES: &[&Spec] = &[&DARKVOID, &SAMPLER, &CATPPUCCIN_LATTE, &CATPPUCCIN_FRAPPE];

/// El nombre del tema por defecto.
pub const DEFAULT: &str = THEMES[0].name;

#[cfg(test)]
thread_local! {
    /// Temas registrados por un test (ver [`register_for_test`]).
    static EXTRA: std::cell::RefCell<Vec<&'static Spec>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registra un tema más en este hilo (solo en los tests): el selector, la
/// configuración y las ventanas lo ven como uno de [`THEMES`].
#[cfg(test)]
pub fn register_for_test(spec: &'static Spec) {
    EXTRA.with(|e| {
        let mut e = e.borrow_mut();
        if !e.iter().any(|s| s.name == spec.name) {
            e.push(spec);
        }
    });
}

/// Todos los temas, en el orden del selector.
pub fn all() -> Vec<&'static Spec> {
    #[allow(unused_mut)]
    let mut out: Vec<&'static Spec> = THEMES.to_vec();
    #[cfg(test)]
    EXTRA.with(|e| out.extend(e.borrow().iter().copied()));
    out
}

/// Un tema por su nombre.
pub fn find(name: &str) -> Option<&'static Spec> {
    all().into_iter().find(|s| s.name == name)
}

/// Los nombres de los temas (para los avisos y la guía).
pub fn names() -> Vec<&'static str> {
    all().into_iter().map(|s| s.name).collect()
}

/// La mezcla de `a` y `b` con `pct` por ciento de `a` (si alguno es el de
/// la terminal, `a`).
pub fn mix(a: Color, b: Color, pct: u8) -> Color {
    let (Some((ar, ag, ab)), Some((br, bg, bb))) = (rgb(a), rgb(b)) else {
        return a;
    };
    let p = pct.min(100) as u32;
    let m = |x: u8, y: u8| ((x as u32 * p + y as u32 * (100 - p) + 50) / 100) as u8;
    Color::Rgb(m(ar, br), m(ag, bg), m(ab, bb))
}

/// Un color a la profundidad de la terminal (`ansi`: el equivalente de 16
/// colores que pone el tema, si lo pone).
pub fn at_depth(color: Color, depth: Depth, ansi: Option<Color>) -> Color {
    match depth {
        Depth::TrueColor => color,
        Depth::Colors256 => downgrade(color),
        Depth::Colors16 => ansi.unwrap_or_else(|| downgrade16(color)),
    }
}

/// Los roles de un tema sin pasar a la profundidad de la terminal (los
/// colores tal cual: para el contraste y la paleta derivada), con las
/// sobrescrituras del usuario, y cuáles fijó el usuario.
pub fn resolve_raw(spec: &Spec, user: &[(Role, Color)]) -> ([Color; ROLES], [bool; ROLES]) {
    let mut slots: [Option<Color>; ROLES] = [None; ROLES];
    let mut by_user = [false; ROLES];
    for role in Role::ALL {
        if role.rule() == Rule::Base {
            slots[role.index()] = spec.base.get(*role);
        }
    }
    for (role, color) in spec.roles {
        slots[role.index()] = Some(*color);
    }
    for (role, color) in user {
        slots[role.index()] = Some(*color);
        by_user[role.index()] = true;
    }
    let mut out = [Color::Reset; ROLES];
    for role in Role::ALL {
        let i = role.index();
        let color = match slots[i] {
            Some(c) => c,
            None => match role.rule() {
                Rule::Base => Color::Reset,
                Rule::Same(other) => out[other.index()],
                Rule::Mix(a, b, pct) => mix(out[a.index()], out[b.index()], pct),
            },
        };
        out[i] = color;
    }
    (out, by_user)
}

/// Los roles de un tema resueltos para una terminal de `depth` colores.
pub fn resolve(spec: &Spec, user: &[(Role, Color)], depth: Depth) -> Colors {
    let (raw, by_user) = resolve_raw(spec, user);
    let mut slots = [Color::Reset; ROLES];
    for role in Role::ALL {
        let i = role.index();
        let ansi = if by_user[i] {
            None
        } else {
            spec.ansi.iter().find(|(r, _)| r == role).map(|(_, c)| *c)
        };
        slots[i] = at_depth(raw[i], depth, ansi);
    }
    Colors::from_slots(&slots)
}
