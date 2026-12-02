//! «fm»: síntesis por modulación de fase, la de los FM digitales clásicos.
//! Cada operador es un seno ([`super::sin_cycles`], portable) cuya fase se
//! desplaza por la salida de los que lo modulan; las portadoras suenan.
//! Cada operador tiene su frecuencia (la de la nota por `ratio`, o fija en
//! Hz), su desafinación fina, su nivel (volumen de una portadora o índice
//! de modulación de un modulador) y su envolvente; uno tiene
//! realimentación (`fb`). Ver [`Fm`] y el camino de la voz en
//! `fm_voice.rs`. Es solo una forma de llenar un [`Patch`] del núcleo
//! ([`PRESET`]).

use super::preset::{Preset, PresetParam, Sound, Target, defaults};
use super::{
    Accent, CUTOFF, FEEDBACK, FilterMode, GLIDE, LEVEL, LFO_PITCH, LFO_RATE, OP_FINE, OP_LEVEL,
    PAN, Patch, Wave,
};
use crate::Adsr;

/// Operadores por voz.
pub const OPS: usize = 4;
/// Índice de modulación (radianes) de un modulador con `nivel` = 1.
pub const MAX_INDEX: f32 = 8.0;
/// Realimentación (radianes) con `fb` = 1.
pub const MAX_FEEDBACK: f32 = 1.6;
/// Rango del `ratio` de un operador.
pub const RATIO: (f32, f32) = (0.0625, 32.0);
/// Rango de la frecuencia fija de un operador (Hz); 0 es sin frecuencia
/// fija.
pub const FIXED_HZ: (f32, f32) = (1.0, 20_000.0);
/// Rango del retraso del vibrato (ms).
pub const MAX_VIB_DELAY_MS: f32 = 5000.0;

/// Un operador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Operator {
    /// Múltiplo de la frecuencia de la nota (enteros, armónico; con
    /// decimales, inarmónico).
    pub ratio: f32,
    /// Frecuencia fija en Hz (no sigue la nota), o la de la nota.
    pub fixed: Option<f32>,
    /// Su envolvente (de su nivel).
    pub env: Adsr,
    /// Sensibilidad a la velocidad (0: igual con cualquiera; 1: el nivel
    /// sigue la velocidad).
    pub vel: f32,
    /// Seguimiento de teclado del nivel: con 1, la mitad por cada octava
    /// por encima de C4 (y el doble por debajo, como mucho).
    pub key: f32,
}

impl Operator {
    pub const DEFAULT: Operator = Operator {
        ratio: 1.0,
        fixed: None,
        env: Adsr {
            attack_ms: 2.0,
            decay_ms: 400.0,
            sustain: 0.2,
            release_ms: 300.0,
        },
        vel: 0.0,
        key: 0.0,
    };
}

/// Un algoritmo: cuántos operadores usa, quién modula a quién, cuáles
/// suenan y cuál tiene la realimentación. Los operadores van del 1 (el
/// índice 0) al 4, y cada uno solo lo modulan los de número mayor (así se
/// calculan de arriba abajo en una sola pasada).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Algorithm {
    /// Su nombre en la guía.
    pub name: &'static str,
    pub ops: usize,
    /// Por operador, los que lo modulan (un bit por operador).
    pub mods: [u8; OPS],
    /// Las portadoras (un bit por operador).
    pub carriers: u8,
    /// El operador con realimentación.
    pub feedback: usize,
    /// El dibujo de la guía y la ayuda.
    pub drawing: &'static str,
}

/// Los algoritmos, por su número (desde 1). La realimentación va siempre en
/// el operador de número más alto.
pub const ALGORITHMS: &[Algorithm] = &[
    Algorithm {
        name: "dos en serie",
        ops: 2,
        mods: [0b0010, 0, 0, 0],
        carriers: 0b0001,
        feedback: 1,
        drawing: "2 → 1 →",
    },
    Algorithm {
        name: "cuatro en serie",
        ops: 4,
        mods: [0b0010, 0b0100, 0b1000, 0],
        carriers: 0b0001,
        feedback: 3,
        drawing: "4 → 3 → 2 → 1 →",
    },
    Algorithm {
        name: "rama",
        ops: 4,
        mods: [0b1010, 0b0100, 0, 0],
        carriers: 0b0001,
        feedback: 3,
        drawing: "3 → 2 ┐\n    4 ┴→ 1 →",
    },
    Algorithm {
        name: "tres a uno",
        ops: 4,
        mods: [0b1110, 0, 0, 0],
        carriers: 0b0001,
        feedback: 3,
        drawing: "2 ┐\n3 ┼→ 1 →\n4 ┘",
    },
    Algorithm {
        name: "dos pares",
        ops: 4,
        mods: [0b0010, 0, 0b1000, 0],
        carriers: 0b0101,
        feedback: 3,
        drawing: "2 → 1 →\n4 → 3 →",
    },
    Algorithm {
        name: "uno a tres",
        ops: 4,
        mods: [0b1000, 0b1000, 0b1000, 0],
        carriers: 0b0111,
        feedback: 3,
        drawing: "  ┌→ 1 →\n4 ┼→ 2 →\n  └→ 3 →",
    },
    Algorithm {
        name: "aditivo",
        ops: 4,
        mods: [0, 0, 0, 0],
        carriers: 0b1111,
        feedback: 3,
        drawing: "1 →\n2 →\n3 →\n4 →",
    },
];

/// La voz FM.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fm {
    pub ops: [Operator; OPS],
    /// Índice en [`ALGORITHMS`].
    pub algorithm: u8,
    /// Retraso del vibrato (ms): sube de 0 a su profundidad en este tiempo.
    pub vib_delay_ms: f32,
    /// 1: los operadores a la frecuencia del motor; 2: al doble y diezmados
    /// (pliega menos con índices altos y realimentación).
    pub quality: u8,
}

impl Fm {
    pub const DEFAULT: Fm = Fm {
        ops: [Operator::DEFAULT; OPS],
        algorithm: 0,
        vib_delay_ms: 0.0,
        quality: 2,
    };

    /// Su algoritmo.
    pub fn algorithm(&self) -> &'static Algorithm {
        &ALGORITHMS[(self.algorithm as usize).min(ALGORITHMS.len() - 1)]
    }

    /// Comprueba los rangos.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.algorithm as usize >= ALGORITHMS.len() {
            return Err("ese algoritmo no existe");
        }
        if !(1..=2).contains(&self.quality) {
            return Err("quality es 1 o 2");
        }
        if !(0.0..=MAX_VIB_DELAY_MS).contains(&self.vib_delay_ms) {
            return Err("vib_ret va de 0 a 5000 ms");
        }
        for op in &self.ops {
            if !(RATIO.0..=RATIO.1).contains(&op.ratio) {
                return Err("ratio va de 0,0625 a 32");
            }
            if op
                .fixed
                .is_some_and(|hz| !(FIXED_HZ.0..=FIXED_HZ.1).contains(&hz))
            {
                return Err("fijo va de 1 a 20000 Hz (o 0, sin frecuencia fija)");
            }
            if !((0.0..=1.0).contains(&op.vel) && (0.0..=1.0).contains(&op.key)) {
                return Err("vel y tecla van de 0 a 1");
            }
            let e = &op.env;
            let ms = 0.0..=crate::instrument::MAX_ENVELOPE_MS;
            if !(ms.contains(&e.attack_ms)
                && ms.contains(&e.decay_ms)
                && ms.contains(&e.release_ms)
                && (0.0..=1.0).contains(&e.sustain))
            {
                return Err("envolvente de un operador fuera de rango");
            }
        }
        Ok(())
    }
}

/// Nivel de salida: una portadora con nivel 1 pica en -6 dBFS.
pub const LEVEL_OUT: f32 = 0.5;

/// Sus parámetros: los globales y diez por operador (`ratio1`, `fino1`,
/// `fijo1`, `nivel1`, `a1`, `d1`, `s1`, `r1`, `vel1`, `tecla1`...). En Lua
/// van también en la tabla `ops`.
pub const PARAMS: [PresetParam; 51] = [
    PresetParam {
        name: "algoritmo",
        target: Target::Algorithm,
        scale: 1.0,
        min: 1.0,
        max: 7.0,
        default: 1.0,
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
        name: "fb",
        target: Target::Param(FEEDBACK),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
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
        name: "glide",
        target: Target::Param(GLIDE),
        scale: 1.0,
        min: 0.0,
        max: 2000.0,
        default: 0.0,
    },
    PresetParam {
        name: "voices",
        target: Target::Voices,
        scale: 1.0,
        min: 1.0,
        max: 8.0,
        default: 8.0,
    },
    PresetParam {
        name: "vib_hz",
        target: Target::Param(LFO_RATE),
        scale: 1.0,
        min: 0.05,
        max: 30.0,
        default: 5.0,
    },
    PresetParam {
        name: "vib_prof",
        target: Target::Param(LFO_PITCH),
        scale: 1.0,
        min: 0.0,
        max: 12.0,
        default: 0.0,
    },
    PresetParam {
        name: "quality",
        target: Target::Quality,
        scale: 1.0,
        min: 1.0,
        max: 2.0,
        default: 2.0,
    },
    PresetParam {
        name: "vib_ret",
        target: Target::VibDelay,
        scale: 1.0,
        min: 0.0,
        max: 5000.0,
        default: 0.0,
    },
    PresetParam {
        name: "ratio1",
        target: Target::OpRatio(0),
        scale: 1.0,
        min: RATIO.0,
        max: RATIO.1,
        default: 1.0,
    },
    PresetParam {
        name: "fino1",
        target: Target::Param(OP_FINE[0]),
        scale: 1.0,
        min: -100.0,
        max: 100.0,
        default: 0.0,
    },
    PresetParam {
        name: "fijo1",
        target: Target::OpFixed(0),
        scale: 1.0,
        min: 0.0,
        max: FIXED_HZ.1,
        default: 0.0,
    },
    PresetParam {
        name: "nivel1",
        target: Target::Param(OP_LEVEL[0]),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 1.0,
    },
    PresetParam {
        name: "a1",
        target: Target::OpAttack(0),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 2.0,
    },
    PresetParam {
        name: "d1",
        target: Target::OpDecay(0),
        scale: 1.0,
        min: 1.0,
        max: 10_000.0,
        default: 600.0,
    },
    PresetParam {
        name: "s1",
        target: Target::OpSustain(0),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.5,
    },
    PresetParam {
        name: "r1",
        target: Target::OpRelease(0),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 300.0,
    },
    PresetParam {
        name: "vel1",
        target: Target::OpVel(0),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 1.0,
    },
    PresetParam {
        name: "tecla1",
        target: Target::OpKey(0),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "ratio2",
        target: Target::OpRatio(1),
        scale: 1.0,
        min: RATIO.0,
        max: RATIO.1,
        default: 1.0,
    },
    PresetParam {
        name: "fino2",
        target: Target::Param(OP_FINE[1]),
        scale: 1.0,
        min: -100.0,
        max: 100.0,
        default: 0.0,
    },
    PresetParam {
        name: "fijo2",
        target: Target::OpFixed(1),
        scale: 1.0,
        min: 0.0,
        max: FIXED_HZ.1,
        default: 0.0,
    },
    PresetParam {
        name: "nivel2",
        target: Target::Param(OP_LEVEL[1]),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.35,
    },
    PresetParam {
        name: "a2",
        target: Target::OpAttack(1),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 2.0,
    },
    PresetParam {
        name: "d2",
        target: Target::OpDecay(1),
        scale: 1.0,
        min: 1.0,
        max: 10_000.0,
        default: 400.0,
    },
    PresetParam {
        name: "s2",
        target: Target::OpSustain(1),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.2,
    },
    PresetParam {
        name: "r2",
        target: Target::OpRelease(1),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 300.0,
    },
    PresetParam {
        name: "vel2",
        target: Target::OpVel(1),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "tecla2",
        target: Target::OpKey(1),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "ratio3",
        target: Target::OpRatio(2),
        scale: 1.0,
        min: RATIO.0,
        max: RATIO.1,
        default: 1.0,
    },
    PresetParam {
        name: "fino3",
        target: Target::Param(OP_FINE[2]),
        scale: 1.0,
        min: -100.0,
        max: 100.0,
        default: 0.0,
    },
    PresetParam {
        name: "fijo3",
        target: Target::OpFixed(2),
        scale: 1.0,
        min: 0.0,
        max: FIXED_HZ.1,
        default: 0.0,
    },
    PresetParam {
        name: "nivel3",
        target: Target::Param(OP_LEVEL[2]),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "a3",
        target: Target::OpAttack(2),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 2.0,
    },
    PresetParam {
        name: "d3",
        target: Target::OpDecay(2),
        scale: 1.0,
        min: 1.0,
        max: 10_000.0,
        default: 400.0,
    },
    PresetParam {
        name: "s3",
        target: Target::OpSustain(2),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.2,
    },
    PresetParam {
        name: "r3",
        target: Target::OpRelease(2),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 300.0,
    },
    PresetParam {
        name: "vel3",
        target: Target::OpVel(2),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "tecla3",
        target: Target::OpKey(2),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "ratio4",
        target: Target::OpRatio(3),
        scale: 1.0,
        min: RATIO.0,
        max: RATIO.1,
        default: 1.0,
    },
    PresetParam {
        name: "fino4",
        target: Target::Param(OP_FINE[3]),
        scale: 1.0,
        min: -100.0,
        max: 100.0,
        default: 0.0,
    },
    PresetParam {
        name: "fijo4",
        target: Target::OpFixed(3),
        scale: 1.0,
        min: 0.0,
        max: FIXED_HZ.1,
        default: 0.0,
    },
    PresetParam {
        name: "nivel4",
        target: Target::Param(OP_LEVEL[3]),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "a4",
        target: Target::OpAttack(3),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 2.0,
    },
    PresetParam {
        name: "d4",
        target: Target::OpDecay(3),
        scale: 1.0,
        min: 1.0,
        max: 10_000.0,
        default: 400.0,
    },
    PresetParam {
        name: "s4",
        target: Target::OpSustain(3),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.2,
    },
    PresetParam {
        name: "r4",
        target: Target::OpRelease(3),
        scale: 1.0,
        min: 0.0,
        max: 10_000.0,
        default: 300.0,
    },
    PresetParam {
        name: "vel4",
        target: Target::OpVel(3),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "tecla4",
        target: Target::OpKey(3),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
];

/// El parámetro del FM que se llama `name`.
pub fn param(name: &str) -> Option<&'static PresetParam> {
    PRESET.param(name)
}

/// Su onda es el seno de los operadores: no se elige.
pub const WAVES: [Wave; 1] = [Wave::Sine];

/// El FM: raíz por defecto en C3.
pub const PRESET: Preset = Preset::new("fm", &WAVES, 48, &PARAMS, patch);

/// El FM con sus valores por defecto, con la raíz en `root`.
pub fn patch(root: f32) -> Patch {
    let mut patch = Patch {
        wave: Wave::Sine,
        filter: FilterMode::Lowpass,
        unison: 1,
        voices: 8,
        mono: false,
        root,
        // No se usan: cada operador tiene la suya.
        amp: Adsr {
            attack_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 0.0,
        },
        filter_env: Adsr {
            attack_ms: 0.0,
            decay_ms: 0.0,
            sustain: 1.0,
            release_ms: 0.0,
        },
        // El accent: un 40 % más fuerte.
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
        kick: None,
        fm: Some(Fm::DEFAULT),
        drum: None,
        params: super::PARAMS.map(|p| p.default),
        expr: [None; super::AXES],
    };
    patch.params[super::ACCENT] = 1.0;
    patch.params[super::RESONANCE] = 0.0;
    defaults(&mut patch, &PARAMS);
    patch
}

/// Los sonidos de partida (`fm{ preset = "campana" }`).
pub const SOUNDS: [Sound; 6] = [
    Sound {
        params: &PARAMS,
        name: "piano_e",
        summary: "piano eléctrico: un golpe brillante que se suaviza (la envolvente del modulador) y más brillo al tocar fuerte",
        root: 48,
        values: &[
            ("ratio1", 1.0),
            ("nivel1", 1.0),
            ("a1", 1.0),
            ("d1", 1800.0),
            ("s1", 0.25),
            ("r1", 400.0),
            ("vel1", 0.8),
            ("tecla1", 0.2),
            ("ratio2", 1.0),
            ("nivel2", 0.35),
            ("a2", 1.0),
            ("d2", 600.0),
            ("s2", 0.1),
            ("r2", 400.0),
            ("vel2", 0.9),
            ("tecla2", 0.5),
            ("fb", 0.1),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "campana",
        summary: "campana: un modulador inarmónico (3,5) que se apaga despacio, y una cola larga",
        root: 60,
        values: &[
            ("ratio1", 1.0),
            ("nivel1", 1.0),
            ("a1", 1.0),
            ("d1", 4000.0),
            ("s1", 0.0),
            ("r1", 3000.0),
            ("vel1", 0.6),
            ("ratio2", 3.5),
            ("nivel2", 0.45),
            ("a2", 1.0),
            ("d2", 2500.0),
            ("s2", 0.0),
            ("r2", 2500.0),
            ("vel2", 0.5),
            ("tecla2", 0.3),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "metal",
        summary: "percusión metálica (un charles): frecuencias fijas que no siguen la nota, índice alto y realimentación",
        root: 60,
        values: &[
            ("fijo1", 8000.0),
            ("nivel1", 0.8),
            ("a1", 0.0),
            ("d1", 90.0),
            ("s1", 0.0),
            ("r1", 60.0),
            ("vel1", 1.0),
            ("fijo2", 11_730.0),
            ("nivel2", 1.0),
            ("a2", 0.0),
            ("d2", 120.0),
            ("s2", 0.0),
            ("r2", 80.0),
            ("fb", 0.7),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "marimba",
        summary: "marimba: un golpe de maza corto (el modulador en 4 que se apaga en 60 ms) sobre un tono que cae en medio segundo",
        root: 60,
        values: &[
            ("ratio1", 1.0),
            ("nivel1", 1.0),
            ("a1", 0.0),
            ("d1", 500.0),
            ("s1", 0.0),
            ("r1", 300.0),
            ("vel1", 0.8),
            ("ratio2", 4.0),
            ("nivel2", 0.3),
            ("a2", 0.0),
            ("d2", 60.0),
            ("s2", 0.0),
            ("r2", 60.0),
            ("vel2", 0.7),
            ("tecla2", 0.4),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "bajo",
        summary: "bajo FM metálico: mono con legato, el modulador en 1:1 con realimentación y un índice que cae",
        root: 36,
        values: &[
            ("voices", 1.0),
            ("glide", 40.0),
            ("ratio1", 1.0),
            ("nivel1", 1.0),
            ("a1", 1.0),
            ("d1", 400.0),
            ("s1", 0.6),
            ("r1", 120.0),
            ("vel1", 0.6),
            ("ratio2", 1.0),
            ("nivel2", 0.45),
            ("a2", 1.0),
            ("d2", 250.0),
            ("s2", 0.2),
            ("r2", 120.0),
            ("vel2", 0.6),
            ("fb", 0.35),
            ("cutoff", 5000.0),
        ],
    },
    Sound {
        params: &PARAMS,
        name: "pad",
        summary: "pad que evoluciona: dos pares (algoritmo 5) con los índices subiendo despacio, un par desafinado y vibrato que llega tarde",
        root: 48,
        values: &[
            ("algoritmo", 5.0),
            ("level", 0.6),
            ("ratio1", 1.0),
            ("nivel1", 0.7),
            ("a1", 800.0),
            ("d1", 3000.0),
            ("s1", 0.8),
            ("r1", 1500.0),
            ("ratio2", 2.0),
            ("nivel2", 0.4),
            ("a2", 2500.0),
            ("d2", 4000.0),
            ("s2", 0.3),
            ("r2", 2000.0),
            ("ratio3", 1.0),
            ("fino3", 7.0),
            ("nivel3", 0.6),
            ("a3", 1000.0),
            ("d3", 3000.0),
            ("s3", 0.8),
            ("r3", 1500.0),
            ("ratio4", 3.0),
            ("nivel4", 0.25),
            ("a4", 3000.0),
            ("d4", 5000.0),
            ("s4", 0.2),
            ("r4", 2000.0),
            ("fb", 0.1),
            ("vib_hz", 4.0),
            ("vib_prof", 0.08),
            ("vib_ret", 1500.0),
        ],
    },
];

/// El sonido de partida que se llama `name`.
pub fn sound(name: &str) -> Option<&'static Sound> {
    SOUNDS.iter().find(|s| s.name == name)
}
