//! «hat»: un charles sintetizado, monofónico. Seis cuadradas a
//! frecuencias inarmónicas ([`METAL_HZ`], la técnica de las cajas de
//! ritmos analógicas; `metal` las escala y la nota también) o ruido
//! (`fuente`), por un paso alto (`hp`) y un paso banda (`bp`, `q`)
//! repartidos con `brillo`; la envolvente (`ataque`, `decay`, o
//! `decay_abierto` en un golpe `{open}`, y su forma `curva`); la
//! saturación, el paso alto fijo contra la continua, un paso bajo
//! (`cutoff`), `level` y `pan`. Un golpe corta el que suena (cerrado al
//! abierto también) con el fundido de `choke`. Ver [`super::perc`].
//!
//! Las cuadradas son de banda limitada (PolyBLEP, las del núcleo) y, con
//! `quality = 2`, van al doble y se diezman; las que pasarían del 40 % de
//! la frecuencia del sobremuestreo se atenúan hasta callar en el 45 %
//! ([`super::perc::below_nyquist`]).

use super::perc::{self, DrumKind, param, with_common};
use super::preset::{Preset, PresetParam, Sound, Target};
use super::{
    ATTACK, BRIGHT, CLICK_TONE, CURVE, CUTOFF, DRIVE, HP, KICK_DECAY, METAL, OPEN_DECAY, Patch,
    RESONANCE, Wave,
};

/// Las frecuencias (Hz) de las seis cuadradas con `metal` = 1: las de los
/// seis osciladores del platillo y el charles de una caja de ritmos
/// analógica clásica (medidas en el circuito). No son armónicas entre sí:
/// sus armónicos impares se cruzan y, por el paso alto, dan el «tsss»
/// metálico.
pub const METAL_HZ: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

/// Nivel de salida: un golpe por defecto pica en unos -8 dBFS (un charles
/// va por debajo de la caja).
pub const LEVEL_OUT: f32 = 0.6;

/// Sus parámetros (los rangos y los valores por defecto).
pub const PARAMS: [PresetParam; 17] = with_common([
    param("metal", Target::Param(METAL), 0.25, 4.0, 1.0),
    param("hp", Target::Param(HP), 200.0, 18_000.0, 7000.0),
    param("bp", Target::Param(CLICK_TONE), 200.0, 16_000.0, 10_000.0),
    param("q", Target::Param(RESONANCE), 0.0, 1.0, 0.3),
    param("brillo", Target::Param(BRIGHT), 0.0, 1.0, 0.5),
    param("decay", Target::Param(KICK_DECAY), 10.0, 2000.0, 45.0),
    param(
        "decay_abierto",
        Target::Param(OPEN_DECAY),
        20.0,
        5000.0,
        400.0,
    ),
    param("ataque", Target::Param(ATTACK), 0.05, 20.0, 0.3),
    param("curva", Target::Param(CURVE), 0.0, 1.0, 0.0),
    param("drive", Target::Param(DRIVE), 0.0, 1.0, 0.0),
    param("cutoff", Target::Param(CUTOFF), 20.0, 20_000.0, 20_000.0),
]);

/// El parámetro del charles que se llama `name`.
pub fn param_named(name: &str) -> Option<&'static PresetParam> {
    PRESET.param(name)
}

/// Su onda no se elige (las cuadradas o el ruido, con `fuente`).
pub const WAVES: [Wave; 1] = [Wave::Sine];

/// El charles: con la nota en la raíz (C4), las frecuencias de
/// [`METAL_HZ`]; cada semitono más, un semitono más arriba.
pub const PRESET: Preset = Preset::new("hat", &WAVES, 60, &PARAMS, patch);

/// El charles con sus valores por defecto, con la raíz en `root`.
pub fn patch(root: f32) -> Patch {
    perc::patch(DrumKind::Hat, root, LEVEL_OUT, &PARAMS)
}

/// Los sonidos de partida (`fuente` es una palabra: la pone el script).
pub const SOUNDS: [Sound; 4] = [
    Sound {
        params: &PARAMS,
        name: "metal",
        summary: "cerrado y metálico, el de una caja de ritmos analógica",
        root: 60,
        values: &[
            ("metal", 1.0),
            ("hp", 7000.0),
            ("bp", 10_000.0),
            ("q", 0.3),
            ("brillo", 0.4),
            ("decay", 40.0),
            ("decay_abierto", 380.0),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "glitch",
        summary: "de ruido y muy corto, casi un clic: para redobles rápidos",
        root: 60,
        values: &[
            ("hp", 9000.0),
            ("bp", 12_000.0),
            ("q", 0.2),
            ("brillo", 0.8),
            ("decay", 12.0),
            ("decay_abierto", 120.0),
            ("ataque", 0.05),
            ("curva", 0.6),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "abierto",
        summary: "abierto y largo (cada golpe, sin {open}), con la curva que se sostiene",
        root: 60,
        values: &[
            ("metal", 1.1),
            ("hp", 6000.0),
            ("bp", 9000.0),
            ("q", 0.35),
            ("brillo", 0.5),
            ("decay", 600.0),
            ("decay_abierto", 900.0),
            ("curva", 0.3),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "brillante",
        summary: "brillante y saturado, al doble para que no pliegue",
        root: 60,
        values: &[
            ("metal", 1.6),
            ("hp", 8000.0),
            ("bp", 13_000.0),
            ("q", 0.5),
            ("brillo", 0.8),
            ("decay", 55.0),
            ("decay_abierto", 450.0),
            ("drive", 0.7),
            ("quality", 2.0),
        ],
    },
];

/// El sonido de partida que se llama `name`.
pub fn sound(name: &str) -> Option<&'static Sound> {
    SOUNDS.iter().find(|s| s.name == name)
}

/// Las fuentes de un sonido de partida que no es metálico: el script la
/// pone con el sonido (lo que escriba en `fuente` manda).
pub fn sound_source(name: &str) -> Option<super::perc::Source> {
    match name {
        "glitch" => Some(super::perc::Source::Noise),
        _ => None,
    }
}
