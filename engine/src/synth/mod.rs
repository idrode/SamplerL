//! Síntesis: osciladores, filtros y envolventes en un banco de voces por
//! pista, sin samples. Es el núcleo común de los instrumentos sintéticos
//! (el primero, [`acid`]; luego vendrán pads, leads y wavetable): nada de
//! aquí es de un instrumento concreto.
//!
//! Un [`Patch`] dice cómo suena (forma de onda, unison, filtro,
//! envolventes, glide, accent) y va en el patrón como cualquier otra
//! configuración. El estado ([`Synth`]) vive en la pista del motor, con
//! todas sus voces reservadas al crearla: tocar no reserva memoria.
//!
//! Cada voz: osciladores (hasta [`MAX_UNISON`] desafinados, con
//! suboscilador una octava abajo y ruido) → filtro (con su envolvente) →
//! amplitud (con la suya) → saturación. Los parámetros continuos
//! ([`PARAMS`]) admiten curvas: el motor las evalúa cada
//! [`crate::engine::MOD_BLOCK`] frames, las suaviza (~5 ms) y cada voz las
//! interpola muestra a muestra, así que nada salta ni hace clic.
//!
//! Todo es determinista: la fase inicial de cada oscilador y el ruido
//! salen de [`Patch::seed`] y del número de la nota.

pub mod acid;
pub mod clap;
mod env;
mod filter;
pub mod fm;
mod fm_voice;
pub mod hat;
pub mod kick;
mod osc;
pub mod perc;
pub mod preset;
pub mod sh101;
pub mod snare;
pub mod sub;
pub mod subharm;
pub mod tom;

use crate::Adsr;
use crate::automation::{Curve, mix};
use env::{Env, Rates, Stage};
use filter::{Filter, soft, warp};
pub use osc::sin_cycles;
use osc::{Halfband, Noise, Osc};

/// Osciladores desafinados por voz como máximo (unison).
pub const MAX_UNISON: usize = 7;
/// Voces de un sintetizador como máximo.
pub const MAX_SYNTH_VOICES: usize = 8;
/// Ranuras de voz por pista: las que suenan y las robadas que hacen su
/// fundido (nunca faltan: como mucho suenan [`MAX_SYNTH_VOICES`]).
const POOL: usize = 2 * MAX_SYNTH_VOICES;
/// Fundido de una voz robada o cortada, en segundos (el de las voces de
/// los samples).
const KILL_SECONDS: f32 = 0.0015;
/// Lo más corto que dura un tramo de la envolvente de amplitud (evita
/// los clics), en ms.
const MIN_AMP_MS: f32 = 1.5;
/// Lo más corto de un tramo de la envolvente de filtro, en ms.
const MIN_FILTER_MS: f32 = 0.5;
/// La puerta del VCA de una voz analógica: se abre y se cierra con el
/// fundido mínimo, sin decay.
const GATE: Adsr = Adsr {
    attack_ms: MIN_AMP_MS,
    decay_ms: 0.0,
    sustain: 1.0,
    release_ms: 3.0,
};
/// `gate` de una nota que suena hasta su note off.
pub const HELD: u64 = u64::MAX;

/// Forma de onda de los osciladores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Saw,
    /// Pulso con el ancho de [`PW`].
    Square,
    Triangle,
    /// Pulso estrecho, alto un 25 % del periodo (el sub del SH-101), sin
    /// continua: vale 1,5 y -0,5.
    Pulse25,
}

impl Wave {
    pub const ALL: [Wave; 5] = [
        Wave::Sine,
        Wave::Saw,
        Wave::Square,
        Wave::Triangle,
        Wave::Pulse25,
    ];

    /// Nombre en el script.
    pub fn name(self) -> &'static str {
        match self {
            Wave::Sine => "sine",
            Wave::Saw => "saw",
            Wave::Square => "square",
            Wave::Triangle => "triangle",
            Wave::Pulse25 => "pulse25",
        }
    }

    pub fn from_name(name: &str) -> Option<Wave> {
        Wave::ALL.into_iter().find(|w| w.name() == name)
    }

    /// Fase (0 a 1) en la que la onda cruza el cero subiendo: donde empieza
    /// una nota de un patch con [`Patch::zero_phase`]. La cuadrada no lo
    /// cruza (salta): empieza en 0.
    pub fn zero_phase(self) -> f64 {
        match self {
            Wave::Sine | Wave::Square | Wave::Pulse25 => 0.0,
            Wave::Saw => 0.5,
            Wave::Triangle => 0.75,
        }
    }
}

/// Filtro de las voces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    /// Paso bajo de 12 dB/oct (variable de estado).
    Lowpass,
    Highpass,
    Bandpass,
    /// Paso bajo de 4 polos (24 dB/oct) con resonancia que llega a
    /// autooscilar y saturación interna.
    Ladder,
}

impl FilterMode {
    pub const ALL: [FilterMode; 4] = [
        FilterMode::Lowpass,
        FilterMode::Highpass,
        FilterMode::Bandpass,
        FilterMode::Ladder,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FilterMode::Lowpass => "lowpass",
            FilterMode::Highpass => "highpass",
            FilterMode::Bandpass => "bandpass",
            FilterMode::Ladder => "ladder",
        }
    }

    pub fn from_name(name: &str) -> Option<FilterMode> {
        FilterMode::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// Un parámetro continuo: nombre, rango, valor por defecto y si se
/// interpola en escala logarítmica (las frecuencias y los tiempos).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthParam {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub log: bool,
}

/// Corte del filtro (Hz).
pub const CUTOFF: usize = 0;
/// Resonancia (0 a 1; en el ladder, 1 autooscila).
pub const RESONANCE: usize = 1;
/// Cuánto abre la envolvente de filtro el corte, en octavas (negativo,
/// lo cierra).
pub const ENV_AMOUNT: usize = 2;
/// Decay de la envolvente de filtro (ms).
pub const FILTER_DECAY: usize = 3;
/// Saturación a la salida de la voz (0 sin ella, 1 la máxima).
pub const DRIVE: usize = 4;
/// Cuánto pesa el accent de un paso (0 nada, 1 todo lo de
/// [`Accent`]).
pub const ACCENT: usize = 5;
/// Tiempo del glide de las notas ligadas (ms).
pub const GLIDE: usize = 6;
/// Ancho de pulso de la cuadrada (0,5 es cuadrada).
pub const PW: usize = 7;
/// Desafinación del unison: los osciladores de los extremos, ± estos
/// cents.
pub const DETUNE: usize = 8;
/// Nivel del sub: una onda a la frecuencia del oscilador central dividida
/// por [`Patch::sub_div`], sacada de su fase (ver [`SubNote`]).
pub const SUB: usize = 9;
/// Nivel del ruido.
pub const NOISE: usize = 10;
/// Apertura estéreo del unison (0 en el centro, 1 los extremos a cada
/// lado).
pub const SPREAD: usize = 11;
/// Saturación de los osciladores antes del filtro (0 sin ella): añade
/// armónicos que el filtro deja pasar o no.
pub const PRE_DRIVE: usize = 12;
/// Pan del sub (-1 a 1, potencia constante).
pub const SUB_PAN: usize = 13;
/// Saturación de la suma de los osciladores y el sub, antes del filtro (0
/// sin ella; solo con el sub sonando).
pub const SUB_DRIVE: usize = 14;
/// Ataque de la envolvente de cada capa (ms): la que se redispara cada
/// 1/`rdiv` del compás.
pub const LAYER_ATTACK: usize = 15;
/// Decay de la envolvente de cada capa (ms), hasta 0.
pub const LAYER_DECAY: usize = 16;
/// Nivel de la sierra de una voz analógica ([`Patch::analog`]).
pub const SAW: usize = 17;
/// Nivel del pulso de una voz analógica (su ancho, [`PW`]).
pub const PULSE: usize = 18;
/// Seguimiento de teclado del corte en una voz analógica: con 1, el corte
/// sube una octava por octava de la nota sobre la raíz.
pub const KBD: usize = 19;
/// Compensación de la caída de graves del ladder de la voz analógica al
/// subir la resonancia (0 ninguna, como el original; 1 toda).
pub const RES_COMP: usize = 20;
/// Cuánto mueve el ancho de pulso de una voz analógica su fuente
/// ([`Analog::pwm`]): con 1, ±0,45.
pub const PWM_AMOUNT: usize = 21;
/// Velocidad del LFO de una voz analógica (Hz; sin [`Analog::lfo_sync`]).
pub const LFO_RATE: usize = 22;
/// Cuánto mueve el LFO la altura, en semitonos.
pub const LFO_PITCH: usize = 23;
/// Cuánto mueve el LFO el corte, en octavas.
pub const LFO_FILTER: usize = 24;
/// Deriva de afinación de una voz analógica (0 a 1; con 1, hasta ±
/// [`DRIFT_CENTS`]).
pub const DRIFT: usize = 25;
/// Bombo ([`Patch::kick`]): frecuencia (Hz) donde empieza el barrido de
/// pitch de cada golpe.
pub const SWEEP: usize = 26;
/// Bombo: lo que tarda el barrido en llegar a la nota (ms). Cada golpe lo
/// lee al nacer.
pub const SWEEP_TIME: usize = 27;
/// Bombo: curva del barrido (0 recta; 1, la caída más rápida al principio).
/// Cada golpe la lee al nacer.
pub const SWEEP_CURVE: usize = 28;
/// Bombo: lo que tarda el volumen en caer 60 dB tras el ataque y la cola
/// (ms).
pub const KICK_DECAY: usize = 29;
/// Bombo: lo que se sostiene el volumen entero antes del decay (ms). Cada
/// golpe lo lee al nacer.
pub const TAIL: usize = 30;
/// Bombo: nivel de la capa de click (ruido filtrado muy corto).
pub const CLICK: usize = 31;
/// Bombo: lo que dura el click (ms). Cada golpe lo lee al nacer.
pub const CLICK_TIME: usize = 32;
/// Bombo: centro del paso banda del click (Hz).
pub const CLICK_TONE: usize = 33;
/// Bombo: mezcla del seno con una triangular en fase (0 el seno solo).
pub const BODY: usize = 34;
/// Bombo y FM: nivel de salida (0 a 1).
pub const LEVEL: usize = 35;
/// Bombo y FM: pan (-1 a 1, potencia constante).
pub const PAN: usize = 36;
/// FM ([`Patch::fm`]): el nivel de cada operador (de 0 a 1): el volumen si
/// es portadora, el índice de modulación (por [`fm::MAX_INDEX`]) si
/// modula.
pub const OP_LEVEL: [usize; fm::OPS] = [37, 38, 39, 40];
/// FM: la desafinación fina de cada operador, en cents.
pub const OP_FINE: [usize; fm::OPS] = [41, 42, 43, 44];
/// FM: la realimentación del operador que la tiene (0 a 1, hasta
/// [`fm::MAX_FEEDBACK`] radianes).
pub const FEEDBACK: usize = 45;
/// Percusión ([`perc`]; la caja, el charles y las palmas también usan
/// [`KICK_DECAY`], [`SWEEP_TIME`], [`CLICK`], [`CLICK_TONE`],
/// [`RESONANCE`], [`BODY`], [`DRIVE`], [`CUTOFF`], [`LEVEL`] y [`PAN`]).
/// Caja: lo que cae el pitch del cuerpo al golpear (semitonos).
pub const DROP: usize = 46;
/// Caja: la frecuencia del segundo seno frente a la del primero.
pub const RATIO2: usize = 47;
/// Caja: el nivel del segundo seno (de 0 a 1, sobre el del primero).
pub const BODY2: usize = 48;
/// Caja: el reparto entre el cuerpo y el ruido (0, solo cuerpo; 1, solo
/// ruido; 0,5, los dos enteros).
pub const NOISE_MIX: usize = 49;
/// Caja: la inclinación del ruido (de -1, oscuro, a 1, brillante).
pub const TILT: usize = 50;
/// Caja: lo que tarda el chasquido en caer 60 dB (ms).
pub const SNAP_DECAY: usize = 51;
/// Charles: escala de las frecuencias del generador metálico.
pub const METAL: usize = 52;
/// Charles: corte del paso alto (Hz).
pub const HP: usize = 53;
/// Charles: el reparto entre lo que sale del paso alto (1, brillante) y
/// lo que sale además del paso banda (0, centrado).
pub const BRIGHT: usize = 54;
/// Charles: lo que tarda el abierto en caer 60 dB (ms).
pub const OPEN_DECAY: usize = 55;
/// Charles: el ataque (ms).
pub const ATTACK: usize = 56;
/// Charles: la forma de la caída (0, exponencial; 1, se sostiene y cae
/// al final).
pub const CURVE: usize = 57;
/// Palmas: cuántas ráfagas (de 1 a 8, entero).
pub const BURSTS: usize = 58;
/// Palmas: cada cuántos ms empieza una ráfaga.
pub const SPACING: usize = 59;
/// Parámetros continuos.
pub const PARAM_COUNT: usize = 60;
/// La deriva con [`DRIFT`] = 1, en cents.
pub const DRIFT_CENTS: f32 = 10.0;
/// Divisor del sub como mucho.
pub const MAX_SUB_DIV: u8 = 16;

/// Los parámetros continuos, por su índice.
pub const PARAMS: [SynthParam; PARAM_COUNT] = [
    SynthParam {
        name: "cutoff",
        min: 20.0,
        max: 20_000.0,
        default: 2000.0,
        log: true,
    },
    SynthParam {
        name: "resonance",
        min: 0.0,
        max: 1.0,
        default: 0.2,
        log: false,
    },
    SynthParam {
        name: "env_amount",
        min: -8.0,
        max: 8.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "filter_decay",
        min: 1.0,
        max: 10_000.0,
        default: 300.0,
        log: true,
    },
    SynthParam {
        name: "drive",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "accent",
        min: 0.0,
        max: 1.0,
        default: 0.5,
        log: false,
    },
    SynthParam {
        name: "glide",
        min: 0.0,
        max: 2000.0,
        default: 60.0,
        log: false,
    },
    SynthParam {
        name: "pw",
        min: 0.05,
        max: 0.95,
        default: 0.5,
        log: false,
    },
    SynthParam {
        name: "detune",
        min: 0.0,
        max: 100.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "sub",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "noise",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "spread",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "pre_drive",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "sub_pan",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "sub_drive",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "layer_attack",
        min: 0.5,
        max: 2000.0,
        default: 2.0,
        log: true,
    },
    SynthParam {
        name: "layer_decay",
        min: 10.0,
        max: 10_000.0,
        default: 800.0,
        log: true,
    },
    SynthParam {
        name: "saw",
        min: 0.0,
        max: 1.0,
        default: 1.0,
        log: false,
    },
    SynthParam {
        name: "pulse",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "kbd",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "res_comp",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "pwm_amount",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "lfo_rate",
        min: 0.05,
        max: 30.0,
        default: 5.0,
        log: true,
    },
    SynthParam {
        name: "lfo_pitch",
        min: 0.0,
        max: 12.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "lfo_filter",
        min: 0.0,
        max: 4.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "drift",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "sweep",
        min: 20.0,
        max: 2000.0,
        default: 240.0,
        log: true,
    },
    SynthParam {
        name: "sweep_t",
        min: 1.0,
        max: 1000.0,
        default: 45.0,
        log: true,
    },
    SynthParam {
        name: "sweep_curve",
        min: 0.0,
        max: 1.0,
        default: 0.6,
        log: false,
    },
    SynthParam {
        name: "decay",
        min: 10.0,
        max: 5000.0,
        default: 320.0,
        log: true,
    },
    SynthParam {
        name: "tail",
        min: 0.0,
        max: 5000.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "click",
        min: 0.0,
        max: 1.0,
        default: 0.3,
        log: false,
    },
    SynthParam {
        name: "click_t",
        min: 1.0,
        max: 8.0,
        default: 3.0,
        log: false,
    },
    SynthParam {
        name: "click_tone",
        min: 200.0,
        max: 16_000.0,
        default: 3500.0,
        log: true,
    },
    SynthParam {
        name: "body",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "level",
        min: 0.0,
        max: 1.0,
        default: 1.0,
        log: false,
    },
    SynthParam {
        name: "pan",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "nivel1",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "nivel2",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "nivel3",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "nivel4",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "fino1",
        min: -100.0,
        max: 100.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "fino2",
        min: -100.0,
        max: 100.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "fino3",
        min: -100.0,
        max: 100.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "fino4",
        min: -100.0,
        max: 100.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "fb",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "caida",
        min: 0.0,
        max: 24.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "ratio2",
        min: 1.0,
        max: 4.0,
        default: 1.6,
        log: false,
    },
    SynthParam {
        name: "cuerpo2",
        min: 0.0,
        max: 1.0,
        default: 0.5,
        log: false,
    },
    SynthParam {
        name: "ruido",
        min: 0.0,
        max: 1.0,
        default: 0.5,
        log: false,
    },
    SynthParam {
        name: "tono_ruido",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "snap_decay",
        min: 5.0,
        max: 2000.0,
        default: 140.0,
        log: true,
    },
    SynthParam {
        name: "metal",
        min: 0.25,
        max: 4.0,
        default: 1.0,
        log: true,
    },
    SynthParam {
        name: "hp",
        min: 200.0,
        max: 18_000.0,
        default: 7000.0,
        log: true,
    },
    SynthParam {
        name: "brillo",
        min: 0.0,
        max: 1.0,
        default: 0.5,
        log: false,
    },
    SynthParam {
        name: "decay_abierto",
        min: 20.0,
        max: 5000.0,
        default: 400.0,
        log: true,
    },
    SynthParam {
        name: "ataque",
        min: 0.05,
        max: 20.0,
        default: 0.3,
        log: true,
    },
    SynthParam {
        name: "curva",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        log: false,
    },
    SynthParam {
        name: "rafagas",
        min: 1.0,
        max: 8.0,
        default: 4.0,
        log: false,
    },
    SynthParam {
        name: "separacion",
        min: 1.0,
        max: 40.0,
        default: 10.0,
        log: false,
    },
];

/// Lo que un paso cambia del sub de su nota (`{sub=0.5,sub_div=3}`): cada
/// cosa que se da manda sobre la del patch mientras suena esa nota.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SubNote {
    pub level: Option<f32>,
    pub div: Option<u8>,
    pub wave: Option<Wave>,
    pub pan: Option<f32>,
    pub drive: Option<f32>,
}

/// Formas de onda del sub.
pub const SUB_WAVES: [Wave; 4] = [Wave::Square, Wave::Triangle, Wave::Sine, Wave::Pulse25];

/// Capas de un patch de capas ([`Patch::layers`], el del `subharm`): los
/// dos osciladores principales y dos subs de cada uno.
pub const LAYERS: usize = 6;
/// De qué oscilador principal sale cada capa (los dos primeros son ellos
/// mismos): `o1`, `o2`, `s1` y `s2` de `o1`, `s3` y `s4` de `o2`.
pub const LAYER_PARENT: [usize; LAYERS] = [0, 1, 0, 0, 1, 1];
/// Nombre de cada capa en el script.
pub const LAYER_NAMES: [&str; LAYERS] = ["o1", "o2", "s1", "s2", "s3", "s4"];

/// Una capa: su divisor de frecuencia (el de la nota en los osciladores
/// principales; el de su oscilador en los subs), su divisor rítmico (la
/// capa vuelve a sonar cada 1/`rdiv` del compás), su pan (potencia
/// constante) y su nivel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub div: u8,
    pub rdiv: u8,
    pub pan: f32,
    pub level: f32,
}

impl Layer {
    pub const fn new(div: u8, level: f32) -> Layer {
        Layer {
            div,
            rdiv: 1,
            pan: 0.0,
            level,
        }
    }

    /// Comprueba los rangos.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=MAX_SUB_DIV).contains(&self.div) {
            return Err("div de una capa va de 1 a 16");
        }
        if !(1..=MAX_SUB_DIV).contains(&self.rdiv) {
            return Err("rdiv de una capa va de 1 a 16");
        }
        if !(-1.0..=1.0).contains(&self.pan) {
            return Err("pan de una capa va de -1 a 1");
        }
        if !(0.0..=1.0).contains(&self.level) {
            return Err("level de una capa va de 0 a 1");
        }
        Ok(())
    }
}

impl SubNote {
    /// Comprueba los rangos (los de [`PARAMS`] y [`MAX_SUB_DIV`]).
    pub fn validate(&self) -> Result<(), &'static str> {
        let within = |v: Option<f32>, i: usize| {
            v.is_none_or(|v| (PARAMS[i].min..=PARAMS[i].max).contains(&v))
        };
        if !within(self.level, SUB) || !within(self.drive, SUB_DRIVE) {
            return Err("sub y sub_drive van de 0 a 1");
        }
        if !within(self.pan, SUB_PAN) {
            return Err("sub_pan va de -1 a 1");
        }
        if self.div.is_some_and(|d| !(1..=MAX_SUB_DIV).contains(&d)) {
            return Err("sub_div va de 1 a 16");
        }
        if self.wave.is_some_and(|w| !SUB_WAVES.contains(&w)) {
            return Err("sub_wave es square, tri, sine o pulse25");
        }
        Ok(())
    }
}

/// Ganancias izquierda y derecha de un pan de potencia constante (-1 a
/// 1): en el centro, 1 en cada canal; a un lado, √2 en ese y 0 en el otro.
#[inline]
pub(crate) fn constant_power(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (
        std::f32::consts::SQRT_2 * angle.cos(),
        std::f32::consts::SQRT_2 * angle.sin(),
    )
}

/// Portamento de una voz analógica: nunca, siempre (también entre notas
/// separadas, desde la anterior) o solo en las ligadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlideMode {
    Off,
    On,
    Auto,
}

impl GlideMode {
    pub const ALL: [GlideMode; 3] = [GlideMode::Off, GlideMode::On, GlideMode::Auto];

    pub fn name(self) -> &'static str {
        match self {
            GlideMode::Off => "off",
            GlideMode::On => "on",
            GlideMode::Auto => "auto",
        }
    }

    pub fn from_name(name: &str) -> Option<GlideMode> {
        GlideMode::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// Qué abre el VCA de una voz analógica: la envolvente (la misma que mueve
/// el filtro) o la puerta de la nota (abierta mientras suena, con un
/// fundido mínimo contra los clics).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaMode {
    Env,
    Gate,
}

impl VcaMode {
    pub const ALL: [VcaMode; 2] = [VcaMode::Env, VcaMode::Gate];

    pub fn name(self) -> &'static str {
        match self {
            VcaMode::Env => "env",
            VcaMode::Gate => "gate",
        }
    }

    pub fn from_name(name: &str) -> Option<VcaMode> {
        VcaMode::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// Qué mueve el ancho de pulso de una voz analógica: nada (el de [`PW`]),
/// el LFO o la envolvente, con [`PWM_AMOUNT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PwmSource {
    Manual,
    Lfo,
    Env,
}

impl PwmSource {
    pub const ALL: [PwmSource; 3] = [PwmSource::Manual, PwmSource::Lfo, PwmSource::Env];

    pub fn name(self) -> &'static str {
        match self {
            PwmSource::Manual => "manual",
            PwmSource::Lfo => "lfo",
            PwmSource::Env => "env",
        }
    }

    pub fn from_name(name: &str) -> Option<PwmSource> {
        PwmSource::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// Forma del LFO de una voz analógica: triangular, cuadrada o un valor al
/// azar en cada ciclo (sample & hold).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWave {
    Tri,
    Square,
    Random,
}

impl LfoWave {
    pub const ALL: [LfoWave; 3] = [LfoWave::Tri, LfoWave::Square, LfoWave::Random];

    pub fn name(self) -> &'static str {
        match self {
            LfoWave::Tri => "tri",
            LfoWave::Square => "square",
            LfoWave::Random => "random",
        }
    }

    pub fn from_name(name: &str) -> Option<LfoWave> {
        LfoWave::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// Ciclos del LFO por compás con [`Analog::lfo_sync`], como mucho.
pub const MAX_LFO_SYNC: u8 = 16;

/// Voz analógica (la del `sh101`): un oscilador con la sierra y el pulso
/// sumados ([`SAW`], [`PULSE`]), el bloque sub y ruido, por un paso bajo de
/// 4 polos, con una sola envolvente para el filtro y el VCA (la de
/// amplitud, [`Patch::amp`]). Monofónica con prioridad a la última nota:
/// una nota que empieza con otra tecla aún pulsada (o con slide) se liga,
/// sin volver a disparar la envolvente; al soltarla, vuelve a la que siga
/// pulsada.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Analog {
    pub glide: GlideMode,
    pub vca: VcaMode,
    /// Paso alto tras el filtro: 0 apagado, 1 a 3 los cortes de
    /// [`HPF_HZ`].
    pub hpf: u8,
    /// Sobremuestreo del filtro: 1, a la frecuencia del motor (tras el
    /// diezmado de los osciladores); 2, al doble, antes del diezmado.
    pub quality: u8,
    pub pwm: PwmSource,
    pub lfo_wave: LfoWave,
    /// 0: el LFO va a [`LFO_RATE`]; n: da n ciclos por compás, en fase con
    /// él (aritmética entera sobre el reloj del compás; parado, sobre un
    /// compás que empieza con la voz).
    pub lfo_sync: u8,
}

impl Analog {
    pub const DEFAULT: Analog = Analog {
        glide: GlideMode::Off,
        vca: VcaMode::Env,
        hpf: 0,
        quality: 2,
        pwm: PwmSource::Manual,
        lfo_wave: LfoWave::Tri,
        lfo_sync: 0,
    };

    /// Comprueba los rangos.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.hpf as usize > HPF_HZ.len() {
            return Err("hpf va de 0 a 3");
        }
        if !(1..=2).contains(&self.quality) {
            return Err("quality es 1 o 2");
        }
        if self.lfo_sync > MAX_LFO_SYNC {
            return Err("lfo_sync va de 0 a 16");
        }
        Ok(())
    }
}

/// Voz de bombo (la del `kick`): un seno (o con algo de triangular,
/// [`BODY`]) con la fase acumulada desde la frecuencia de cada muestra, que
/// cae de [`SWEEP`] a la nota en [`SWEEP_TIME`]; el volumen sube en
/// [`KICK_ATTACK_MS`], se sostiene [`TAIL`] y cae 60 dB en [`KICK_DECAY`];
/// encima, un click de ruido por un paso banda ([`CLICK`]); y después la
/// saturación ([`DRIVE`]), un paso alto fijo contra la continua
/// ([`KICK_DC_HZ`]), un paso bajo ([`CUTOFF`]), el nivel y el pan.
/// Monofónica: un golpe nuevo corta el que suena con un fundido de
/// `choke_ms` (la voz vieja se apaga en otra ranura mientras la nueva
/// empieza desde cero, así todos los golpes iguales dan la misma onda); con
/// slide (`/`), el golpe se liga: la nota se desliza en [`GLIDE`] sin
/// volver a atacar. Suena entero aunque el paso sea corto: el gate del
/// patrón no lo corta (solo suelta la modulación por golpe) y soltar una
/// tecla en vivo acaba la cola.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kick {
    /// Fase (grados, de 0 a 360) en la que empieza cada golpe: 0 es el
    /// cruce por cero subiendo (sin clic); 90, el pico (un golpe seco).
    pub phase: f32,
    /// El fundido del golpe anterior al cortarlo (ms).
    pub choke_ms: f32,
    /// 1: todo a la frecuencia del motor; 2: el oscilador, el click y la
    /// saturación al doble y diezmados (pliega menos con mucho `drive`).
    pub quality: u8,
}

impl Kick {
    pub const DEFAULT: Kick = Kick {
        phase: 0.0,
        choke_ms: 1.5,
        quality: 2,
    };

    /// Comprueba los rangos.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(0.0..=360.0).contains(&self.phase) {
            return Err("phase va de 0 a 360 grados");
        }
        if !(KICK_CHOKE_MS.0..=KICK_CHOKE_MS.1).contains(&self.choke_ms) {
            return Err("choke va de 0,5 a 20 ms");
        }
        if !(1..=2).contains(&self.quality) {
            return Err("quality es 1 o 2");
        }
        Ok(())
    }
}

/// Lo que un paso cambia de su golpe en un bombo (`x{decay=120,sweep=400}`):
/// cada cosa que se da manda sobre la del patch (y su curva) en ese golpe.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KickNote {
    pub sweep: Option<f32>,
    pub sweep_t: Option<f32>,
    pub decay: Option<f32>,
    pub tail: Option<f32>,
    pub click: Option<f32>,
    pub cutoff: Option<f32>,
}

impl KickNote {
    /// Los campos con el parámetro del núcleo de cada uno.
    pub fn fields(&self) -> [(usize, Option<f32>); 6] {
        [
            (SWEEP, self.sweep),
            (SWEEP_TIME, self.sweep_t),
            (KICK_DECAY, self.decay),
            (TAIL, self.tail),
            (CLICK, self.click),
            (CUTOFF, self.cutoff),
        ]
    }

    /// Comprueba los rangos (los de sus parámetros).
    pub fn validate(&self) -> Result<(), &'static str> {
        for (k, value) in self.fields() {
            let p = &PARAMS[k];
            if value.is_some_and(|v| !(p.min..=p.max).contains(&v)) {
                return Err("lo que el paso cambia del bombo está fuera de rango");
            }
        }
        Ok(())
    }
}

/// Rango del fundido del choke del bombo (ms)./// Rango del fundido del choke del bombo (ms).
pub const KICK_CHOKE_MS: (f32, f32) = (0.5, 20.0);
/// Ataque del bombo (ms): lo justo para que un golpe que no empieza en el
/// cruce por cero (`phase`) no salte de golpe.
pub const KICK_ATTACK_MS: f32 = 0.3;
/// Corte del paso alto contra la continua del bombo, tras la saturación
/// (Hz; fijo).
pub const KICK_DC_HZ: f32 = 20.0;
/// Ganancia del ruido filtrado del click con `click` = 1 (el paso banda
/// deja pasar poco de un ruido blanco): pica más o menos como el golpe.
const CLICK_GAIN: f32 = 2.5;

/// Cortes del paso alto de la voz analógica ([`Analog::hpf`] 1 a 3), en
/// Hz: quita el retumbe, adelgaza o deja solo el cuerpo de arriba.
pub const HPF_HZ: [f32; 3] = [80.0, 180.0, 400.0];

/// Teclas pulsadas que recuerda una voz analógica (para volver a la
/// anterior al soltar la última).
const HELD_KEYS: usize = 16;

/// Una curva (o ninguna) por parámetro continuo.
pub type SynthCurves = [Option<Curve>; PARAM_COUNT];

/// Lo que hace el accent de un paso con [`ACCENT`] = 1 (con menos, la
/// parte proporcional).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accent {
    /// Amplitud de más: 1 la dobla.
    pub gain: f32,
    /// Octavas de más que abre la envolvente de filtro.
    pub octaves: f32,
    /// Decay de la envolvente de filtro de las notas con accent (ms);
    /// `None`, el de siempre.
    pub decay_ms: Option<f32>,
    /// Memoria del accent: lo que abre se suaviza con esta constante de
    /// tiempo (ms), así que varios accents seguidos se acumulan; 0, sin
    /// memoria.
    pub sweep_ms: f32,
}

impl Accent {
    pub const NONE: Accent = Accent {
        gain: 0.0,
        octaves: 0.0,
        decay_ms: None,
        sweep_ms: 0.0,
    };
}

/// Ejes de la expresión por nota (MPE y similares): cada nota que suena
/// en vivo lleva su valor de cada eje ([`Synth::note_mod`]).
pub const AXES: usize = 3;
/// Pitch bend de la nota, en semitonos (la interfaz aplica el rango del
/// controlador).
pub const BEND: usize = 0;
/// Presión de la nota (aftertouch por nota o del canal de la nota), de 0 a 1.
pub const PRESSURE: usize = 1;
/// Deslizar en vertical (CC74, «timbre» o «slide» en MPE), de 0 a 1.
pub const SLIDE: usize = 2;
/// Nombres de los ejes (los de `:mpe{}` en Lua).
pub const AXIS_NAMES: [&str; AXES] = ["bend", "pressure", "slide"];

/// Adónde va un eje de la expresión.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExprTarget {
    /// La altura de la nota, en semitonos.
    Pitch,
    /// El volumen de la nota: con `range` 1, la nota sigue el eje entero (en
    /// 0, calla); con menos, solo esa parte.
    Gain,
    /// Un parámetro continuo que la voz lee muestra a muestra
    /// ([`expressive`]): en octavas si es logarítmico (el corte), si no en
    /// sus unidades; siempre dentro de su rango.
    Param(usize),
}

/// Un eje asignado: adónde va, cuánto mueve el eje entero y con qué curva.
/// El eje se lee como `x`: la presión y el slide, de 0 a 1; el bend, sus
/// semitonos entre 12 (una octava de bend, `x` = 1). Lo que suma es
/// `range · signo(x) · |x|^curve`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExprMap {
    pub target: ExprTarget,
    pub range: f32,
    pub curve: f32,
}

/// Rango de la curva de un eje.
pub const EXPR_CURVE: std::ops::RangeInclusive<f32> = 0.1..=8.0;
/// Lo más que mueve un eje: semitonos (pitch), octavas (corte) o unidades.
pub const MAX_EXPR_RANGE: f32 = 48.0;

/// Si un parámetro admite expresión por nota: los que la voz lee muestra a
/// muestra (no los que se fijan por trozo: decay del filtro, glide,
/// desafinado, apertura y las envolventes de las capas).
pub fn expressive(param: usize) -> bool {
    param < PARAM_COUNT
        && !matches!(
            param,
            FILTER_DECAY
                | GLIDE
                | DETUNE
                | SPREAD
                | LAYER_ATTACK
                | LAYER_DECAY
                | SWEEP_TIME
                | SWEEP_CURVE
                | TAIL
                | CLICK_TIME
        )
}

impl ExprMap {
    /// Lo que suma con el eje en `value` (ver [`ExprMap`]).
    fn amount(&self, axis: usize, value: f32) -> f32 {
        let x = if axis == BEND { value / 12.0 } else { value };
        self.range * x.signum() * x.abs().powf(self.curve)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !(EXPR_CURVE.contains(&self.curve)
            && (-MAX_EXPR_RANGE..=MAX_EXPR_RANGE).contains(&self.range))
        {
            return Err("expresión por nota: rango o curva fuera de rango");
        }
        match self.target {
            ExprTarget::Param(k) if !expressive(k) => {
                Err("expresión por nota: ese parámetro no se mueve por nota")
            }
            ExprTarget::Gain if !(0.0..=1.0).contains(&self.range) => {
                Err("expresión por nota: el volumen va de 0 a 1")
            }
            _ => Ok(()),
        }
    }
}

/// Cómo suena un sintetizador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    pub wave: Wave,
    pub filter: FilterMode,
    /// Osciladores por voz (1 a [`MAX_UNISON`]).
    pub unison: u8,
    /// Voces a la vez (1 a [`MAX_SYNTH_VOICES`]); con todas ocupadas, la
    /// nota nueva roba la más antigua.
    pub voices: u8,
    /// Monofónico: una sola voz, que se reutiliza (los osciladores siguen
    /// su fase y las envolventes salen del nivel en que estén); las notas
    /// con slide se ligan (glide, sin volver a disparar las envolventes).
    pub mono: bool,
    /// Nota MIDI (con decimales) que suena con 0 semitonos.
    pub root: f32,
    /// Envolvente de amplitud.
    pub amp: Adsr,
    /// Envolvente de filtro (su decay es el parámetro [`FILTER_DECAY`]).
    pub filter_env: Adsr,
    pub accent: Accent,
    /// Semilla de las fases iniciales y del ruido.
    pub seed: u64,
    /// Ganancia de salida de cada voz (lineal, de 0 a 4): deja sitio al
    /// accent y a la resonancia (el volumen que se mueve es el de la
    /// pista).
    pub level: f32,
    /// Cada voz que empieza desde el silencio lo hace donde su onda cruza
    /// el cero subiendo ([`Wave::zero_phase`]), sin fase al azar: una nota
    /// grave no empieza con un salto (un golpe sordo).
    pub zero_phase: bool,
    /// Divisor de frecuencia del sub (1 a [`MAX_SUB_DIV`]) y su forma de
    /// onda (una de [`SUB_WAVES`]).
    pub sub_div: u8,
    pub sub_wave: Wave,
    /// Capas (el `subharm`): con ellas, cada voz toca dos osciladores
    /// principales (a la nota dividida por su `div`) y dos subs de cada uno
    /// (sacados de su fase como el sub, sin unison ni bloque sub), cada
    /// capa con su nivel y su pan. Ver [`Layer`].
    pub layers: Option<[Layer; LAYERS]>,
    /// Voz analógica (el `sh101`; ver [`Analog`]).
    pub analog: Option<Analog>,
    /// Voz de bombo (el `kick`; ver [`Kick`]).
    pub kick: Option<Kick>,
    /// Voz FM (el `fm`; ver [`fm::Fm`]).
    pub fm: Option<fm::Fm>,
    /// Voz de percusión (la caja, el charles, las palmas; ver
    /// [`perc::Drum`]).
    pub drum: Option<perc::Drum>,
    /// Valores de los parámetros continuos ([`PARAMS`]).
    pub params: [f32; PARAM_COUNT],
    /// La expresión por nota: adónde va cada eje ([`AXES`]); sin ninguno,
    /// las notas suenan como siempre.
    pub expr: [Option<ExprMap>; AXES],
}

impl Patch {
    /// Un sintetizador sencillo: sierra, paso bajo, una voz por nota, los
    /// parámetros por defecto.
    pub fn new() -> Patch {
        Patch {
            wave: Wave::Saw,
            filter: FilterMode::Lowpass,
            unison: 1,
            voices: 4,
            mono: false,
            root: 60.0,
            amp: Adsr {
                attack_ms: 2.0,
                decay_ms: 100.0,
                sustain: 1.0,
                release_ms: 100.0,
            },
            filter_env: Adsr {
                attack_ms: 1.0,
                decay_ms: 300.0,
                sustain: 0.0,
                release_ms: 300.0,
            },
            accent: Accent::NONE,
            seed: 0,
            level: 1.0,
            zero_phase: false,
            sub_div: 2,
            sub_wave: Wave::Square,
            layers: None,
            analog: None,
            kick: None,
            fm: None,
            drum: None,
            params: PARAMS.map(|p| p.default),
            expr: [None; AXES],
        }
    }

    pub fn with(mut self, param: usize, value: f32) -> Patch {
        self.params[param] = value;
        self
    }

    /// Comprueba los rangos.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=MAX_UNISON).contains(&(self.unison as usize)) {
            return Err("unison fuera de rango (1 a 7)");
        }
        if !(1..=MAX_SYNTH_VOICES).contains(&(self.voices as usize)) {
            return Err("voces del sintetizador fuera de rango (1 a 8)");
        }
        if !(0.0..=127.0).contains(&self.root) {
            return Err("raíz fuera de rango (0 a 127)");
        }
        if !(0.0..=4.0).contains(&self.level) {
            return Err("nivel de salida fuera de rango (0 a 4)");
        }
        SubNote {
            div: Some(self.sub_div),
            wave: Some(self.sub_wave),
            ..SubNote::default()
        }
        .validate()?;
        if let Some(layers) = &self.layers {
            for layer in layers {
                layer.validate()?;
            }
        }
        if let Some(analog) = &self.analog {
            if !self.mono || self.layers.is_some() {
                return Err("una voz analógica es mono y sin capas");
            }
            analog.validate()?;
        }
        if let Some(kick) = &self.kick {
            if !self.mono || self.layers.is_some() || self.analog.is_some() {
                return Err("un bombo es mono, sin capas ni voz analógica");
            }
            kick.validate()?;
        }
        if let Some(fm) = &self.fm {
            if self.layers.is_some() || self.analog.is_some() || self.kick.is_some() {
                return Err("una voz FM no tiene capas, ni voz analógica, ni es un bombo");
            }
            fm.validate()?;
        }
        if let Some(drum) = &self.drum {
            if !self.mono
                || self.layers.is_some()
                || self.analog.is_some()
                || self.kick.is_some()
                || self.fm.is_some()
            {
                return Err("una percusión es mono, sin capas ni otra voz");
            }
            drum.validate()?;
        }
        for (value, p) in self.params.iter().zip(&PARAMS) {
            if !(p.min..=p.max).contains(value) {
                return Err("parámetro del sintetizador fuera de rango");
            }
        }
        for map in self.expr.iter().flatten() {
            map.validate()?;
        }
        for env in [&self.amp, &self.filter_env] {
            let ms = 0.0..=crate::instrument::MAX_ENVELOPE_MS;
            if !(ms.contains(&env.attack_ms)
                && ms.contains(&env.decay_ms)
                && ms.contains(&env.release_ms)
                && (0.0..=1.0).contains(&env.sustain))
            {
                return Err("envolvente del sintetizador fuera de rango");
            }
        }
        let a = &self.accent;
        if !((0.0..=4.0).contains(&a.gain)
            && (0.0..=8.0).contains(&a.octaves)
            && (0.0..=10_000.0).contains(&a.sweep_ms)
            && a.decay_ms.is_none_or(|d| (1.0..=10_000.0).contains(&d)))
        {
            return Err("accent del sintetizador fuera de rango");
        }
        Ok(())
    }
}

impl Default for Patch {
    fn default() -> Self {
        Patch::new()
    }
}

/// Comprueba que cada curva cabe en el rango de su parámetro (y que es
/// una curva de la canción, no de un golpe).
pub fn check_curves(curves: &SynthCurves) -> Result<(), &'static str> {
    for (curve, p) in curves.iter().zip(&PARAMS) {
        let Some(curve) = curve else { continue };
        let (a, b) = curve.bounds();
        if ![a, b].iter().all(|v| (p.min..=p.max).contains(v)) {
            return Err("la curva se sale del rango del parámetro del sintetizador");
        }
        crate::automation::check_curve(curve)?;
    }
    Ok(())
}

/// Una nota para el sintetizador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteEvent {
    /// Nota MIDI con decimales (60 es el do central).
    pub pitch: f32,
    /// Volumen (lineal).
    pub gain: f32,
    pub accent: bool,
    /// Llega ligada desde la nota anterior: en un sintetizador mono que
    /// sigue sonando, glide sin volver a disparar las envolventes; si no,
    /// empieza en la altura de la anterior y se desliza.
    pub slide: bool,
    /// Frames hasta el release ([`HELD`]: hasta su note off).
    pub gate: u64,
    /// Tecla que la toca en vivo (su note off la suelta).
    pub key: Option<u8>,
    /// Lo que el paso cambia del sub.
    pub sub: SubNote,
    /// Su modulación por golpe (ver [`crate::modulation`]): empieza con la
    /// nota; ligada (legato), sigue la de la nota que ya sonaba.
    pub modu: Option<crate::modulation::ModVoice>,
    /// Lo que el paso cambia del golpe (solo en un bombo).
    pub kick: KickNote,
    /// Lo que el paso cambia del golpe (solo en una percusión).
    pub drum: perc::DrumNote,
}

impl NoteEvent {
    pub fn new(pitch: f32, gate: u64) -> NoteEvent {
        NoteEvent {
            pitch,
            gain: 1.0,
            accent: false,
            slide: false,
            gate,
            key: None,
            sub: SubNote::default(),
            modu: None,
            kick: KickNote::default(),
            drum: perc::DrumNote::default(),
        }
    }
}

/// Una voz.
#[derive(Debug, Clone, Copy)]
struct Voice {
    active: bool,
    born: u64,
    /// Orden de llegada entre todas las pistas (ver [`Synth::stamp`]).
    stamp: u64,
    key: Option<u8>,
    /// Altura que suena y a la que va (nota MIDI), y su frecuencia en
    /// ciclos por muestra.
    pitch: f32,
    target: f32,
    dt: f64,
    osc: [Osc; MAX_UNISON],
    /// Sub: los reinicios del oscilador central contados módulo su
    /// divisor (su fase es `(cuenta + fase del central) / divisor`), lo
    /// que cambia el paso y el nivel y el pan suavizados.
    sub_count: u32,
    sub_note: SubNote,
    sub_level: f32,
    sub_pan: f32,
    /// La voz sonaba en estéreo en la muestra anterior.
    was_stereo: bool,
    /// Capas: los reinicios contados de los subs (`s1` a `s4`) y el nivel
    /// y el pan de cada capa, suavizados.
    layer_count: [u32; LAYERS],
    layer_level: [f32; LAYERS],
    layer_pan: [f32; LAYERS],
    /// El ritmo de las capas: la envolvente de cada una, cuántas veces ha
    /// sonado en este compás y el frame (en el compás) en que vuelve a
    /// sonar; el compás que siguen (su inicio, o el número del virtual) y,
    /// con el transporte parado, la posición en el compás virtual que
    /// empieza con la nota. `layer_fresh`: la nota acaba de empezar.
    layer_env: [Env; LAYERS],
    layer_index: [u64; LAYERS],
    layer_next: [u64; LAYERS],
    layer_bar: u64,
    virtual_pos: u64,
    virtual_bar: u64,
    layer_fresh: bool,
    noise: Noise,
    /// El LFO de la voz analógica: su fase, su valor al azar (el del ciclo
    /// que suena), su generador y los frames desde que empezó la voz (el
    /// compás de `lfo_sync` con el transporte parado).
    lfo_phase: f64,
    lfo_held: f32,
    lfo_rng: Noise,
    lfo_frames: u64,
    /// La deriva: su generador, el valor (semitonos, sobre ±1) que sigue y
    /// el que tiene ahora, y las muestras hasta el siguiente.
    drift_rng: Noise,
    drift_to: f32,
    drift: f32,
    drift_left: u32,
    /// La altura que suena se ha movido de la nota (LFO o deriva) en la
    /// muestra anterior.
    bent: bool,
    /// Diezmado de los osciladores (van al doble de frecuencia de
    /// muestreo), por canal.
    down: [Halfband; 2],
    filter: [Filter; 2],
    amp: Env,
    fenv: Env,
    /// Volumen y accent (0 a 1) de la nota.
    gain: f32,
    accent: f32,
    /// Memoria del accent ([`Accent::sweep_ms`]).
    sweep: f32,
    /// Frames hasta el release ([`HELD`]: ninguno).
    gate: u64,
    /// Robada o cortada: frames que le quedan al fundido.
    killed: Option<u32>,
    /// La expresión de la nota: el valor de cada eje (suavizado) y al que
    /// va.
    expr: [f32; AXES],
    expr_goal: [f32; AXES],
    /// La nota acaba de empezar (no se ha ligado): su expresión inicial
    /// entra sin suavizar.
    expr_fresh: bool,
    /// La nota tiene expresión (una nota MIDI en vivo: ver
    /// [`Synth::set_expr`]); las demás (el patrón, los pads del teclado)
    /// suenan sin ella, aunque el patch asigne ejes.
    expressive: bool,
    /// Su modulación por golpe.
    modu: Option<crate::modulation::ModVoice>,
    /// Lo que dura el fundido de robo o corte que hace (frames).
    fade_len: u32,
    /// Bombo: frames desde el golpe; lo que cada golpe lee al nacer (el
    /// barrido en frames y su curva, la cola que le queda en frames y el
    /// click en frames), y si aún no lo ha leído.
    kick_t: u32,
    kick_fresh: bool,
    kick_sweep: f32,
    kick_curve: f32,
    kick_hold: u32,
    kick_click: f32,
    /// Lo que su paso cambia del golpe.
    kick_note: KickNote,
    /// FM: la envolvente de cada operador y las dos últimas salidas del
    /// que tiene realimentación.
    op_env: [Env; fm::OPS],
    fb_hist: [f32; 2],
    /// FM: frames desde la nota (el retraso del vibrato).
    fm_frames: u32,
    /// Percusión (ver [`perc::PercVoice`]).
    perc: perc::PercVoice,
}

impl Default for Voice {
    fn default() -> Self {
        Voice {
            active: false,
            born: 0,
            stamp: 0,
            key: None,
            pitch: 60.0,
            target: 60.0,
            dt: 0.0,
            osc: [Osc::default(); MAX_UNISON],
            sub_count: 0,
            sub_note: SubNote::default(),
            sub_level: 0.0,
            sub_pan: 0.0,
            was_stereo: false,
            layer_count: [0; LAYERS],
            layer_level: [0.0; LAYERS],
            layer_pan: [0.0; LAYERS],
            layer_env: [Env::default(); LAYERS],
            layer_index: [0; LAYERS],
            layer_next: [0; LAYERS],
            layer_bar: u64::MAX,
            virtual_pos: 0,
            virtual_bar: 0,
            layer_fresh: false,
            noise: Noise::new(0),
            lfo_phase: 0.0,
            lfo_held: 0.0,
            lfo_rng: Noise::new(0),
            lfo_frames: 0,
            drift_rng: Noise::new(0),
            drift_to: 0.0,
            drift: 0.0,
            drift_left: 0,
            bent: false,
            down: [Halfband::default(); 2],
            filter: [Filter::default(); 2],
            amp: Env::default(),
            fenv: Env::default(),
            gain: 0.0,
            accent: 0.0,
            sweep: 0.0,
            gate: HELD,
            killed: None,
            expr: [0.0; AXES],
            expr_goal: [0.0; AXES],
            expr_fresh: false,
            expressive: false,
            modu: None,
            fade_len: 1,
            kick_t: 0,
            kick_fresh: false,
            kick_sweep: 1.0,
            kick_curve: 0.0,
            kick_hold: 0,
            kick_click: 1.0,
            kick_note: KickNote::default(),
            op_env: [Env::default(); fm::OPS],
            fb_hist: [0.0; 2],
            fm_frames: 0,
            perc: perc::PercVoice::default(),
        }
    }
}

/// Ciclos por muestra de la nota MIDI `pitch`.
fn cycles(pitch: f32, sample_rate: f32) -> f64 {
    440.0 * ((pitch as f64 - 69.0) / 12.0).exp2() / sample_rate as f64
}

impl Voice {
    /// Suena (en su release o en el fundido de robo también).
    fn sounding(&self) -> bool {
        self.active
    }

    /// Cuenta como voz: suena y no está robada ni cortada.
    fn is_voice(&self) -> bool {
        self.active && self.killed.is_none()
    }

    /// Empieza desde el silencio: fases al azar (de la semilla), filtro
    /// vacío, envolventes desde 0.
    fn start(&mut self, patch: &Patch, born: u64, sample_rate: f32) {
        let mut rng = patch.seed ^ born.wrapping_mul(0x2545_f491_4f6c_dd1d);
        *self = Voice::default();
        for osc in &mut self.osc {
            osc.phase = osc::unit(&mut rng);
        }
        // Lo que antes era la fase del suboscilador: se sigue sacando del
        // azar para que las demás fases no cambien.
        let _ = osc::unit(&mut rng);
        if patch.zero_phase {
            for osc in &mut self.osc {
                osc.phase = patch.wave.zero_phase();
            }
        }
        // Las capas empiezan donde las pide el patch (sin subir desde 0:
        // la envolvente de amplitud ya sube).
        if let Some(layers) = &patch.layers {
            self.layer_level = layers.map(|l| l.level);
            self.layer_pan = layers.map(|l| l.pan);
        }
        self.noise = Noise::new(osc::splitmix(&mut rng));
        // Lo de la voz analógica, después: lo de antes no cambia.
        self.lfo_rng = Noise::new(osc::splitmix(&mut rng));
        self.drift_rng = Noise::new(osc::splitmix(&mut rng));
        self.lfo_held = self.lfo_rng.next();
        self.active = true;
        self.dt = cycles(self.pitch, sample_rate);
    }

    /// Dispara la nota en esta voz (nueva o reutilizada).
    fn play(&mut self, ev: &NoteEvent, born: u64, from: Option<f32>, sr: f32) {
        self.born = born;
        self.key = ev.key;
        self.target = ev.pitch;
        self.pitch = from.unwrap_or(ev.pitch);
        self.dt = cycles(self.pitch, sr);
        self.gain = ev.gain;
        self.accent = if ev.accent { 1.0 } else { 0.0 };
        self.gate = ev.gate;
        self.killed = None;
        self.sub_note = ev.sub;
        self.kick_note = ev.kick;
        // La expresión es de la nota: la nueva empieza sin ella (la de una
        // nota en vivo llega justo después, `Synth::set_expr`).
        self.expr = [0.0; AXES];
        self.expr_goal = [0.0; AXES];
        self.expr_fresh = true;
        self.expressive = false;
        self.modu = ev.modu;
        self.amp.trigger();
        self.fenv.trigger();
        for env in &mut self.op_env {
            env.trigger();
        }
        self.fm_frames = 0;
        // Las capas suenan con la nota y su compás virtual empieza aquí.
        self.layer_fresh = true;
        self.virtual_pos = 0;
        self.virtual_bar = self.virtual_bar.wrapping_add(1);
    }

    /// Liga la nota a la que suena: va a su altura con glide, con su gate
    /// y su volumen, sin volver a disparar las envolventes (la de amplitud
    /// vuelve a subir si estaba en su release).
    fn tie(&mut self, ev: &NoteEvent, born: u64) {
        self.born = born;
        self.key = ev.key;
        self.sub_note = ev.sub;
        // La expresión de la nota ligada va hacia la de la nueva (sin
        // saltar: se suaviza desde la que había).
        self.expr_goal = [0.0; AXES];
        self.expr_fresh = false;
        self.expressive = false;
        // Legato: la modulación de la nota que sonaba sigue (sin volver a
        // empezar); si no tenía, la de esta.
        if self.modu.is_none() {
            self.modu = ev.modu;
        }
        self.target = ev.pitch;
        self.gain = ev.gain;
        self.accent = if ev.accent { 1.0 } else { 0.0 };
        self.gate = ev.gate;
        if self.amp.stage == Stage::Release {
            self.amp.trigger();
        }
        if self.fenv.stage == Stage::Release {
            self.fenv.stage = Stage::Decay;
        }
        for env in &mut self.op_env {
            if env.stage == Stage::Release {
                env.trigger();
            }
        }
    }

    /// Empieza el release. La envolvente de filtro sin sustain sigue su
    /// decay hasta 0 sin mirar el gate (`free_filter`).
    fn release(&mut self, free_filter: bool) {
        if let Some(m) = &mut self.modu {
            m.release();
        }
        self.amp.release();
        if !(free_filter && self.fenv.stage == Stage::Decay) {
            self.fenv.release();
        }
        for env in &mut self.op_env {
            env.release();
        }
        self.gate = HELD;
    }

    fn kill(&mut self, fade: u32) {
        if self.killed.is_none() {
            self.killed = Some(fade);
            self.fade_len = fade.max(1);
        }
    }
}

/// Lo que una voz necesita de un bloque: los parámetros al principio y al
/// final (los interpola) y lo que se calcula una vez por bloque.
#[derive(Clone, Copy)]
struct Block<'a> {
    patch: &'a Patch,
    from: [f32; PARAM_COUNT],
    to: [f32; PARAM_COUNT],
    amp: Rates,
    fenv: Rates,
    /// Las notas con accent, con el decay de [`Accent::decay_ms`].
    fenv_accent: Rates,
    /// Coeficiente del glide (1: sin glide) y de la memoria del accent.
    glide: f32,
    sweep: f32,
    /// Multiplicador de frecuencia y pan (de -1 a 1) de cada oscilador.
    ratio: [f64; MAX_UNISON],
    pan: [f32; MAX_UNISON],
    stereo: bool,
    /// Coeficiente del suavizado por muestra del nivel y el pan del sub.
    smooth: f32,
    /// La envolvente de las capas, y su reloj: frame del transporte de la
    /// primera muestra del bloque, el compás que suena (en marcha) y lo que
    /// dura un compás (el virtual, parado).
    layer_rates: Rates,
    /// La puerta del VCA de una voz analógica con [`VcaMode::Gate`].
    gate: Rates,
    frame: u64,
    bar: Option<(u64, u64)>,
    bar_length: u64,
    sample_rate: f32,
    fade: u32,
    /// Con expresión por nota (solo entonces se miran los dos de abajo):
    /// los semitonos de bend y el factor de volumen de la voz, al principio
    /// y al final del bloque.
    expr: bool,
    bend: (f32, f32),
    gain: (f32, f32),
    /// Con modulación por golpe, el balance de la voz (de -1 a 1) al
    /// principio y al final del bloque.
    balance: (f32, f32),
    /// El coeficiente del paso alto contra la continua del bombo y del FM.
    kick_dc: f32,
    /// FM: los coeficientes de la envolvente de cada operador.
    fm_rates: [Rates; fm::OPS],
}

/// Coeficiente de un polo de `ms` (99 % del camino en ese tiempo); con 0,
/// salta.
fn follow(ms: f32, sample_rate: f32) -> f32 {
    if ms <= 0.0 {
        return 1.0;
    }
    1.0 - (-4.605_17 / (ms / 1000.0 * sample_rate)).exp()
}

impl Voice {
    /// El redisparo de las capas en la muestra `i` del bloque: cada una
    /// vuelve a sonar (su envolvente, desde su nivel) cada 1/`rdiv` del
    /// compás, en el frame `inicio + j·longitud/rdiv` (aritmética entera:
    /// sin deriva, y todas a la vez al empezar cada compás). Con el
    /// transporte parado, sobre un compás virtual que empieza con la nota.
    fn layer_rhythm(&mut self, layers: &[Layer; LAYERS], b: &Block, i: u64) {
        let (bar, pos, len) = match b.bar {
            Some((start, len)) => {
                let len = len.max(1);
                let frame = b.frame + i;
                let start = start + frame.saturating_sub(start) / len * len;
                (start, frame.saturating_sub(start), len)
            }
            None => {
                let len = b.bar_length.max(1);
                if self.virtual_pos >= len {
                    self.virtual_pos = 0;
                    self.virtual_bar = self.virtual_bar.wrapping_add(1);
                }
                let pos = self.virtual_pos;
                self.virtual_pos += 1;
                // Los compases virtuales, aparte de los del transporte.
                (u64::MAX - self.virtual_bar, pos, len)
            }
        };
        let next = |j: u64, rdiv: u64| (j + 1) * len / rdiv;
        if self.layer_fresh {
            // La nota: todas suenan ya y siguen la rejilla desde aquí.
            self.layer_fresh = false;
            self.layer_bar = bar;
            for (k, layer) in layers.iter().enumerate() {
                let rdiv = layer.rdiv.max(1) as u64;
                let j = pos * rdiv / len;
                self.layer_index[k] = j;
                self.layer_next[k] = next(j, rdiv);
                self.layer_env[k].trigger();
            }
            return;
        }
        if bar != self.layer_bar {
            // Compás nuevo: todas, en su marca 0.
            self.layer_bar = bar;
            for (k, layer) in layers.iter().enumerate() {
                self.layer_index[k] = 0;
                self.layer_next[k] = next(0, layer.rdiv.max(1) as u64);
                self.layer_env[k].trigger();
            }
            return;
        }
        for (k, layer) in layers.iter().enumerate() {
            if pos >= self.layer_next[k] {
                let rdiv = layer.rdiv.max(1) as u64;
                self.layer_index[k] += 1;
                self.layer_next[k] = next(self.layer_index[k], rdiv);
                self.layer_env[k].trigger();
            }
        }
    }

    /// Una muestra de salida de las capas (estéreo, ya diezmada): los dos
    /// osciladores principales a la nota dividida por su `div` y los subs
    /// de cada uno sacados de su fase, cada capa con su nivel y su pan
    /// (suavizados), al doble de la frecuencia de muestreo como siempre.
    fn layers_sample(&mut self, layers: &[Layer; LAYERS], wave: Wave, b: &Block) -> (f32, f32) {
        let mut gains = [(0.0f32, 0.0f32); LAYERS];
        for (i, layer) in layers.iter().enumerate() {
            let env = self.layer_env[i].next(&b.layer_rates);
            self.layer_level[i] += (layer.level - self.layer_level[i]) * b.smooth;
            self.layer_pan[i] += (layer.pan - self.layer_pan[i]) * b.smooth;
            if (layer.level - self.layer_level[i]).abs() < 1e-6 {
                self.layer_level[i] = layer.level;
            }
            if (layer.pan - self.layer_pan[i]).abs() < 1e-6 {
                self.layer_pan[i] = layer.pan;
            }
            let (gl, gr) = constant_power(self.layer_pan[i]);
            let level = self.layer_level[i] * env;
            gains[i] = (gl * level, gr * level);
        }
        let dt = 0.5 * self.dt;
        for _ in 0..2 {
            let (mut l, mut r) = (0.0f32, 0.0f32);
            let mut add = |y: f32, (gl, gr): (f32, f32)| {
                l += y * gl;
                r += y * gr;
            };
            for m in 0..2 {
                let main_dt = dt / layers[m].div.max(1) as f64;
                let at = self.osc[m].phase;
                // Los subs de este oscilador, de su fase de ahora.
                for i in (0..LAYERS).filter(|&i| i >= 2 && LAYER_PARENT[i] == m) {
                    let div = layers[i].div.max(1) as u32;
                    if self.layer_count[i] >= div {
                        self.layer_count[i] %= div;
                    }
                    if gains[i] != (0.0, 0.0) {
                        let phase = (self.layer_count[i] as f64 + at) / div as f64;
                        add(
                            osc::shape(wave, phase, main_dt / div as f64, 0.5) as f32,
                            gains[i],
                        );
                    }
                }
                let y = self.osc[m].next(wave, main_dt, 0.5);
                if gains[m] != (0.0, 0.0) {
                    add(y, gains[m]);
                }
                if self.osc[m].phase < at {
                    for i in (0..LAYERS).filter(|&i| i >= 2 && LAYER_PARENT[i] == m) {
                        let div = layers[i].div.max(1) as u32;
                        self.layer_count[i] = (self.layer_count[i] + 1) % div;
                    }
                }
            }
            self.down[0].push(l);
            self.down[1].push(r);
        }
        (self.down[0].output(), self.down[1].output())
    }
}

impl Voice {
    /// El nivel y el pan del sub hacia los del paso (o los del patch, `p`),
    /// suavizados: si suena, si se abre en estéreo y sus ganancias
    /// izquierda y derecha.
    #[inline]
    fn sub_gains(&mut self, p: &impl Fn(usize) -> f32, smooth: f32) -> (bool, bool, f32, f32) {
        let sub = &self.sub_note;
        let level_to = sub.level.unwrap_or_else(|| p(SUB));
        let pan_to = sub.pan.unwrap_or_else(|| p(SUB_PAN));
        self.sub_level += (level_to - self.sub_level) * smooth;
        self.sub_pan += (pan_to - self.sub_pan) * smooth;
        if (level_to - self.sub_level).abs() < 1e-6 {
            self.sub_level = level_to;
        }
        if (pan_to - self.sub_pan).abs() < 1e-6 {
            self.sub_pan = pan_to;
        }
        let sub_on = self.sub_level > 0.0 || level_to > 0.0;
        let sub_wide = sub_on && (self.sub_pan != 0.0 || pan_to != 0.0);
        let (sub_l, sub_r) = if sub_wide {
            let (gl, gr) = constant_power(self.sub_pan);
            (self.sub_level * gl, self.sub_level * gr)
        } else {
            (self.sub_level, self.sub_level)
        };
        (sub_on, sub_wide, sub_l, sub_r)
    }

    /// La muestra del sub (0 si no suena) del oscilador `center`, que
    /// estaba en la fase `at` antes de avanzar: sale de esa fase y de
    /// cuántas veces ha vuelto a empezar (módulo el divisor), siempre en
    /// fase con él, también con glide.
    #[inline]
    fn sub_tick(&mut self, center: usize, at: f64, div: u32, dt: f64, wave: Wave, on: bool) -> f32 {
        if self.sub_count >= div {
            self.sub_count %= div;
        }
        let y = if on {
            let phase = (self.sub_count as f64 + at) / div as f64;
            osc::shape(wave, phase, dt, 0.5) as f32
        } else {
            0.0
        };
        if self.osc[center].phase < at {
            self.sub_count = (self.sub_count + 1) % div;
        }
        y
    }

    /// Suma `frames` frames de la voz en `out` (estéreo entrelazado).
    fn render(&mut self, out: &mut [f32], b: &Block) {
        let patch = b.patch;
        if let Some(analog) = &patch.analog {
            self.render_analog(out, b, analog);
            return;
        }
        if let Some(kick) = &patch.kick {
            self.render_kick(out, b, kick);
            return;
        }
        if let Some(fm) = &patch.fm {
            self.render_fm(out, b, fm);
            return;
        }
        if let Some(drum) = &patch.drum {
            self.render_drum(out, b, drum);
            return;
        }
        let n = patch.unison as usize;
        let norm = 1.0 / (n as f32).sqrt();
        let frames = out.len() / 2;
        let step = 1.0 / frames as f32;
        let fenv_rates = if self.accent > 0.0 && patch.accent.decay_ms.is_some() {
            &b.fenv_accent
        } else {
            &b.fenv
        };
        let (log_from, log_to) = (b.from[CUTOFF].log2(), b.to[CUTOFF].log2());
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if !self.active {
                break;
            }
            let t = i as f32 * step;
            let p = |k: usize| b.from[k] + (b.to[k] - b.from[k]) * t;
            // Gate: al llegar a 0 empieza el release.
            if self.gate != HELD {
                if self.gate == 0 {
                    self.release(patch.filter_env.sustain == 0.0);
                } else {
                    self.gate -= 1;
                }
            }
            if self.pitch != self.target {
                self.pitch += (self.target - self.pitch) * b.glide;
                if (self.target - self.pitch).abs() < 1e-4 {
                    self.pitch = self.target;
                }
                self.dt = cycles(self.pitch, b.sample_rate);
            }
            if b.expr {
                // El bend de la nota, sobre la altura (con glide).
                let bend = b.bend.0 + (b.bend.1 - b.bend.0) * t;
                if bend != 0.0 || self.bent {
                    self.dt = cycles(self.pitch + bend, b.sample_rate);
                    self.bent = bend != 0.0;
                }
            }
            let (mut l, mut r, stereo, sub_on, sub) = match &patch.layers {
                Some(layers) => {
                    self.layer_rhythm(layers, b, i as u64);
                    let (l, r) = self.layers_sample(layers, patch.wave, b);
                    (l, r, true, false, SubNote::default())
                }
                None => {
                    let sub = self.sub_note;
                    let (sub_on, sub_wide, sub_l, sub_r) = self.sub_gains(&p, b.smooth);
                    let stereo = b.stereo || sub_wide;
                    if stereo && !self.was_stereo && !b.stereo {
                        // El pan del sub abre la voz: hasta aquí la derecha era la
                        // izquierda, así que su estado es el mismo.
                        self.down[1] = self.down[0];
                        self.filter[1] = self.filter[0];
                    }
                    self.was_stereo = stereo;
                    let div = sub.div.unwrap_or(patch.sub_div).max(1) as u32;
                    let sub_wave = sub.wave.unwrap_or(patch.sub_wave);
                    // Osciladores, al doble de la frecuencia de muestreo y
                    // diezmados: lo que queda del aliasing de PolyBLEP se pliega
                    // por encima de lo audible y el diezmado lo quita.
                    let pw = p(PW) as f64;
                    let noise = p(NOISE);
                    let dt = 0.5 * self.dt;
                    let center = n / 2;
                    for _ in 0..2 {
                        let (mut l, mut r) = (0.0f32, 0.0f32);
                        let at = self.osc[center].phase;
                        let sub_dt = dt * b.ratio[center] / div as f64;
                        for u in 0..n {
                            let y = self.osc[u].next(patch.wave, dt * b.ratio[u], pw);
                            if b.stereo {
                                l += y * (1.0 - b.pan[u]).min(1.0);
                                r += y * (1.0 + b.pan[u]).min(1.0);
                            } else {
                                l += y;
                            }
                        }
                        let sub_y = self.sub_tick(center, at, div, sub_dt, sub_wave, sub_on);
                        let mut extra = 0.0;
                        if noise > 0.0 {
                            extra += noise * self.noise.next();
                        }
                        // Sin sub, exactamente la suma de siempre.
                        let r = if b.stereo { r } else { l };
                        let (mut l, mut r) = (l * norm + extra, r * norm + extra);
                        if sub_on {
                            l += sub_y * sub_l;
                            r += sub_y * sub_r;
                        }
                        self.down[0].push(l);
                        if stereo {
                            self.down[1].push(r);
                        }
                    }
                    let l = self.down[0].output();
                    let r = if stereo { self.down[1].output() } else { l };
                    (l, r, stereo, sub_on, sub)
                }
            };
            let sub_drive = if sub_on {
                sub.drive.unwrap_or_else(|| p(SUB_DRIVE))
            } else {
                0.0
            };
            if sub_drive > 0.0 {
                let gain = 1.0 + 15.0 * sub_drive * sub_drive;
                let post = 1.0 / soft(gain);
                l = soft(gain * l) * post;
                r = soft(gain * r) * post;
            }
            let pre = p(PRE_DRIVE);
            if pre > 0.0 {
                let gain = 1.0 + 15.0 * pre * pre;
                let post = 1.0 / soft(gain);
                l = soft(gain * l) * post;
                r = soft(gain * r) * post;
            }
            // Filtro, con su envolvente y el accent (y su memoria).
            let fenv = self.fenv.next(fenv_rates);
            let accent = self.accent * p(ACCENT);
            self.sweep += (fenv * accent - self.sweep) * b.sweep;
            let octaves = log_from
                + (log_to - log_from) * t
                + p(ENV_AMOUNT) * fenv
                + patch.accent.octaves * self.sweep;
            let g = warp(octaves.exp2(), b.sample_rate);
            let res = p(RESONANCE);
            let mut level = self.amp.next(&b.amp) * self.gain * (1.0 + patch.accent.gain * accent);
            if b.expr {
                level *= b.gain.0 + (b.gain.1 - b.gain.0) * t;
            }
            let mut yl = self.filter[0].next(l, g, res, patch.filter);
            let mut yr = if stereo {
                self.filter[1].next(r, g, res, patch.filter)
            } else {
                yl
            };
            yl *= level;
            yr *= level;
            let drive = p(DRIVE);
            if drive > 0.0 {
                // Saturación con la ganancia de entrada en función de
                // `drive` y la salida normalizada (el pico sigue en 1).
                let pre = 1.0 + 15.0 * drive * drive;
                let post = 1.0 / soft(pre);
                yl = soft(pre * yl) * post;
                yr = soft(pre * yr) * post;
            }
            yl *= patch.level;
            yr *= patch.level;
            if b.expr && (b.balance.0 != 0.0 || b.balance.1 != 0.0) {
                let pan = (b.balance.0 + (b.balance.1 - b.balance.0) * t).clamp(-1.0, 1.0);
                yl *= (1.0 - pan).min(1.0);
                yr *= (1.0 + pan).min(1.0);
            }
            if let Some(left) = &mut self.killed {
                let k = *left as f32 / b.fade as f32;
                yl *= k;
                yr *= k;
                *left = left.saturating_sub(1);
                if *left == 0 {
                    self.active = false;
                }
            }
            frame[0] += yl;
            frame[1] += yr;
            if self.amp.is_idle() {
                self.active = false;
            }
        }
    }
}

impl Voice {
    /// El LFO de la voz analógica en la muestra `i` del bloque (-1 a 1), y
    /// avanza: libre a `rate` Hz o, con `lfo_sync`, n ciclos por compás
    /// sacados del frame en el compás con aritmética entera (sin deriva y
    /// en fase con él; parado, con el compás que empieza con la voz).
    fn lfo(&mut self, analog: &Analog, b: &Block, i: u64, rate: f32) -> f32 {
        let at = self.lfo_phase;
        self.lfo_phase = if analog.lfo_sync > 0 {
            let n = analog.lfo_sync as u64;
            let (pos, len) = match b.bar {
                Some((start, len)) => ((b.frame + i).saturating_sub(start), len.max(1)),
                None => (self.lfo_frames, b.bar_length.max(1)),
            };
            (pos % len * n % len) as f64 / len as f64
        } else {
            let next = at + rate as f64 / b.sample_rate as f64;
            next - next.floor()
        };
        self.lfo_frames += 1;
        if self.lfo_phase < at {
            // Ciclo nuevo: otro valor al azar.
            self.lfo_held = self.lfo_rng.next();
        }
        let t = self.lfo_phase as f32;
        match analog.lfo_wave {
            LfoWave::Tri => 1.0 - 4.0 * (t - 0.5).abs(),
            LfoWave::Square => {
                if t < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWave::Random => self.lfo_held,
        }
    }

    /// Avanza la deriva: un valor al azar (de -1 a 1) cada cuarto de
    /// segundo, al que la deriva se acerca despacio (un polo de ~0,4 s).
    fn drift_step(&mut self, sample_rate: f32) {
        if self.drift_left == 0 {
            self.drift_to = self.drift_rng.next();
            self.drift_left = (sample_rate / 4.0) as u32;
        }
        self.drift_left -= 1;
        self.drift += (self.drift_to - self.drift) * (2.5 / sample_rate);
    }

    /// Suma la voz analógica ([`Analog`]) en `out`: el oscilador (sierra
    /// y pulso de la misma fase), el sub y el ruido al doble de la
    /// frecuencia de muestreo y diezmados, el filtro y el VCA, con una sola
    /// envolvente para los dos.
    fn render_analog(&mut self, out: &mut [f32], b: &Block, analog: &Analog) {
        let patch = b.patch;
        let frames = out.len() / 2;
        let step = 1.0 / frames as f32;
        let (log_from, log_to) = (b.from[CUTOFF].log2(), b.to[CUTOFF].log2());
        let hp = match analog.hpf {
            0 => None,
            n => {
                let g = warp(HPF_HZ[n as usize - 1], b.sample_rate);
                Some(g / (1.0 + g))
            }
        };
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if !self.active {
                break;
            }
            let t = i as f32 * step;
            let p = |k: usize| b.from[k] + (b.to[k] - b.from[k]) * t;
            if self.gate != HELD {
                if self.gate == 0 {
                    self.release(false);
                } else {
                    self.gate -= 1;
                }
            }
            let moved = self.pitch != self.target;
            if moved {
                self.pitch += (self.target - self.pitch) * b.glide;
                if (self.target - self.pitch).abs() < 1e-4 {
                    self.pitch = self.target;
                }
            }
            let lfo = self.lfo(analog, b, i as u64, p(LFO_RATE));
            let drift = p(DRIFT);
            if drift > 0.0 {
                self.drift_step(b.sample_rate);
            }
            // La altura que suena: la nota (con glide), el LFO y la deriva.
            let lfo_pitch = p(LFO_PITCH);
            let expr_bend = if b.expr {
                b.bend.0 + (b.bend.1 - b.bend.0) * t
            } else {
                0.0
            };
            if moved || lfo_pitch > 0.0 || drift > 0.0 || self.bent || expr_bend != 0.0 {
                let bend = lfo_pitch * lfo + drift * DRIFT_CENTS / 100.0 * self.drift + expr_bend;
                self.dt = cycles(self.pitch + bend, b.sample_rate);
                self.bent = bend != 0.0;
            }
            let sub = self.sub_note;
            let (sub_on, stereo, sub_l, sub_r) = self.sub_gains(&p, b.smooth);
            if stereo && !self.was_stereo {
                // El pan del sub abre la voz: la derecha era la izquierda.
                self.down[1] = self.down[0];
                self.filter[1] = self.filter[0];
            }
            self.was_stereo = stereo;
            let div = sub.div.unwrap_or(patch.sub_div).max(1) as u32;
            let sub_wave = sub.wave.unwrap_or(patch.sub_wave);
            let sub_drive = if sub_on {
                sub.drive.unwrap_or_else(|| p(SUB_DRIVE))
            } else {
                0.0
            };
            // Una envolvente para el filtro y el VCA (o la puerta, que usa
            // el estado de la envolvente de filtro, aquí libre).
            let env = self.amp.next(&b.amp);
            let vca = match analog.vca {
                VcaMode::Env => env,
                VcaMode::Gate => self.fenv.next(&b.gate),
            };
            // El corte: el suyo, la envolvente y el teclado (desde la
            // raíz), como mucho el 45 % de la frecuencia de muestreo
            // también al doble (los dos modos afinan igual).
            let octaves = log_from
                + (log_to - log_from) * t
                + p(ENV_AMOUNT) * env
                + p(KBD) * (self.pitch - patch.root) / 12.0
                + p(LFO_FILTER) * lfo;
            let cutoff = octaves.exp2().min(0.45 * b.sample_rate);
            let (res, comp) = (p(RESONANCE), p(RES_COMP));
            // Con `quality` 2, el filtro va al doble, antes del diezmado:
            // lo que su saturación pliega queda por encima de lo audible.
            let twice = analog.quality == 2;
            let g = warp(cutoff, if twice { 2.0 } else { 1.0 } * b.sample_rate);
            let (saw, pulse, noise) = (p(SAW), p(PULSE), p(NOISE));
            let pwm = match analog.pwm {
                PwmSource::Manual => 0.0,
                PwmSource::Lfo => lfo,
                PwmSource::Env => env,
            };
            let pw = ((p(PW) + 0.45 * p(PWM_AMOUNT) * pwm) as f64).clamp(0.05, 0.95);
            let dt = 0.5 * self.dt;
            for _ in 0..2 {
                let at = self.osc[0].phase;
                let mut x = 0.0f32;
                if saw > 0.0 {
                    x += saw * osc::shape(Wave::Saw, at, dt, pw) as f32;
                }
                if pulse > 0.0 {
                    x += pulse * osc::shape(Wave::Square, at, dt, pw) as f32;
                }
                let next = at + dt;
                self.osc[0].phase = if next >= 1.0 { next - 1.0 } else { next };
                let sub_y = self.sub_tick(0, at, div, dt / div as f64, sub_wave, sub_on);
                if noise > 0.0 {
                    x += noise * self.noise.next();
                }
                let (mut l, mut r) = (x + sub_y * sub_l, x + sub_y * sub_r);
                if sub_drive > 0.0 {
                    let gain = 1.0 + 15.0 * sub_drive * sub_drive;
                    let post = 1.0 / soft(gain);
                    l = soft(gain * l) * post;
                    r = soft(gain * r) * post;
                }
                if twice {
                    l = self.filter[0].analog.next(l, g, res, comp);
                    if stereo {
                        r = self.filter[1].analog.next(r, g, res, comp);
                    }
                }
                self.down[0].push(l);
                if stereo {
                    self.down[1].push(r);
                }
            }
            let l = self.down[0].output();
            let r = if stereo { self.down[1].output() } else { l };
            let filter = |f: &mut Filter, x: f32| {
                let y = if twice {
                    x
                } else {
                    f.analog.next(x, g, res, comp)
                };
                match hp {
                    Some(big_g) => f.hp.next(y, big_g),
                    None => y,
                }
            };
            let mut yl = filter(&mut self.filter[0], l);
            let mut yr = if stereo {
                filter(&mut self.filter[1], r)
            } else {
                yl
            };
            let mut level = vca * self.gain * patch.level;
            if b.expr {
                level *= b.gain.0 + (b.gain.1 - b.gain.0) * t;
            }
            yl *= level;
            yr *= level;
            let drive = p(DRIVE);
            if drive > 0.0 {
                let pre = 1.0 + 15.0 * drive * drive;
                let post = 1.0 / soft(pre);
                yl = soft(pre * yl) * post;
                yr = soft(pre * yr) * post;
            }
            if b.expr && (b.balance.0 != 0.0 || b.balance.1 != 0.0) {
                let pan = (b.balance.0 + (b.balance.1 - b.balance.0) * t).clamp(-1.0, 1.0);
                yl *= (1.0 - pan).min(1.0);
                yr *= (1.0 + pan).min(1.0);
            }
            if let Some(left) = &mut self.killed {
                let k = *left as f32 / b.fade as f32;
                yl *= k;
                yr *= k;
                *left = left.saturating_sub(1);
                if *left == 0 {
                    self.active = false;
                }
            }
            frame[0] += yl;
            frame[1] += yr;
            let closed = match analog.vca {
                VcaMode::Env => self.amp.is_idle(),
                VcaMode::Gate => self.fenv.is_idle(),
            };
            if closed {
                self.active = false;
            }
        }
    }
}

impl Voice {
    /// Suma el bombo ([`Kick`]) en `out`.
    fn render_kick(&mut self, out: &mut [f32], b: &Block, kick: &Kick) {
        let patch = b.patch;
        let frames = out.len() / 2;
        let step = 1.0 / frames as f32;
        let sr = b.sample_rate;
        // Lo que el paso cambia del golpe manda sobre el patch y sus curvas.
        let note = self.kick_note;
        let (mut own_from, mut own_to) = (b.from, b.to);
        let mut own_amp = b.amp;
        let changed = note != KickNote::default();
        if changed {
            for (k, value) in note.fields() {
                if let Some(v) = value {
                    own_from[k] = v;
                    own_to[k] = v;
                }
            }
            if let Some(decay) = note.decay {
                own_amp = Rates::one_shot(KICK_ATTACK_MS, decay, sr);
            }
        }
        let (from, to, amp) = if changed {
            (&own_from, &own_to, &own_amp)
        } else {
            (&b.from, &b.to, &b.amp)
        };
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if !self.active {
                break;
            }
            let t = i as f32 * step;
            let p = |k: usize| from[k] + (to[k] - from[k]) * t;
            if self.kick_fresh {
                // Lo que el golpe lee al nacer.
                self.kick_fresh = false;
                self.kick_sweep = (p(SWEEP_TIME) / 1000.0 * sr).max(1.0);
                self.kick_curve = 12.0 * p(SWEEP_CURVE);
                self.kick_hold = (p(TAIL) / 1000.0 * sr) as u32;
                self.kick_click = (p(CLICK_TIME) / 1000.0 * sr).max(1.0);
            }
            // El gate del patrón no corta el golpe: solo suelta su
            // modulación.
            if self.gate != HELD {
                if self.gate == 0 {
                    if let Some(m) = &mut self.modu {
                        m.release();
                    }
                    self.gate = HELD;
                } else {
                    self.gate -= 1;
                }
            }
            if self.pitch != self.target {
                self.pitch += (self.target - self.pitch) * b.glide;
                if (self.target - self.pitch).abs() < 1e-4 {
                    self.pitch = self.target;
                }
            }
            let bend = if b.expr {
                b.bend.0 + (b.bend.1 - b.bend.0) * t
            } else {
                0.0
            };
            let end = 440.0 * ((self.pitch + bend - 69.0) / 12.0).exp2();
            // El barrido: de `sweep` a la nota en `sweep_t`, exponencial
            // con la curva (normalizada: llega justo al final).
            let u = self.kick_t as f32 / self.kick_sweep;
            let shape = perc::sweep_shape(u, self.kick_curve);
            let hz = (end + (p(SWEEP) - end) * shape).clamp(1.0, 0.45 * sr);
            self.kick_t = self.kick_t.saturating_add(1);
            // El volumen: ataque, la cola entera y el decay.
            let env = self.amp.next(amp);
            if self.amp.stage == Stage::Decay {
                if self.kick_hold > 0 {
                    self.kick_hold -= 1;
                } else {
                    self.amp.release();
                }
            }
            let body = p(BODY);
            // El click: ruido por un paso banda en `click_tone`, con una
            // ventana que cae como (1 − t/T)² en `click_t`.
            let click = if (self.kick_t as f32) <= self.kick_click {
                let w = 1.0 - (self.kick_t - 1) as f32 / self.kick_click;
                CLICK_GAIN * p(CLICK) * w * w
            } else {
                0.0
            };
            let accent = 1.0 + patch.accent.gain * p(ACCENT) * self.accent;
            let mut level = self.gain * accent * patch.level * p(LEVEL);
            if b.expr {
                level *= b.gain.0 + (b.gain.1 - b.gain.0) * t;
            }
            let drive = p(DRIVE);
            let (pre, post) = perc::drive_gains(drive);
            // Con `quality` 2, el oscilador, el click y la saturación van al
            // doble y se diezman (lo que la saturación pliega queda por
            // encima de lo audible).
            let twice = kick.quality == 2;
            let rate = if twice { 2.0 * sr } else { sr };
            let dt = hz as f64 / rate as f64;
            let click_g = warp(p(CLICK_TONE), rate);
            let mut x = 0.0;
            for _ in 0..if twice { 2 } else { 1 } {
                let at = self.osc[0].phase;
                let mut y = osc::shape(Wave::Sine, at, dt, 0.5) as f32;
                if body > 0.0 {
                    // La triangular en fase con el seno (cruza el cero
                    // subiendo en la misma fase).
                    let tri = osc::shape(Wave::Triangle, (at + 0.75).fract(), dt, 0.5) as f32;
                    y += (tri - y) * body;
                }
                let next = at + dt;
                self.osc[0].phase = next - next.floor();
                y *= env;
                if click > 0.0 {
                    let n = self.noise.next();
                    y += click * self.filter[1].next(n, click_g, 0.3, FilterMode::Bandpass);
                }
                if drive > 0.0 {
                    y = soft(pre * y) * post;
                }
                if twice {
                    self.down[0].push(y);
                } else {
                    x = y;
                }
            }
            if twice {
                x = self.down[0].output();
            }
            // Sin continua tras la saturación, y el paso bajo.
            x = self.filter[0].hp.next(x, b.kick_dc);
            let lp = warp(p(CUTOFF), sr);
            x = self.filter[0].next(x, lp, 0.0, FilterMode::Lowpass);
            let x = x * level;
            let (mut gl, mut gr) = constant_power(p(PAN));
            if b.expr && (b.balance.0 != 0.0 || b.balance.1 != 0.0) {
                let pan = (b.balance.0 + (b.balance.1 - b.balance.0) * t).clamp(-1.0, 1.0);
                gl *= (1.0 - pan).min(1.0);
                gr *= (1.0 + pan).min(1.0);
            }
            let (mut yl, mut yr) = (x * gl, x * gr);
            if let Some(left) = &mut self.killed {
                let k = *left as f32 / self.fade_len as f32;
                yl *= k;
                yr *= k;
                *left = left.saturating_sub(1);
                if *left == 0 {
                    self.active = false;
                }
            }
            frame[0] += yl;
            frame[1] += yr;
            if self.amp.is_idle() {
                self.active = false;
            }
        }
    }
}

/// Un sintetizador en una pista: sus voces y el valor de sus parámetros.
pub struct Synth {
    voices: [Voice; POOL],
    /// Notas tocadas (el orden de llegada; también siembra las fases).
    born: u64,
    /// Orden de llegada de la próxima voz entre todas las pistas: lo pone
    /// el motor antes de cada nota para robar la más antigua al llegar al
    /// límite de voces. No cambia el sonido.
    pub stamp: u64,
    sample_rate: f32,
    /// Valor (suavizado) de cada parámetro al final del último bloque.
    values: [f32; PARAM_COUNT],
    /// `values` vale (hay voces sonando desde entonces); si no, el
    /// siguiente bloque empieza ya en el destino.
    primed: bool,
    /// Altura de la última nota (para el slide de un polifónico).
    last_pitch: Option<f32>,
    /// Voz analógica: las teclas pulsadas (tecla y altura, la última al
    /// final) y cuántas.
    held: [(u8, f32); HELD_KEYS],
    held_len: usize,
}

/// Dónde está la canción al empezar un trozo (lo que siguen las curvas y
/// el redisparo de las capas).
#[derive(Debug, Clone, Copy)]
pub struct SongClock<'a> {
    pub steps: f64,
    pub seconds: f64,
    pub frames_per_step: f64,
    /// Frame del transporte al empezar el trozo.
    pub frame: u64,
    /// Con el transporte en marcha, el compás que suena: su primer frame y
    /// su longitud. Parado, `None`: las capas cuentan un compás virtual
    /// desde su nota.
    pub bar: Option<(u64, u64)>,
    /// Lo que dura un compás al tempo de ahora (el del compás virtual).
    pub bar_length: u64,
    /// Lo que miran las curvas (las macros).
    pub env: crate::automation::CurveEnv<'a>,
    /// Lo que mandan los mandos MIDI en este trozo, y la pista del motor
    /// del sintetizador (para saber cuáles son suyos; fuera del motor,
    /// ninguna).
    pub knobs: crate::knob::KnobLive,
    pub track: usize,
}

impl SongClock<'static> {
    /// Un reloj parado al principio (para tests y medidas), con compases de
    /// `bar_length` frames.
    pub fn stopped(frames_per_step: f64, bar_length: u64) -> SongClock<'static> {
        SongClock {
            steps: 0.0,
            seconds: 0.0,
            frames_per_step,
            frame: 0,
            bar: None,
            bar_length,
            env: crate::automation::CurveEnv::IDLE,
            knobs: crate::knob::KnobLive::default(),
            track: usize::MAX,
        }
    }
}

impl Synth {
    pub fn new(sample_rate: u32) -> Synth {
        osc::prepare();
        Synth {
            voices: [Voice::default(); POOL],
            born: 0,
            stamp: 0,
            sample_rate: sample_rate as f32,
            values: PARAMS.map(|p| p.default),
            primed: false,
            last_pitch: None,
            held: [(0, 0.0); HELD_KEYS],
            held_len: 0,
        }
    }

    /// Alguna voz suena (también en su release o su fundido).
    pub fn is_active(&self) -> bool {
        self.voices.iter().any(Voice::sounding)
    }

    /// Voces que cuentan (suenan y no están robadas).
    pub fn voices(&self) -> usize {
        self.voices.iter().filter(|v| v.is_voice()).count()
    }

    /// La voz que cuenta más antigua: su [`Synth::stamp`].
    pub fn oldest(&self) -> Option<u64> {
        self.voices
            .iter()
            .filter(|v| v.is_voice())
            .map(|v| v.stamp)
            .min()
    }

    /// Roba la voz que cuenta más antigua (fundido de robar).
    pub fn steal_oldest(&mut self) {
        let fade = self.fade();
        if let Some(v) = (0..POOL)
            .filter(|&v| self.voices[v].is_voice())
            .min_by_key(|&v| self.voices[v].stamp)
        {
            self.voices[v].kill(fade);
        }
    }

    /// Una nota con `patch` ocupa una voz más (no la de un monofónico
    /// que ya suena, que se reutiliza).
    pub fn needs_voice(&self, patch: &Patch) -> bool {
        !(patch.mono || patch.analog.is_some()) || self.voices() == 0
    }

    fn fade(&self) -> u32 {
        ((KILL_SECONDS * self.sample_rate) as u32).max(1)
    }

    /// Toca una nota con `patch` (ver [`Patch::mono`] y
    /// [`NoteEvent::slide`]). Devuelve el número de la nota (orden de
    /// llegada).
    pub fn note_on(&mut self, patch: &Patch, ev: NoteEvent) -> u64 {
        if let Some(analog) = &patch.analog {
            return self.analog_note_on(patch, analog, ev);
        }
        if let Some(kick) = &patch.kick {
            return self.kick_note_on(patch, kick, ev);
        }
        if let Some(drum) = &patch.drum {
            return self.drum_note_on(patch, drum, ev);
        }
        self.born += 1;
        let born = self.born;
        let sr = self.sample_rate;
        let fade = self.fade();
        // El slide de un polifónico sale de la altura de la nota anterior;
        // en un mono sin nada sonando, la nota empieza en la suya.
        let from = self.last_pitch.filter(|_| ev.slide && !patch.mono);
        self.last_pitch = Some(ev.pitch);
        if patch.mono {
            let current = (0..POOL).find(|&v| self.voices[v].is_voice());
            if let Some(v) = current {
                let voice = &mut self.voices[v];
                if ev.slide && !voice.amp.is_idle() {
                    voice.tie(&ev, born);
                } else {
                    // La misma voz vuelve a sonar: sin glide, las
                    // envolventes desde su nivel.
                    voice.play(&ev, born, None, sr);
                }
                return born;
            }
        } else {
            // Sin voz libre, se roba la más antigua (fundido aparte).
            while self.voices() >= patch.voices as usize {
                let oldest = (0..POOL)
                    .filter(|&v| self.voices[v].is_voice())
                    .min_by_key(|&v| self.voices[v].born)
                    .expect("hay voces sonando");
                self.voices[oldest].kill(fade);
            }
        }
        // Una ranura libre o, si no, la robada a la que menos fundido le
        // queda.
        let slot = (0..POOL)
            .find(|&v| !self.voices[v].active)
            .unwrap_or_else(|| {
                (0..POOL)
                    .filter(|&v| !self.voices[v].is_voice())
                    .min_by_key(|&v| self.voices[v].killed.unwrap_or(u32::MAX))
                    .unwrap_or(0)
            });
        let voice = &mut self.voices[slot];
        voice.start(patch, born, sr);
        voice.play(&ev, born, from, sr);
        voice.stamp = self.stamp;
        born
    }

    /// Quita la tecla `key` de las pulsadas; `true` si estaba.
    fn unhold(&mut self, key: u8) -> bool {
        let held = &mut self.held[..self.held_len];
        let Some(i) = held.iter().position(|&(k, _)| k == key) else {
            return false;
        };
        held.copy_within(i + 1.., i);
        self.held_len -= 1;
        true
    }

    /// Una nota en la voz analógica: con otra tecla aún pulsada o con
    /// slide, y la voz sonando, se liga (solo cambia la altura, con glide
    /// en `on` y `auto`); si no, vuelve a disparar la envolvente desde su
    /// nivel (con glide desde la nota anterior solo en `on`).
    fn analog_note_on(&mut self, patch: &Patch, analog: &Analog, ev: NoteEvent) -> u64 {
        self.born += 1;
        let born = self.born;
        let sr = self.sample_rate;
        let mut other_held = false;
        if let Some(key) = ev.key {
            self.unhold(key);
            other_held = self.held_len > 0;
            if self.held_len == HELD_KEYS {
                // Sin sitio, se olvida la más antigua.
                self.held.copy_within(1.., 0);
                self.held_len -= 1;
            }
            self.held[self.held_len] = (key, ev.pitch);
            self.held_len += 1;
        }
        let last = self.last_pitch;
        self.last_pitch = Some(ev.pitch);
        let current = (0..POOL).find(|&v| self.voices[v].is_voice());
        if let Some(v) = current {
            let voice = &mut self.voices[v];
            // Ligada: la anterior aún no se ha soltado.
            let held = !matches!(voice.amp.stage, Stage::Idle | Stage::Release);
            if held && (ev.slide || other_held) {
                voice.tie(&ev, born);
                if analog.glide == GlideMode::Off {
                    voice.pitch = voice.target;
                    voice.dt = cycles(voice.pitch, sr);
                }
            } else {
                let from = (analog.glide == GlideMode::On).then_some(voice.pitch);
                voice.play(&ev, born, from, sr);
            }
            return born;
        }
        let slot = (0..POOL)
            .find(|&v| !self.voices[v].active)
            .unwrap_or_else(|| {
                (0..POOL)
                    .filter(|&v| !self.voices[v].is_voice())
                    .min_by_key(|&v| self.voices[v].killed.unwrap_or(u32::MAX))
                    .unwrap_or(0)
            });
        let from = last.filter(|_| analog.glide == GlideMode::On);
        let voice = &mut self.voices[slot];
        voice.start(patch, born, sr);
        voice.play(&ev, born, from, sr);
        voice.stamp = self.stamp;
        born
    }

    /// Un golpe del bombo: con slide (`/`) y el anterior sonando, se liga
    /// (la nota se desliza en `glide`, sin volver a atacar); si no, corta el
    /// que suena con el fundido de `choke_ms` y empieza en otra ranura desde
    /// cero: la fase en `phase`, el ruido del click con la misma semilla y
    /// los filtros vacíos (todos los golpes iguales dan la misma onda).
    fn kick_note_on(&mut self, patch: &Patch, kick: &Kick, ev: NoteEvent) -> u64 {
        let Some((slot, born)) = self.hit_slot(patch, kick.choke_ms, &ev) else {
            return self.born;
        };
        let voice = &mut self.voices[slot];
        voice.osc[0].phase = (kick.phase as f64 / 360.0).rem_euclid(1.0);
        let mut seed = patch.seed;
        voice.noise = Noise::new(osc::splitmix(&mut seed));
        voice.kick_t = 0;
        voice.kick_fresh = true;
        voice.kick_note = ev.kick;
        born
    }

    /// Un golpe de percusión ([`perc::Drum`]), como el del bombo: con
    /// slide y el anterior sonando, se liga; si no, corta el que suena con
    /// el fundido de `choke_ms` y empieza en otra ranura desde cero (las
    /// fases a 0, los filtros vacíos y el ruido de [`perc::Jitter`]: el de
    /// siempre sin variación).
    fn drum_note_on(&mut self, patch: &Patch, drum: &perc::Drum, ev: NoteEvent) -> u64 {
        let Some((slot, born)) = self.hit_slot(patch, drum.choke_ms, &ev) else {
            return self.born;
        };
        let voice = &mut self.voices[slot];
        for osc in &mut voice.osc {
            osc.phase = 0.0;
        }
        let jitter = perc::Jitter::of(patch.seed, born, drum.variation);
        voice.noise = Noise::new(jitter.noise_seed);
        voice.perc = perc::PercVoice {
            fresh: true,
            note: ev.drum,
            jitter,
            ..perc::PercVoice::default()
        };
        for env in &mut voice.perc.env {
            env.trigger();
        }
        born
    }

    /// Lo común de un golpe del bombo y de la percusión: con slide (`/`) y
    /// el anterior sonando, lo liga (la nota se desliza en `glide`, sin
    /// volver a atacar) y devuelve `None`; si no, corta el que suena con
    /// el fundido de `choke_ms` y devuelve la ranura donde empieza el nuevo
    /// (ya con la nota) y su número.
    fn hit_slot(&mut self, patch: &Patch, choke_ms: f32, ev: &NoteEvent) -> Option<(usize, u64)> {
        self.born += 1;
        let born = self.born;
        let sr = self.sample_rate;
        self.last_pitch = Some(ev.pitch);
        if let Some(v) = (0..POOL).find(|&v| self.voices[v].is_voice()) {
            let voice = &mut self.voices[v];
            let sounding = if patch.drum.is_some() {
                !voice.perc.env[0].is_idle() || voice.perc.level > 0.0
            } else {
                !voice.amp.is_idle()
            };
            if ev.slide && sounding {
                voice.born = born;
                voice.key = ev.key;
                voice.target = ev.pitch;
                voice.gain = ev.gain;
                voice.accent = if ev.accent { 1.0 } else { 0.0 };
                voice.expr_goal = [0.0; AXES];
                voice.expr_fresh = false;
                voice.expressive = false;
                if voice.modu.is_none() {
                    voice.modu = ev.modu;
                }
                return None;
            }
            let choke = ((choke_ms / 1000.0 * sr) as u32).max(1);
            voice.kill(choke);
        }
        let slot = (0..POOL)
            .find(|&v| !self.voices[v].active)
            .unwrap_or_else(|| {
                (0..POOL)
                    .filter(|&v| !self.voices[v].is_voice())
                    .min_by_key(|&v| self.voices[v].killed.unwrap_or(u32::MAX))
                    .unwrap_or(0)
            });
        let voice = &mut self.voices[slot];
        voice.start(patch, born, sr);
        voice.play(ev, born, None, sr);
        voice.stamp = self.stamp;
        Some((slot, born))
    }

    /// Suelta las notas de la tecla `key` (empiezan su release).
    pub fn note_off(&mut self, patch: &Patch, key: u8) {
        if let Some(analog) = &patch.analog {
            self.unhold(key);
            // Prioridad a la última: si queda otra pulsada, la voz vuelve
            // a ella sin redisparar.
            if let Some(&(back, pitch)) = self.held[..self.held_len].last() {
                let sr = self.sample_rate;
                for voice in self.voices.iter_mut().filter(|v| v.is_voice()) {
                    if voice.key == Some(key) {
                        let ev = NoteEvent {
                            key: Some(back),
                            gain: voice.gain,
                            sub: voice.sub_note,
                            ..NoteEvent::new(pitch, HELD)
                        };
                        let born = voice.born;
                        voice.tie(&ev, born);
                        if analog.glide == GlideMode::Off {
                            voice.pitch = voice.target;
                            voice.dt = cycles(voice.pitch, sr);
                        }
                    }
                }
                return;
            }
        }
        if patch.kick.is_some() || patch.drum.is_some() {
            // Un golpe suena entero: soltar la tecla solo acaba su cola
            // (y suelta su modulación).
            for voice in self.voices.iter_mut().filter(|v| v.active) {
                if voice.key == Some(key) {
                    voice.kick_hold = 0;
                    voice.key = None;
                    if let Some(m) = &mut voice.modu {
                        m.release();
                    }
                }
            }
            return;
        }
        let free_filter = patch.filter_env.sustain == 0.0;
        for voice in self.voices.iter_mut().filter(|v| v.active) {
            if voice.key == Some(key) {
                voice.release(free_filter);
                voice.key = None;
            }
        }
    }

    /// La expresión de la nota de la tecla `key` en el eje `axis` ([`AXES`]):
    /// va a `value` suavizada. Sin esa nota sonando, nada.
    pub fn note_mod(&mut self, key: u8, axis: usize, value: f32) {
        if axis >= AXES {
            return;
        }
        for voice in self.voices.iter_mut().filter(|v| v.is_voice()) {
            if voice.key == Some(key) {
                voice.expr_goal[axis] = value;
            }
        }
    }

    /// La expresión con la que empieza la nota número `born` (la que
    /// devuelve [`Synth::note_on`]): ya, sin suavizar (si la nota se liga a
    /// otra que sonaba, hacia ella, suavizada). Solo las notas con
    /// expresión la siguen.
    pub fn set_expr(&mut self, born: u64, expr: [f32; AXES]) {
        for voice in self.voices.iter_mut().filter(|v| v.is_voice()) {
            if voice.born == born {
                voice.expr_goal = expr;
                if voice.expr_fresh {
                    voice.expr = expr;
                }
                voice.expr_fresh = false;
                voice.expressive = true;
            }
        }
    }

    /// Corta todas las voces con el fundido mínimo.
    pub fn kill(&mut self) {
        self.held_len = 0;
        let fade = self.fade();
        for voice in self.voices.iter_mut().filter(|v| v.active) {
            voice.kill(fade);
        }
    }

    /// Suma en `out` (estéreo entrelazado) lo que suena, con los
    /// parámetros de `patch` y sus curvas (`curves`, evaluadas en `clock`
    /// y suavizadas). Los trozos de [`crate::engine::MOD_BLOCK`] frames
    /// recalculan los parámetros.
    pub fn mix_into(
        &mut self,
        out: &mut [f32],
        patch: &Patch,
        curves: &SynthCurves,
        clock: &SongClock,
    ) {
        self.mix_into_with_mods(out, patch, curves, clock, &crate::modulation::NO_MODS);
    }

    /// Como [`Synth::mix_into`], con las tablas de mod sets del motor (las
    /// voces con modulación por golpe buscan la suya).
    pub fn mix_into_with_mods(
        &mut self,
        out: &mut [f32],
        patch: &Patch,
        curves: &SynthCurves,
        clock: &SongClock,
        mods: &crate::modulation::ModTables,
    ) {
        let block = crate::engine::MOD_BLOCK;
        let sr = self.sample_rate;
        if !self.is_active() {
            self.primed = false;
            return;
        }
        let keep = (-(block as f32) / (crate::engine::GAIN_SMOOTHING_SECONDS * sr)).exp();
        // La expresión por nota se suaviza por trozo (un polo de
        // `EXPR_SMOOTHING_SECONDS`) y cada voz la interpola muestra a muestra.
        let expr_follow = 1.0 - (-(block as f32) / (EXPR_SMOOTHING_SECONDS * sr)).exp();
        for (k, sub) in out.chunks_mut(2 * block).enumerate() {
            let frames = (k * block + sub.len() / 2) as f64;
            let steps = clock.steps + frames / clock.frames_per_step;
            let seconds = clock.seconds + frames / sr as f64;
            let from = self.values;
            let mut to = [0.0; PARAM_COUNT];
            for (i, p) in PARAMS.iter().enumerate() {
                let goal = curves[i].map_or(patch.params[i], |c| {
                    c.value_in(steps, seconds, 0.0, &clock.env, p.log)
                });
                // Un mando MIDI encima, según su peso.
                let goal = if clock.track < crate::engine::MAX_TRACKS {
                    let knob = crate::knob::KnobTarget::Synth {
                        track: clock.track as u8,
                        param: i as u8,
                    };
                    clock.knobs.apply(knob, goal, p.log)
                } else {
                    goal
                };
                to[i] = if self.primed {
                    mix(goal, from[i], keep, p.log)
                } else {
                    goal
                };
            }
            let from = if self.primed { from } else { to };
            self.values = to;
            self.primed = true;
            let n = patch.unison as usize;
            let mut ratio = [1.0; MAX_UNISON];
            let mut pan = [0.0; MAX_UNISON];
            for u in 0..n {
                let x = if n > 1 {
                    2.0 * u as f32 / (n - 1) as f32 - 1.0
                } else {
                    0.0
                };
                ratio[u] = ((to[DETUNE] * x) as f64 / 1200.0).exp2();
                pan[u] = to[SPREAD] * x;
            }
            let decay = to[FILTER_DECAY];
            let b = Block {
                patch,
                from,
                to,
                amp: if patch.kick.is_some() {
                    Rates::one_shot(KICK_ATTACK_MS, to[KICK_DECAY], sr)
                } else {
                    Rates::new(&patch.amp, patch.amp.decay_ms, sr, MIN_AMP_MS)
                },
                fenv: Rates::new(&patch.filter_env, decay, sr, MIN_FILTER_MS),
                fenv_accent: Rates::new(
                    &patch.filter_env,
                    patch.accent.decay_ms.unwrap_or(decay),
                    sr,
                    MIN_FILTER_MS,
                ),
                glide: follow(to[GLIDE], sr),
                sweep: follow(patch.accent.sweep_ms, sr),
                ratio,
                pan,
                stereo: n > 1 && (to[SPREAD] > 0.0 || from[SPREAD] > 0.0),
                smooth: 1.0 - (-1.0 / (crate::engine::GAIN_SMOOTHING_SECONDS * sr)).exp(),
                layer_rates: Rates::new(
                    &Adsr {
                        attack_ms: to[LAYER_ATTACK],
                        decay_ms: to[LAYER_DECAY],
                        sustain: 0.0,
                        release_ms: to[LAYER_DECAY],
                    },
                    to[LAYER_DECAY],
                    sr,
                    MIN_FILTER_MS,
                ),
                gate: Rates::new(&GATE, 0.0, sr, MIN_AMP_MS),
                frame: clock.frame + (k * block) as u64,
                bar: clock.bar,
                bar_length: clock.bar_length,
                sample_rate: sr,
                fade: self.fade(),
                expr: false,
                bend: (0.0, 0.0),
                gain: (1.0, 1.0),
                balance: (0.0, 0.0),
                kick_dc: if patch.kick.is_some() || patch.fm.is_some() || patch.drum.is_some() {
                    let g = warp(KICK_DC_HZ, sr);
                    g / (1.0 + g)
                } else {
                    0.0
                },
                fm_rates: match &patch.fm {
                    Some(fm) => fm
                        .ops
                        .map(|op| Rates::new(&op.env, op.env.decay_ms, sr, MIN_AMP_MS)),
                    None => [Rates::default(); fm::OPS],
                },
            };
            let expressive = patch.expr.iter().any(Option::is_some);
            let base = k * block;
            let len = (sub.len() / 2) as u32;
            for voice in self.voices.iter_mut().filter(|v| v.active) {
                // La modulación por golpe de la voz en este bloque.
                let modded = voice.modu.as_mut().map(|m| {
                    let set = mods.get(m.generation).and_then(|t| t.get(m.slot as usize));
                    let before = m.current();
                    let after = m.advance(set, len, |i| crate::modulation::ModAt {
                        steps: clock.steps + (base + i as usize) as f64 / clock.frames_per_step,
                        seconds: clock.seconds + (base + i as usize) as f64 / sr as f64,
                        frames_per_step: clock.frames_per_step,
                        env: &clock.env,
                    });
                    (before, after, m.range)
                });
                if expressive && voice.expressive {
                    // Cada voz con su expresión: sus parámetros movidos.
                    let from = voice.expr;
                    for a in 0..AXES {
                        voice.expr[a] += (voice.expr_goal[a] - voice.expr[a]) * expr_follow;
                    }
                    let mut own = b;
                    own.expr = true;
                    (own.from, own.bend.0, own.gain.0) = expressed(patch, &b.from, &from);
                    (own.to, own.bend.1, own.gain.1) = expressed(patch, &b.to, &voice.expr);
                    if let Some(m) = modded {
                        modulated(&mut own, m);
                    }
                    voice.render(sub, &own);
                } else if let Some(m) = modded {
                    let mut own = b;
                    own.expr = true;
                    modulated(&mut own, m);
                    voice.render(sub, &own);
                } else {
                    voice.render(sub, &b);
                }
            }
        }
    }

    /// Alguna de sus voces lleva modulación de la tabla número
    /// `generation`.
    pub fn uses_mods(&self, generation: u32) -> bool {
        self.voices
            .iter()
            .any(|v| v.active && v.modu.is_some_and(|m| m.generation == generation))
    }

    /// Algún estado de algún filtro no es finito (para los tests).
    pub fn is_finite(&self) -> bool {
        self.voices
            .iter()
            .all(|v| v.filter.iter().all(Filter::is_finite))
    }
}

/// Suavizado de la expresión por nota: el controlador manda sus valores a
/// saltos (cada pocos ms, con 7 o 14 bits); sin suavizar, el corte o el
/// volumen harían clic.
const EXPR_SMOOTHING_SECONDS: f32 = 0.008;

/// Los parámetros de una voz con su expresión `expr` (ver [`ExprMap`]),
/// dentro de su rango, y sus semitonos de bend y su factor de volumen.
fn expressed(
    patch: &Patch,
    base: &[f32; PARAM_COUNT],
    expr: &[f32; AXES],
) -> ([f32; PARAM_COUNT], f32, f32) {
    let mut params = *base;
    let (mut bend, mut gain) = (0.0, 1.0);
    for (axis, map) in patch.expr.iter().enumerate() {
        let Some(map) = map else { continue };
        let amount = map.amount(axis, expr[axis]);
        match map.target {
            ExprTarget::Pitch => bend += amount,
            ExprTarget::Gain => {
                // `range` 1: el volumen es el eje (con su curva); menos, esa
                // parte. El bend, por su tamaño.
                gain *= (1.0 - map.range + amount.abs()).clamp(0.0, 1.0);
            }
            ExprTarget::Param(k) => {
                let p = &PARAMS[k];
                let value = if p.log {
                    params[k] * amount.exp2()
                } else {
                    params[k] + amount
                };
                params[k] = value.clamp(p.min, p.max);
            }
        }
    }
    (params, bend, gain)
}

/// La modulación por golpe de una voz (los dominios al principio y al
/// final del bloque, y los semitonos del pitch) sobre su bloque: la altura
/// se suma al bend, el volumen lo multiplica, el corte se mueve en octavas
/// (1 es el suyo; cada 0,1 menos, una octava abajo, como `1000^(v−1)`) y
/// el pan es el balance de la voz.
fn modulated(
    own: &mut Block,
    (before, after, range): (
        [f32; crate::modulation::DOMAINS],
        [f32; crate::modulation::DOMAINS],
        f32,
    ),
) {
    use crate::modulation::{CUTOFF as MOD_CUTOFF, PAN, PITCH, VOL};
    own.bend.0 += before[PITCH] * range;
    own.bend.1 += after[PITCH] * range;
    own.gain.0 *= before[VOL];
    own.gain.1 *= after[VOL];
    let c = &PARAMS[CUTOFF];
    let shift = |hz: f32, v: f32| (hz * 1000f32.powf(v - 1.0)).clamp(c.min, c.max);
    if before[MOD_CUTOFF] != 1.0 || after[MOD_CUTOFF] != 1.0 {
        own.from[CUTOFF] = shift(own.from[CUTOFF], before[MOD_CUTOFF]);
        own.to[CUTOFF] = shift(own.to[CUTOFF], after[MOD_CUTOFF]);
    }
    own.balance = (before[PAN], after[PAN]);
}

/// Renderiza notas sin el motor: `notes` son (frame de inicio, nota),
/// con el `gate` de cada nota en frames. Para tests y medidas.
pub fn render(
    patch: &Patch,
    curves: &SynthCurves,
    notes: &[(usize, NoteEvent)],
    frames: usize,
    sample_rate: u32,
) -> Vec<f32> {
    let mut synth = Synth::new(sample_rate);
    let mut out = vec![0.0f32; 2 * frames];
    let chunk = crate::engine::CHUNK;
    let mut at = 0;
    let mut next = 0;
    while at < frames {
        while next < notes.len() && notes[next].0 <= at {
            synth.note_on(patch, notes[next].1);
            next += 1;
        }
        // 120 BPM: 8 pasos por segundo; compases de 16 pasos, como un
        // transporte en marcha desde el frame 0 (los trozos se parten en
        // los compases, como en el motor).
        let frames_per_step = sample_rate as f64 / 8.0;
        let bar_length = (16.0 * frames_per_step).round() as u64;
        let bar_start = at as u64 / bar_length * bar_length;
        let until = notes
            .get(next)
            .map_or(frames, |n| n.0)
            .min(at + chunk)
            .min(frames)
            .min((bar_start + bar_length) as usize);
        let clock = SongClock {
            steps: at as f64 / frames_per_step,
            seconds: at as f64 / sample_rate as f64,
            frames_per_step,
            frame: at as u64,
            bar: Some((bar_start, bar_length)),
            bar_length,
            env: crate::automation::CurveEnv::IDLE,
            knobs: crate::knob::KnobLive::default(),
            track: usize::MAX,
        };
        synth.mix_into(&mut out[2 * at..2 * until], patch, curves, &clock);
        at = until;
    }
    out
}
