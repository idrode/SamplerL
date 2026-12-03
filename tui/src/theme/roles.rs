//! Los roles del tema: qué pinta cada color, declarado una sola vez.
//!
//! La macro [`roles!`] genera de una lista:
//!
//! - el enum [`Role`] (en el orden de la lista: un rol derivado solo puede
//!   depender de los de antes),
//! - su clave en `[colores]` ([`Role::key`]) y su descripción para la guía,
//! - la regla con que se deriva si el tema no lo fija ([`Role::rule`]),
//! - y [`Colors`], la estructura plana que lee el dibujo (un campo `Color`
//!   por rol, sin búsquedas por cadena al dibujar).
//!
//! Los primarios ([`Rule::Base`]) salen de la [`super::themes::Base`] de
//! cada tema, que los tiene todos (lo garantiza el tipo).

use ratatui::style::Color;

/// Cómo se saca un rol que el tema no fija.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    /// Uno de los colores de la paleta base del tema.
    Base,
    /// El mismo que otro rol.
    Same(Role),
    /// La mezcla de dos roles: `pct` por ciento del primero y el resto del
    /// segundo (si alguno es el de la terminal, el primero).
    Mix(Role, Role, u8),
}

macro_rules! roles {
    ($( $field:ident : $variant:ident = $key:literal, $rule:expr, $desc:literal; )*) => {
        /// Un rol del tema (ver el módulo).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Role {
            $($variant),*
        }

        impl Role {
            /// Todos, en el orden de derivación.
            pub const ALL: &[Role] = &[$(Role::$variant),*];

            /// Su clave en `[colores]` (y en la tabla de la guía).
            pub const fn key(self) -> &'static str {
                match self {
                    $(Role::$variant => $key),*
                }
            }

            /// Qué pinta (para la guía).
            #[cfg_attr(not(test), allow(dead_code))]
            pub const fn description(self) -> &'static str {
                match self {
                    $(Role::$variant => $desc),*
                }
            }

            /// Cómo se deriva si el tema no lo fija.
            pub const fn rule(self) -> Rule {
                use Role::*;
                use Rule::{Mix, Same};
                match self {
                    $(Role::$variant => $rule),*
                }
            }

            /// Su posición en [`Role::ALL`].
            pub const fn index(self) -> usize {
                self as usize
            }
        }

        /// Un color por rol, ya resuelto para la terminal: lo que lee el
        /// dibujo.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Colors {
            $(pub $field: Color),*
        }

        impl Colors {
            /// Con los colores de `slots`, en el orden de [`Role::ALL`].
            pub fn from_slots(slots: &[Color; ROLES]) -> Colors {
                let mut i = 0;
                let mut next = || {
                    let c = slots[i];
                    i += 1;
                    c
                };
                Colors {
                    $($field: next()),*
                }
            }

            /// El color de un rol (para los tests y la guía: el dibujo lee
            /// los campos).
            #[cfg_attr(not(test), allow(dead_code))]
            pub fn get(&self, role: Role) -> Color {
                match role {
                    $(Role::$variant => self.$field),*
                }
            }
        }
    };
}

roles! {
    // Superficies.
    bg: Bg = "fondo", Rule::Base,
        "fondo de toda la pantalla (con `[tema] fondo = \"tema\"`)";
    fg: Fg = "texto", Rule::Base,
        "texto normal";
    bg_panel: BgPanel = "fondo_panel", Same(Bg),
        "fondo de los paneles que se limpian (explorador, visualizaciones, lanes)";
    bg_popup: BgPopup = "fondo_popup", Same(BgPanel),
        "fondo de los menús, la paleta y las ventanas flotantes";
    dim: Dim = "tenue", Mix(Fg, Bg, 50),
        "texto secundario";
    border: Border = "borde", Rule::Base,
        "bordes de los paneles sin el foco";
    accent: Accent = "acento", Rule::Base,
        "lo elegido: la pista, la entrada de la paleta, los títulos";
    accent2: Accent2 = "acento2", Rule::Base,
        "acento secundario (metrónomo)";
    on_accent: OnAccent = "texto_sobre_acento", Same(Bg),
        "texto sobre un fondo de color (lo elegido, `MUTE`, `SOLO`, avisos)";
    border_focus: BorderFocus = "borde_foco", Same(Accent),
        "borde y título del panel con el foco";
    header: Header = "cabecera", Mix(Fg, Bg, 18),
        "fondo de la cabecera y de la barra de menús";
    header_fg: HeaderFg = "texto_cabecera", Same(Fg),
        "texto de la cabecera";
    selection: Selection = "seleccion", Rule::Base,
        "fondo de la selección del editor";
    cursor: Cursor = "cursor", Rule::Base,
        "cursor del editor (con la paleta del tema)";
    current_line: CurrentLine = "linea_actual", Mix(Selection, Bg, 50),
        "fondo de la línea del cursor del editor (con la paleta del tema)";
    line_number: LineNumber = "numeros_linea", Same(Dim),
        "números de línea del editor (con la paleta del tema)";
    // Estado.
    ok: Good = "correcto", Rule::Base,
        "en marcha, lo que va bien";
    warning: Warning = "aviso", Rule::Base,
        "avisos (limitador, confirmaciones, cambios fuera del editor)";
    error: Error = "error", Rule::Base,
        "errores";
    info: Info = "informacion", Rule::Base,
        "mensajes informativos";
    error_line: ErrorLine = "linea_error", Mix(Error, Bg, 25),
        "fondo de la línea con error";
    diagnostic: Diagnostic = "aviso_pasos", Same(Error),
        "paso con error en `steps(\"...\")`";
    search: Search = "busqueda", Same(Warning),
        "fondo de lo encontrado en el editor";
    // Audio y transporte.
    wave: Wave = "onda", Same(Fg),
        "forma de onda";
    slice: Slice = "cortes", Same(Accent2),
        "marcas de los cortes";
    slice_playing: SlicePlaying = "corte_sonando", Same(Accent),
        "el corte que suena en la onda";
    slice_gap: SliceGap = "corte_hueco", Same(Dim),
        "la onda en un hueco entre cortes";
    slice_overlap: SliceOverlap = "corte_solape", Same(Warning),
        "la onda donde se solapan dos cortes";
    playing: Playing = "sonando", Mix(Accent, Bg, 35),
        "fondo del paso que suena en el tracker (el cursor de reproducción)";
    on_playing: OnPlaying = "texto_sonando", Same(Fg),
        "texto del paso que suena en el tracker";
    meter: Meter = "nivel", Same(Good),
        "medidores de nivel: lo bajo";
    meter_high: MeterHigh = "nivel_alto", Same(Meter),
        "medidores de nivel: lo alto (el último cuarto)";
    meter_mid: MeterMid = "nivel_limitando", Same(Warning),
        "medidores de nivel con el limitador actuando";
    meter_clip: MeterClip = "nivel_satura", Same(Error),
        "medidores de nivel saturando";
    ruler: Ruler = "regla", Same(Accent),
        "lo lleno de la línea del compás bajo la cabecera";
    ruler_empty: RulerEmpty = "regla_vacia", Same(Dim),
        "lo vacío de la línea del compás";
    section: Section = "seccion", Same(Accent),
        "la sección que suena en la línea de tiempo";
    cue: Cue = "cue", Same(Accent),
        "el cue en la cabecera";
    mute: Mute = "mute", Same(Error),
        "pista en silencio (`M`, `MUTE`)";
    solo: Solo = "solo", Same(Warning),
        "pista en solo (`S`, `SOLO`)";
    recording: Recording = "grabando", Same(Error),
        "lo que se graba (y la línea del compás grabando)";
    // Paneles.
    gap: Gap = "hueco", Mix(Error, Bg, 70),
        "fondo de los pasos donde no suena nada en la vista de ocupación";
    suggestion: Suggestion = "sugerencia", Mix(Good, Bg, 70),
        "fondo de los huecos que se sugiere rellenar en la vista de ocupación";
    roll_tonic: RollTonic = "roll_tonica", Mix(Fg, Bg, 22),
        "piano roll: fondo de las filas de la tónica (o de los do, sin `key()`)";
    roll_scale: RollScale = "roll_escala", Mix(Fg, Bg, 10),
        "piano roll: fondo de las filas de las notas de la escala de `key()`";
    roll_outside: RollOutside = "roll_fuera", Same(Error),
        "piano roll: notas fuera de la escala de `key()`";
    roll_variation: RollVariation = "roll_variacion", Same(Warning),
        "piano roll: variaciones de `every`, `chance` y `fill` (en cursiva)";
    roll_generated: RollGenerated = "roll_generado", Same(Dim),
        "piano roll: lo generado (`euclid`, `rotate`, `mutate`, `shuffle`...), que no se edita";
    roll_selection: RollSelection = "roll_seleccion", Same(Selection),
        "piano roll: fondo de la selección";
    // Visualizaciones.
    spectrum_low: SpectrumLow = "espectro_bajo", Same(Dim),
        "espectro y espectrograma: lo flojo";
    spectrum_mid: SpectrumMid = "espectro_medio", Same(Wave),
        "espectro y espectrograma: lo medio";
    spectrum_high: SpectrumHigh = "espectro_alto", Same(Accent),
        "espectro y espectrograma: lo fuerte y el borde";
    scope: Scope = "scope", Same(Accent),
        "la línea del scope";
    wheel: Wheel = "ruedas", Same(Accent),
        "las ruedas (`pitchwheel`, `spiral`)";
}

/// Cuántos roles hay.
pub const ROLES: usize = Role::ALL.len();

impl Role {
    /// El rol de una clave de `[colores]`.
    pub fn from_key(key: &str) -> Option<Role> {
        Role::ALL.iter().copied().find(|r| r.key() == key)
    }
}
