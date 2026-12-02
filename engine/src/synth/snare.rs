//! «snare»: una caja sintetizada, monofónica y barata. El cuerpo son dos
//! senos (la nota y `ratio` veces la nota, con el nivel `cuerpo2`) cuyo
//! pitch cae `caida` semitonos en `caida_t` ms, cada uno con su
//! envolvente (el segundo cae antes); el chasquido, ruido blanco inclinado
//! (`tono_ruido`) por un paso alto o un paso banda (`snap_filtro`,
//! `snap_q`) con su envolvente (`snap`, `snap_decay`). `ruido` reparte
//! entre los dos; luego la saturación (`drive`, al doble con `quality =
//! 2`), el paso alto fijo contra la continua, un paso bajo (`cutoff`),
//! `level` y `pan`. Ver [`super::perc`].

use super::perc::{self, DrumKind, param, with_common};
use super::preset::{Preset, PresetParam, Sound, Target};
use super::{
    BODY, BODY2, CLICK, CLICK_TONE, CUTOFF, DRIVE, DROP, KICK_DECAY, NOISE_MIX, Patch, RATIO2,
    RESONANCE, SNAP_DECAY, SWEEP_TIME, TILT, Wave,
};

/// Nivel de salida: un golpe por defecto pica en unos -4 dBFS, como el
/// bombo.
pub const LEVEL_OUT: f32 = 0.45;

/// Sus parámetros (los rangos y los valores por defecto).
pub const PARAMS: [PresetParam; 20] = with_common([
    param("caida", Target::Param(DROP), 0.0, 24.0, 3.0),
    param("caida_t", Target::Param(SWEEP_TIME), 1.0, 200.0, 25.0),
    param("cuerpo", Target::Param(BODY), 0.0, 1.0, 0.7),
    param(
        "cuerpo_decay",
        Target::Param(KICK_DECAY),
        10.0,
        2000.0,
        110.0,
    ),
    param("ratio", Target::Param(RATIO2), 1.0, 4.0, 1.6),
    param("cuerpo2", Target::Param(BODY2), 0.0, 1.0, 0.5),
    param("snap", Target::Param(CLICK), 0.0, 1.0, 0.8),
    param("snap_decay", Target::Param(SNAP_DECAY), 5.0, 2000.0, 130.0),
    param(
        "snap_filtro",
        Target::Param(CLICK_TONE),
        200.0,
        16_000.0,
        1800.0,
    ),
    param("snap_q", Target::Param(RESONANCE), 0.0, 1.0, 0.2),
    param("ruido", Target::Param(NOISE_MIX), 0.0, 1.0, 0.5),
    param("tono_ruido", Target::Param(TILT), -1.0, 1.0, 0.2),
    param("drive", Target::Param(DRIVE), 0.0, 1.0, 0.15),
    param("cutoff", Target::Param(CUTOFF), 20.0, 20_000.0, 20_000.0),
]);

/// El parámetro de la caja que se llama `name`.
pub fn param_named(name: &str) -> Option<&'static PresetParam> {
    PRESET.param(name)
}

/// Su onda no se elige (dos senos y ruido).
pub const WAVES: [Wave; 1] = [Wave::Sine];

/// La caja: raíz por defecto en F#3 (185 Hz).
pub const PRESET: Preset = Preset::new("snare", &WAVES, 54, &PARAMS, patch);

/// La caja con sus valores por defecto, con la raíz en `root`.
pub fn patch(root: f32) -> Patch {
    perc::patch(DrumKind::Snare, root, LEVEL_OUT, &PARAMS)
}

/// Los sonidos de partida.
pub const SOUNDS: [Sound; 4] = [
    Sound {
        params: &PARAMS,
        name: "breakcore",
        summary: "seca y corta, con mucho chasquido: corta sobre un break a 170",
        root: 55,
        values: &[
            ("caida", 2.0),
            ("caida_t", 15.0),
            ("cuerpo", 0.6),
            ("cuerpo_decay", 70.0),
            ("snap", 0.9),
            ("snap_decay", 90.0),
            ("snap_filtro", 2500.0),
            ("ruido", 0.6),
            ("tono_ruido", 0.4),
            ("drive", 0.3),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "idm",
        summary: "con caída de tono marcada (un «pew» corto) y chasquido de banda",
        root: 57,
        values: &[
            ("caida", 12.0),
            ("caida_t", 60.0),
            ("cuerpo", 0.8),
            ("cuerpo_decay", 160.0),
            ("ratio", 2.3),
            ("snap", 0.6),
            ("snap_decay", 110.0),
            ("snap_filtro", 3200.0),
            ("snap_q", 0.5),
            ("ruido", 0.45),
            ("drive", 0.1),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "larga",
        summary: "ruido largo y brillante, poco cuerpo: una caja de sala",
        root: 52,
        values: &[
            ("caida", 1.0),
            ("cuerpo", 0.45),
            ("cuerpo_decay", 150.0),
            ("snap", 1.0),
            ("snap_decay", 450.0),
            ("snap_filtro", 4000.0),
            ("ruido", 0.7),
            ("tono_ruido", 0.7),
            ("drive", 0.05),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "dist",
        summary: "saturada al máximo, al doble para que no zumbe",
        root: 55,
        values: &[
            ("caida", 5.0),
            ("caida_t", 30.0),
            ("cuerpo", 0.9),
            ("cuerpo_decay", 140.0),
            ("snap", 0.9),
            ("snap_decay", 160.0),
            ("snap_filtro", 1500.0),
            ("ruido", 0.5),
            ("drive", 0.9),
            ("cutoff", 9000.0),
            ("quality", 2.0),
        ],
    },
];

/// El sonido de partida que se llama `name`.
pub fn sound(name: &str) -> Option<&'static Sound> {
    SOUNDS.iter().find(|s| s.name == name)
}
