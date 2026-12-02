//! «tom»: un tom sintetizado. Es la voz del bombo ([`super::kick`]) con
//! los valores de partida de un tom: la nota más arriba (A2, 110 Hz), un
//! barrido más corto en proporción y más largo en tiempo, algo de
//! triangular y poco click. Los mismos parámetros, rangos y llaves por
//! paso que el bombo; otros sonidos de partida.

use super::Patch;
use super::kick;
use super::preset::{Preset, PresetParam, Sound, defaults};

/// Los del bombo con los valores por defecto de un tom (en el orden de
/// [`kick::PARAMS`]).
pub const PARAMS: [PresetParam; 17] = tom_defaults(kick::PARAMS);

const fn tom_defaults(mut p: [PresetParam; 17]) -> [PresetParam; 17] {
    let values: [(&str, f32); 9] = [
        ("sweep", 190.0),
        ("sweep_t", 70.0),
        ("sweep_curve", 0.4),
        ("decay", 380.0),
        ("click", 0.12),
        ("click_tone", 2500.0),
        ("body", 0.2),
        ("drive", 0.1),
        ("cutoff", 12_000.0),
    ];
    let mut i = 0;
    while i < p.len() {
        let mut j = 0;
        while j < values.len() {
            if same(p[i].name, values[j].0) {
                p[i].default = values[j].1;
            }
            j += 1;
        }
        i += 1;
    }
    p
}

/// Dos textos iguales (en un `const fn`).
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// El parámetro del tom que se llama `name`.
pub fn param(name: &str) -> Option<&'static PresetParam> {
    PRESET.param(name)
}

/// El tom: raíz por defecto en A2 (110 Hz).
pub const PRESET: Preset = Preset::new("tom", &kick::WAVES, 45, &PARAMS, patch);

/// El tom con sus valores por defecto, con la raíz en `root`.
pub fn patch(root: f32) -> Patch {
    let mut patch = kick::patch(root);
    defaults(&mut patch, &PARAMS);
    patch
}

/// Los sonidos de partida.
pub const SOUNDS: [Sound; 4] = [
    Sound {
        params: &PARAMS,
        name: "grave",
        summary: "un tom de pie: grave y largo",
        root: 40,
        values: &[("sweep", 130.0), ("sweep_t", 90.0), ("decay", 600.0)],
    },
    Sound {
        params: &PARAMS,
        name: "medio",
        summary: "un tom medio, el de por defecto",
        root: 45,
        values: &[],
    },
    Sound {
        params: &PARAMS,
        name: "agudo",
        summary: "agudo y corto, casi un timbal",
        root: 52,
        values: &[
            ("sweep", 300.0),
            ("sweep_t", 45.0),
            ("decay", 260.0),
            ("click", 0.2),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "electro",
        summary: "el «piuu» de las cajas de ritmos: un barrido largo desde muy arriba",
        root: 45,
        values: &[
            ("sweep", 700.0),
            ("sweep_t", 220.0),
            ("sweep_curve", 0.25),
            ("decay", 500.0),
            ("click", 0.0),
            ("body", 0.0),
            ("drive", 0.25),
        ],
    },
];

/// El sonido de partida que se llama `name`.
pub fn sound(name: &str) -> Option<&'static Sound> {
    SOUNDS.iter().find(|s| s.name == name)
}
