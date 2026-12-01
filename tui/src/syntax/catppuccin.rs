//! Los colores de Catppuccin (<https://github.com/catppuccin/catppuccin>,
//! licencia MIT, © Catppuccin): los 26 de Latte (clara) y de Frappé
//! (oscura), tal cual los da la especificación oficial. Es el único sitio
//! donde están: las paletas `catppuccin-latte` y `catppuccin-frappe` de
//! [`super::PALETTES`] y sus colores del editor salen de aquí.

/// Un sabor de Catppuccin: sus 26 colores con nombre, en `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flavor {
    pub rosewater: u32,
    pub flamingo: u32,
    pub pink: u32,
    pub mauve: u32,
    pub red: u32,
    pub maroon: u32,
    pub peach: u32,
    pub yellow: u32,
    pub green: u32,
    pub teal: u32,
    pub sky: u32,
    pub sapphire: u32,
    pub blue: u32,
    pub lavender: u32,
    pub text: u32,
    pub subtext1: u32,
    pub subtext0: u32,
    pub overlay2: u32,
    pub overlay1: u32,
    pub overlay0: u32,
    pub surface2: u32,
    pub surface1: u32,
    pub surface0: u32,
    pub base: u32,
    pub mantle: u32,
    pub crust: u32,
}

/// Latte, el sabor claro.
pub const LATTE: Flavor = Flavor {
    rosewater: 0xdc8a78,
    flamingo: 0xdd7878,
    pink: 0xea76cb,
    mauve: 0x8839ef,
    red: 0xd20f39,
    maroon: 0xe64553,
    peach: 0xfe640b,
    yellow: 0xdf8e1d,
    green: 0x40a02b,
    teal: 0x179299,
    sky: 0x04a5e5,
    sapphire: 0x209fb5,
    blue: 0x1e66f5,
    lavender: 0x7287fd,
    text: 0x4c4f69,
    subtext1: 0x5c5f77,
    subtext0: 0x6c6f85,
    overlay2: 0x7c7f93,
    overlay1: 0x8c8fa1,
    overlay0: 0x9ca0b0,
    surface2: 0xacb0be,
    surface1: 0xbcc0cc,
    surface0: 0xccd0da,
    base: 0xeff1f5,
    mantle: 0xe6e9ef,
    crust: 0xdce0e8,
};

/// Frappé, el sabor oscuro de contraste medio.
pub const FRAPPE: Flavor = Flavor {
    rosewater: 0xf2d5cf,
    flamingo: 0xeebebe,
    pink: 0xf4b8e4,
    mauve: 0xca9ee6,
    red: 0xe78284,
    maroon: 0xea999c,
    peach: 0xef9f76,
    yellow: 0xe5c890,
    green: 0xa6d189,
    teal: 0x81c8be,
    sky: 0x99d1db,
    sapphire: 0x85c1dc,
    blue: 0x8caaee,
    lavender: 0xbabbf1,
    text: 0xc6d0f5,
    subtext1: 0xb5bfe2,
    subtext0: 0xa5adce,
    overlay2: 0x949cbb,
    overlay1: 0x838ba7,
    overlay0: 0x737994,
    surface2: 0x626880,
    surface1: 0x51576d,
    surface0: 0x414559,
    base: 0x303446,
    mantle: 0x292c3c,
    crust: 0x232634,
};

#[cfg(test)]
impl Flavor {
    /// Los 26 colores con su nombre oficial, en el orden de la
    /// especificación.
    pub const fn named(&self) -> [(&'static str, u32); 26] {
        [
            ("rosewater", self.rosewater),
            ("flamingo", self.flamingo),
            ("pink", self.pink),
            ("mauve", self.mauve),
            ("red", self.red),
            ("maroon", self.maroon),
            ("peach", self.peach),
            ("yellow", self.yellow),
            ("green", self.green),
            ("teal", self.teal),
            ("sky", self.sky),
            ("sapphire", self.sapphire),
            ("blue", self.blue),
            ("lavender", self.lavender),
            ("text", self.text),
            ("subtext1", self.subtext1),
            ("subtext0", self.subtext0),
            ("overlay2", self.overlay2),
            ("overlay1", self.overlay1),
            ("overlay0", self.overlay0),
            ("surface2", self.surface2),
            ("surface1", self.surface1),
            ("surface0", self.surface0),
            ("base", self.base),
            ("mantle", self.mantle),
            ("crust", self.crust),
        ]
    }

    /// El nombre oficial de un color de este sabor (para la guía).
    pub fn name_of(&self, rgb: u32) -> Option<&'static str> {
        self.named()
            .into_iter()
            .find(|(_, c)| *c == rgb)
            .map(|(n, _)| n)
    }
}

/// Un color `0xRRGGBB` en sus tres bytes.
pub const fn rgb(c: u32) -> (u8, u8, u8) {
    ((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
