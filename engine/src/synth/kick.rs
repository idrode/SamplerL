//! «kick»: un bombo sintetizado, monofónico y barato. Un seno (con algo de
//! triangular si se pide, `body`) cuya frecuencia cae de `sweep` a la nota
//! en `sweep_t` ms (la fase se acumula muestra a muestra desde la
//! frecuencia de cada una: el barrido no descoloca la onda), con el volumen
//! que sube en un instante, se sostiene `tail` ms y cae 60 dB en `decay`
//! ms; un click de ruido filtrado encima (`click`, `click_t`,
//! `click_tone`); la saturación (`drive`, al doble con `quality = 2`), un
//! paso alto fijo contra la continua, un paso bajo (`cutoff`), `level` y
//! `pan`. Cada golpe empieza en la misma fase (`phase`) y corta el anterior
//! con un fundido corto (`choke`). Ver [`super::Kick`]. Es solo una forma
//! de llenar un [`Patch`] del núcleo ([`PRESET`]).

use super::preset::{Preset, PresetParam, Target, defaults};
use super::{
    Accent, BODY, CLICK, CLICK_TIME, CLICK_TONE, CUTOFF, DRIVE, FilterMode, GLIDE, KICK_CHOKE_MS,
    KICK_DECAY, Kick, LEVEL, PAN, Patch, SWEEP, SWEEP_CURVE, SWEEP_TIME, TAIL, Wave,
};
use crate::Adsr;

/// Nivel de salida: un golpe sin accent ni click pica en unos -4,4 dBFS
/// (un seno con el volumen entero) y con accent, en unos -1,5.
pub const LEVEL_OUT: f32 = 0.6;

/// Sus parámetros (los rangos y los valores por defecto).
pub const PARAMS: [PresetParam; 17] = [
    PresetParam {
        name: "sweep",
        target: Target::Param(SWEEP),
        scale: 1.0,
        min: 20.0,
        max: 2000.0,
        default: 240.0,
    },
    PresetParam {
        name: "sweep_t",
        target: Target::Param(SWEEP_TIME),
        scale: 1.0,
        min: 1.0,
        max: 1000.0,
        default: 45.0,
    },
    PresetParam {
        name: "sweep_curve",
        target: Target::Param(SWEEP_CURVE),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.6,
    },
    PresetParam {
        name: "decay",
        target: Target::Param(KICK_DECAY),
        scale: 1.0,
        min: 10.0,
        max: 5000.0,
        default: 320.0,
    },
    PresetParam {
        name: "tail",
        target: Target::Param(TAIL),
        scale: 1.0,
        min: 0.0,
        max: 5000.0,
        default: 0.0,
    },
    PresetParam {
        name: "click",
        target: Target::Param(CLICK),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.3,
    },
    PresetParam {
        name: "click_t",
        target: Target::Param(CLICK_TIME),
        scale: 1.0,
        min: 1.0,
        max: 8.0,
        default: 3.0,
    },
    PresetParam {
        name: "click_tone",
        target: Target::Param(CLICK_TONE),
        scale: 1.0,
        min: 200.0,
        max: 16_000.0,
        default: 3500.0,
    },
    PresetParam {
        name: "body",
        target: Target::Param(BODY),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "drive",
        target: Target::Param(DRIVE),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.2,
    },
    PresetParam {
        name: "cutoff",
        target: Target::Param(CUTOFF),
        scale: 1.0,
        min: 20.0,
        max: 20_000.0,
        default: 20_000.0,
    },
    PresetParam {
        name: "level",
        target: Target::Param(LEVEL),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 1.0,
    },
    PresetParam {
        name: "pan",
        target: Target::Param(PAN),
        scale: 1.0,
        min: -1.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "glide",
        target: Target::Param(GLIDE),
        scale: 1.0,
        min: 0.0,
        max: 1000.0,
        default: 60.0,
    },
    PresetParam {
        name: "phase",
        target: Target::Phase,
        scale: 1.0,
        min: 0.0,
        max: 360.0,
        default: 0.0,
    },
    PresetParam {
        name: "choke",
        target: Target::Choke,
        scale: 1.0,
        min: KICK_CHOKE_MS.0,
        max: KICK_CHOKE_MS.1,
        default: 1.5,
    },
    PresetParam {
        name: "quality",
        target: Target::Quality,
        scale: 1.0,
        min: 1.0,
        max: 2.0,
        default: 2.0,
    },
];

/// El parámetro del bombo que se llama `name`.
pub fn param(name: &str) -> Option<&'static PresetParam> {
    PRESET.param(name)
}

/// Su onda es el seno con la triangular de `body`: no se elige.
pub const WAVES: [Wave; 1] = [Wave::Sine];

/// El bombo: raíz por defecto en G1 (49 Hz, un bombo de techno).
pub const PRESET: Preset = Preset::new("kick", &WAVES, 31, &PARAMS, patch);

/// El bombo con sus valores por defecto, con la raíz en `root`.
pub fn patch(root: f32) -> Patch {
    let mut patch = Patch {
        wave: Wave::Sine,
        filter: FilterMode::Lowpass,
        unison: 1,
        voices: 1,
        mono: true,
        root,
        // No se usan: la envolvente del golpe sale de `decay` y `tail`.
        amp: Adsr {
            attack_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 0.0,
        },
        filter_env: Adsr {
            attack_ms: 0.0,
            decay_ms: 0.0,
            sustain: 0.0,
            release_ms: 0.0,
        },
        // El accent: un 40 % más fuerte (unos 3 dB).
        accent: Accent {
            gain: 0.4,
            octaves: 0.0,
            decay_ms: None,
            sweep_ms: 0.0,
        },
        seed: 0,
        level: LEVEL_OUT,
        zero_phase: true,
        sub_div: 2,
        sub_wave: Wave::Square,
        layers: None,
        analog: None,
        kick: Some(Kick::DEFAULT),
        params: super::PARAMS.map(|p| p.default),
        expr: [None; super::AXES],
    };
    patch.params[super::ACCENT] = 1.0;
    patch.params[super::RESONANCE] = 0.0;
    defaults(&mut patch, &PARAMS);
    patch
}
