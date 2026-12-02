//! «clap»: unas palmas sintetizadas, monofónicas. Ruido blanco por un paso
//! banda (`bp`, `q`) con `rafagas` ráfagas muy cortas, una cada
//! `separacion` ms, y una cola tras la última que cae 60 dB en `decay` ms;
//! la saturación, el paso alto fijo contra la continua, un paso bajo
//! (`cutoff`), `level` y `pan`. La nota sube el paso banda (un semitono
//! por semitono sobre la raíz). Ver [`super::perc`].

use super::perc::{self, DrumKind, param, with_common};
use super::preset::{Preset, PresetParam, Sound, Target};
use super::{BURSTS, CLICK_TONE, CUTOFF, DRIVE, KICK_DECAY, Patch, RESONANCE, SPACING, Wave};

/// Nivel de salida.
pub const LEVEL_OUT: f32 = 0.6;

/// Sus parámetros (los rangos y los valores por defecto).
pub const PARAMS: [PresetParam; 13] = with_common([
    param("rafagas", Target::Param(BURSTS), 1.0, 8.0, 4.0),
    param("separacion", Target::Param(SPACING), 1.0, 40.0, 10.0),
    param("decay", Target::Param(KICK_DECAY), 10.0, 2000.0, 220.0),
    param("bp", Target::Param(CLICK_TONE), 200.0, 16_000.0, 1100.0),
    param("q", Target::Param(RESONANCE), 0.0, 1.0, 0.45),
    param("drive", Target::Param(DRIVE), 0.0, 1.0, 0.1),
    param("cutoff", Target::Param(CUTOFF), 20.0, 20_000.0, 20_000.0),
]);

/// El parámetro de las palmas que se llama `name`.
pub fn param_named(name: &str) -> Option<&'static PresetParam> {
    PRESET.param(name)
}

/// Su onda no se elige (ruido).
pub const WAVES: [Wave; 1] = [Wave::Sine];

/// Las palmas: con la nota en la raíz (C4), el paso banda en `bp`.
pub const PRESET: Preset = Preset::new("clap", &WAVES, 60, &PARAMS, patch);

/// Las palmas con sus valores por defecto, con la raíz en `root`.
pub fn patch(root: f32) -> Patch {
    perc::patch(DrumKind::Clap, root, LEVEL_OUT, &PARAMS)
}

/// Los sonidos de partida.
pub const SOUNDS: [Sound; 4] = [
    Sound {
        params: &PARAMS,
        name: "clasica",
        summary: "cuatro ráfagas y una cola media: las de una caja de ritmos",
        root: 60,
        values: &[],
    },
    Sound {
        params: &PARAMS,
        name: "seca",
        summary: "tres ráfagas juntas y sin cola: un chasquido",
        root: 60,
        values: &[
            ("rafagas", 3.0),
            ("separacion", 6.0),
            ("decay", 60.0),
            ("bp", 1600.0),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "sala",
        summary: "ráfagas separadas y una cola larga, más grave",
        root: 60,
        values: &[
            ("rafagas", 4.0),
            ("separacion", 14.0),
            ("decay", 600.0),
            ("bp", 900.0),
            ("q", 0.3),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "dist",
        summary: "saturadas y estrechas, al doble para que no pliegue",
        root: 60,
        values: &[
            ("separacion", 8.0),
            ("decay", 180.0),
            ("bp", 1300.0),
            ("q", 0.7),
            ("drive", 0.85),
            ("quality", 2.0),
        ],
    },
];

/// El sonido de partida que se llama `name`.
pub fn sound(name: &str) -> Option<&'static Sound> {
    SOUNDS.iter().find(|s| s.name == name)
}
