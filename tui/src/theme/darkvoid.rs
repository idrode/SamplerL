//! Los colores de darkvoid (<https://github.com/darkvoid-theme/darkvoid.nvim>,
//! licencia MIT, Copyright (c) 2024 aliqyanabid), tal cual los da su
//! `lua/darkvoid/colors.lua` en el commit
//! `45be993a5617e05811b6b293c05e6aded7003cc9`. Es el único sitio donde
//! están: el tema `darkvoid` y su paleta del editor salen de aquí. Cómo se
//! reparten en los roles, en `docs/TEMAS-ESTADO.md`.

use ratatui::style::Color;

/// Los colores con su nombre en darkvoid, en `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Darkvoid {
    pub fg: u32,
    pub bg: u32,
    pub cursor: u32,
    pub line_nr: u32,
    pub visual: u32,
    pub comment: u32,
    pub string: u32,
    pub func: u32,
    pub kw: u32,
    pub identifier: u32,
    pub type_: u32,
    pub type_builtin: u32,
    pub search_highlight: u32,
    pub operator: u32,
    pub bracket: u32,
    pub preprocessor: u32,
    pub bool: u32,
    pub constant: u32,
    pub glow_color: u32,
    pub added: u32,
    pub changed: u32,
    pub removed: u32,
    pub pmenu_bg: u32,
    pub pmenu_sel_bg: u32,
    pub pmenu_fg: u32,
    pub eob: u32,
    pub border: u32,
    pub title: u32,
    pub bufferline_selection: u32,
    pub error: u32,
    pub warning: u32,
    pub hint: u32,
    pub info: u32,
}

/// La paleta de darkvoid.
pub const DARKVOID: Darkvoid = Darkvoid {
    fg: 0xc0c0c0,
    bg: 0x1c1c1c,
    cursor: 0xbdfe58,
    line_nr: 0x404040,
    visual: 0x303030,
    comment: 0x585858,
    string: 0xd1d1d1,
    func: 0xe1e1e1,
    kw: 0xf1f1f1,
    identifier: 0xb1b1b1,
    type_: 0xa1a1a1,
    type_builtin: 0xc5c5c5,
    search_highlight: 0x1bfd9c,
    operator: 0x1bfd9c,
    bracket: 0xe6e6e6,
    preprocessor: 0x6a7a8a,
    bool: 0x66b2b2,
    constant: 0xb2d8d8,
    glow_color: 0x1bfd9c,
    added: 0xbaffc9,
    changed: 0xffffba,
    removed: 0xffb3ba,
    pmenu_bg: 0x1c1c1c,
    pmenu_sel_bg: 0x1bfd9c,
    pmenu_fg: 0xc0c0c0,
    eob: 0x3c3c3c,
    border: 0x585858,
    title: 0xbdfe58,
    bufferline_selection: 0x1bfd9c,
    error: 0xdea6a0,
    warning: 0xd6efd8,
    hint: 0xbedc74,
    info: 0x7fa1c3,
};

impl Darkvoid {
    /// Los colores con su nombre en darkvoid, en el orden de su
    /// `colors.lua` (para el test que los compara con el repositorio).
    #[cfg(test)]
    pub const fn named(&self) -> [(&'static str, u32); 33] {
        [
            ("fg", self.fg),
            ("bg", self.bg),
            ("cursor", self.cursor),
            ("line_nr", self.line_nr),
            ("visual", self.visual),
            ("comment", self.comment),
            ("string", self.string),
            ("func", self.func),
            ("kw", self.kw),
            ("identifier", self.identifier),
            ("type", self.type_),
            ("type_builtin", self.type_builtin),
            ("search_highlight", self.search_highlight),
            ("operator", self.operator),
            ("bracket", self.bracket),
            ("preprocessor", self.preprocessor),
            ("bool", self.bool),
            ("constant", self.constant),
            ("glow_color", self.glow_color),
            ("added", self.added),
            ("changed", self.changed),
            ("removed", self.removed),
            ("pmenu_bg", self.pmenu_bg),
            ("pmenu_sel_bg", self.pmenu_sel_bg),
            ("pmenu_fg", self.pmenu_fg),
            ("eob", self.eob),
            ("border", self.border),
            ("title", self.title),
            ("bufferline_selection", self.bufferline_selection),
            ("error", self.error),
            ("warning", self.warning),
            ("hint", self.hint),
            ("info", self.info),
        ]
    }
}

/// Un color `0xRRGGBB` de ratatui.
pub const fn c(rgb: u32) -> Color {
    Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
