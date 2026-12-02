//! La familia de percusión sintética: lo que comparten la caja
//! ([`super::snare`]), el charles ([`super::hat`]), las palmas
//! ([`super::clap`]) y, en parte, el bombo ([`super::kick`]).
//!
//! Todos son monofónicos y de golpe: un golpe nuevo corta el que suena con
//! un fundido corto (`choke`) en otra ranura y empieza desde cero (las
//! fases a 0, los filtros vacíos y el ruido con la misma semilla), así que
//! **cada golpe con los mismos parámetros da exactamente la misma onda**.
//! Con [`Drum::variation`] > 0 cada golpe cambia un poco (el ruido, la
//! altura, el decay, el nivel y el brillo), con una secuencia que sale de
//! la semilla del patch y del número del golpe: la misma en cada ejecución.
//!
//! Lo común, aquí: la saturación ([`drive_gains`] con el `soft()` del
//! núcleo), la curva del barrido ([`sweep_shape`]), la envolvente de golpe
//! ([`hit_env`], la exponencial de [`super::env`]), la inclinación del
//! ruido ([`Tilt`]), la atenuación cerca de Nyquist ([`below_nyquist`]), la
//! semilla de cada golpe ([`Jitter`]) y lo que el paso cambia
//! ([`DrumNote`]). El ruido es el [`super::osc::Noise`] del núcleo, los
//! filtros sus [`super::filter::Svf`] y el sobremuestreo su
//! [`super::osc::Halfband`].

use super::env::{Env, Rates, SILENT, Stage};
use super::filter::soft;
use super::osc;
use super::preset::{PresetParam, Target, defaults};
use super::{Accent, FilterMode, Patch, Wave};
use crate::Adsr;

/// Qué instrumento de la familia es (el bombo tiene su propia voz,
/// [`super::Kick`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumKind {
    /// Caja: dos senos con caída de pitch (el cuerpo) y ruido filtrado (el
    /// chasquido).
    Snare,
    /// Charles: seis cuadradas inarmónicas (o ruido) por un paso alto y un
    /// paso banda, cerrado o abierto.
    Hat,
    /// Palmas: ráfagas de ruido muy cortas por un paso banda y una cola.
    Clap,
}

impl DrumKind {
    pub fn name(self) -> &'static str {
        match self {
            DrumKind::Snare => "snare",
            DrumKind::Hat => "hat",
            DrumKind::Clap => "clap",
        }
    }
}

/// De dónde sale el sonido del charles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Las seis cuadradas inarmónicas ([`super::hat::METAL_HZ`]).
    Metal,
    /// Ruido blanco.
    Noise,
    /// Las dos a medias.
    Mix,
}

impl Source {
    pub const ALL: [Source; 3] = [Source::Metal, Source::Noise, Source::Mix];

    pub fn name(self) -> &'static str {
        match self {
            Source::Metal => "metal",
            Source::Noise => "ruido",
            Source::Mix => "mezcla",
        }
    }

    pub fn from_name(name: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Cuánto metal y cuánto ruido.
    pub fn gains(self) -> (f32, f32) {
        match self {
            Source::Metal => (1.0, 0.0),
            Source::Noise => (0.0, 1.0),
            Source::Mix => (0.6, 0.6),
        }
    }
}

/// El filtro del chasquido de la caja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapFilter {
    /// Paso alto: todo lo de arriba (un chasquido brillante).
    Highpass,
    /// Paso banda: solo alrededor del corte (más «de papel»).
    Bandpass,
}

impl SnapFilter {
    pub fn name(self) -> &'static str {
        match self {
            SnapFilter::Highpass => "hp",
            SnapFilter::Bandpass => "bp",
        }
    }

    pub fn from_name(name: &str) -> Option<SnapFilter> {
        [SnapFilter::Highpass, SnapFilter::Bandpass]
            .into_iter()
            .find(|f| f.name() == name)
    }
}

/// Rango del fundido del choke (ms): el del bombo.
pub const CHOKE_MS: (f32, f32) = super::KICK_CHOKE_MS;

/// Variación máxima de cada golpe con `variation` = 1: ± estos semitonos,
/// esta fracción del decay, del nivel y octavas del brillo.
pub const JITTER_SEMITONES: f32 = 0.3;
pub const JITTER_DECAY: f32 = 0.25;
pub const JITTER_LEVEL: f32 = 0.2;
pub const JITTER_OCTAVES: f32 = 0.3;

/// Un instrumento de percusión (ver el módulo): lo que se fija al cargar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drum {
    pub kind: DrumKind,
    /// El fundido del golpe anterior al cortarlo (ms).
    pub choke_ms: f32,
    /// 1: todo a la frecuencia del motor; 2: los osciladores, el ruido, los
    /// filtros del golpe y la saturación al doble y diezmados.
    pub quality: u8,
    /// Cuánto cambia cada golpe (0: todos iguales; 1: lo más).
    pub variation: f32,
    /// De dónde sale el charles.
    pub source: Source,
    /// El filtro del chasquido de la caja.
    pub snap: SnapFilter,
}

impl Drum {
    pub const fn new(kind: DrumKind) -> Drum {
        Drum {
            kind,
            choke_ms: 1.5,
            quality: 2,
            variation: 0.0,
            source: Source::Metal,
            snap: SnapFilter::Highpass,
        }
    }

    /// Comprueba los rangos.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(CHOKE_MS.0..=CHOKE_MS.1).contains(&self.choke_ms) {
            return Err("choke va de 0,5 a 20 ms");
        }
        if !(1..=2).contains(&self.quality) {
            return Err("quality es 1 o 2");
        }
        if !(0.0..=1.0).contains(&self.variation) {
            return Err("variacion va de 0 a 1");
        }
        Ok(())
    }
}

/// Parámetros que un paso puede cambiar a la vez en un golpe.
pub const DRUM_NOTE_SLOTS: usize = 8;

/// Lo que un paso cambia de su golpe (`x{decay=20,snap=1}`, `x{open}`):
/// cada parámetro del núcleo que se da manda sobre el del patch (y su
/// curva) en ese golpe.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DrumNote {
    /// (parámetro del núcleo, valor); solo los `len` primeros.
    pub set: [(u8, f32); DRUM_NOTE_SLOTS],
    pub len: u8,
    /// El charles abierto (`{open}`): su decay es `decay_abierto`.
    pub open: bool,
}

impl DrumNote {
    /// Los que cambia.
    pub fn values(&self) -> &[(u8, f32)] {
        &self.set[..self.len as usize]
    }

    /// Cambia `param` a `value` (si ya estaba, lo sustituye); error si no
    /// cabe.
    pub fn put(&mut self, param: usize, value: f32) -> Result<(), &'static str> {
        let param = param as u8;
        if let Some(slot) = self.set[..self.len as usize]
            .iter_mut()
            .find(|(p, _)| *p == param)
        {
            slot.1 = value;
            return Ok(());
        }
        if self.len as usize == DRUM_NOTE_SLOTS {
            return Err("un paso cambia como mucho 8 parámetros del golpe");
        }
        self.set[self.len as usize] = (param, value);
        self.len += 1;
        Ok(())
    }

    /// El valor que da a `param`, si lo cambia.
    pub fn get(&self, param: usize) -> Option<f32> {
        self.values()
            .iter()
            .find(|(p, _)| *p as usize == param)
            .map(|&(_, v)| v)
    }

    /// Comprueba los rangos (los de sus parámetros).
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.len as usize > DRUM_NOTE_SLOTS {
            return Err("un paso cambia como mucho 8 parámetros del golpe");
        }
        for &(k, v) in self.values() {
            let Some(p) = super::PARAMS.get(k as usize) else {
                return Err("parámetro del golpe que no existe");
            };
            if !(p.min..=p.max).contains(&v) {
                return Err("lo que el paso cambia del golpe está fuera de rango");
            }
        }
        Ok(())
    }

    /// Pone sus valores en los parámetros de un bloque.
    pub(crate) fn apply(&self, params: &mut [f32; super::PARAM_COUNT]) {
        for &(k, v) in self.values() {
            params[k as usize] = v;
        }
    }
}

/// La ganancia antes y después de la saturación con `drive` (0 a 1): de 1
/// a 16 veces antes y lo que la devuelve al nivel de un pico entero
/// después (con 0, nada). La del bombo y la de toda la familia.
#[inline]
pub(crate) fn drive_gains(drive: f32) -> (f32, f32) {
    if drive > 0.0 {
        let pre = 1.0 + 15.0 * drive * drive;
        (pre, 1.0 / soft(pre))
    } else {
        (1.0, 1.0)
    }
}

/// La forma de un barrido en `u` (0 al golpe, 1 al final): de 1 a 0,
/// exponencial con la curva `c` (0: recta; más, cae antes) y normalizada
/// para llegar justo a 0 en `u` = 1. La del bombo y la de la caja.
#[inline]
pub(crate) fn sweep_shape(u: f32, c: f32) -> f32 {
    if u >= 1.0 {
        0.0
    } else if c < 1e-3 {
        1.0 - u
    } else {
        let floor = (-c).exp();
        ((-c * u).exp() - floor) / (1.0 - floor)
    }
}

/// El nivel de una envolvente de golpe ([`Rates::one_shot`]): sube en su
/// ataque y, al llegar arriba, cae 60 dB en su decay (sin sostenerse).
#[inline]
pub(crate) fn hit_env(env: &mut Env, rates: &Rates) -> f32 {
    let level = env.next(rates);
    if env.stage == Stage::Decay {
        env.release();
    }
    level
}

/// Ganancia de un oscilador a `hz` con la frecuencia de muestreo `rate`:
/// entera hasta el 40 % de `rate` y a 0 en el 45 % (lo que pasaría de
/// Nyquist no suena ni se pliega).
#[inline]
pub(crate) fn below_nyquist(hz: f32, rate: f32) -> f32 {
    ((0.45 * rate - hz) / (0.05 * rate)).clamp(0.0, 1.0)
}

/// Inclinación espectral del ruido: lo parte en un paso bajo de un polo
/// ([`TILT_HZ`]) y lo de arriba, y sube uno y baja el otro.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Tilt {
    low: f32,
}

/// Donde parte el ruido la inclinación (Hz).
pub const TILT_HZ: f32 = 2000.0;

impl Tilt {
    /// `coef`: el de un polo en [`TILT_HZ`] ([`tilt_coef`]); `amount` de -1
    /// (oscuro: solo lo de abajo) a 1 (brillante: solo lo de arriba).
    #[inline]
    pub fn next(&mut self, x: f32, coef: f32, amount: f32) -> f32 {
        if amount == 0.0 {
            return x;
        }
        self.low += (x - self.low) * coef;
        let high = x - self.low;
        self.low * (1.0 - amount) + high * (1.0 + amount)
    }
}

/// El coeficiente de un polo de [`TILT_HZ`] a `rate`.
pub(crate) fn tilt_coef(rate: f32) -> f32 {
    1.0 - (-std::f32::consts::TAU * TILT_HZ / rate).exp()
}

/// Lo que cambia un golpe con [`Drum::variation`] (y su ruido): sin
/// variación, nada, y el ruido de siempre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Jitter {
    pub noise_seed: u64,
    /// Semitonos de más.
    pub semitones: f32,
    /// Factores del decay, del nivel y del brillo (los filtros del ruido).
    pub decay: f32,
    pub level: f32,
    pub tone: f32,
}

impl Jitter {
    /// La del golpe número `born` con la semilla `seed`.
    pub fn of(seed: u64, born: u64, variation: f32) -> Jitter {
        let mut fixed = seed;
        let base = osc::splitmix(&mut fixed);
        if variation <= 0.0 {
            return Jitter {
                noise_seed: base,
                semitones: 0.0,
                decay: 1.0,
                level: 1.0,
                tone: 1.0,
            };
        }
        let mut rng = base ^ born.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let noise_seed = osc::splitmix(&mut rng);
        let mut signed = || 2.0 * osc::unit(&mut rng) as f32 - 1.0;
        let v = variation;
        Jitter {
            noise_seed,
            semitones: v * JITTER_SEMITONES * signed(),
            decay: 1.0 + v * JITTER_DECAY * signed(),
            level: 1.0 + v * JITTER_LEVEL * signed(),
            tone: (v * JITTER_OCTAVES * signed()).exp2(),
        }
    }
}

/// El estado de una voz de percusión (dentro de la voz del núcleo).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PercVoice {
    /// Frames desde el golpe.
    pub t: u32,
    /// Aún no ha leído lo que lee al nacer.
    pub fresh: bool,
    /// Lo que su paso cambia del golpe.
    pub note: DrumNote,
    pub jitter: Jitter,
    /// Las envolventes: la caja, cuerpo, segundo seno y chasquido; el
    /// charles, la primera.
    pub env: [Env; 3],
    /// Filtros propios (a la frecuencia del sobremuestreo): la caja, el
    /// del chasquido; el charles, el paso alto (dos, 24 dB/oct) y el paso
    /// banda; las palmas, el paso banda.
    pub svf: [super::filter::Svf; 3],
    pub tilt: Tilt,
    /// Lo que lee al nacer: el barrido de la caja en frames y su curva, y
    /// las ráfagas de las palmas (cuántas y cada cuántos frames).
    pub drop_frames: f32,
    pub curve: f32,
    pub bursts: u32,
    pub spacing: u32,
    /// Las palmas: su nivel y el coeficiente con que cae.
    pub level: f32,
}

impl Default for PercVoice {
    fn default() -> Self {
        PercVoice {
            t: 0,
            fresh: false,
            note: DrumNote::default(),
            jitter: Jitter::of(0, 0, 0.0),
            env: [Env::default(); 3],
            svf: [super::filter::Svf::default(); 3],
            tilt: Tilt::default(),
            drop_frames: 1.0,
            curve: 0.0,
            bursts: 1,
            spacing: 1,
            level: 0.0,
        }
    }
}

/// Un parámetro de un instrumento de la familia (con la escala 1).
pub(crate) const fn param(
    name: &'static str,
    target: Target,
    min: f32,
    max: f32,
    default: f32,
) -> PresetParam {
    PresetParam {
        name,
        target,
        scale: 1.0,
        min,
        max,
        default,
    }
}

/// Los parámetros que toda la familia tiene igual: el nivel, el pan, el
/// glide de un golpe ligado, el fundido del choke, el sobremuestreo y la
/// variación entre golpes.
pub(crate) const COMMON: [PresetParam; 6] = [
    param("level", Target::Param(super::LEVEL), 0.0, 1.0, 1.0),
    param("pan", Target::Param(super::PAN), -1.0, 1.0, 0.0),
    param("glide", Target::Param(super::GLIDE), 0.0, 1000.0, 60.0),
    param("choke", Target::Choke, CHOKE_MS.0, CHOKE_MS.1, 1.5),
    param("quality", Target::Quality, 1.0, 2.0, 2.0),
    param("variacion", Target::Variation, 0.0, 1.0, 0.0),
];

/// Los parámetros propios seguidos de [`COMMON`] (`C` = `A` + 6).
pub(crate) const fn with_common<const A: usize, const C: usize>(
    own: [PresetParam; A],
) -> [PresetParam; C] {
    assert!(C == A + COMMON.len());
    let mut out = [COMMON[0]; C];
    let mut i = 0;
    while i < A {
        out[i] = own[i];
        i += 1;
    }
    while i < C {
        out[i] = COMMON[i - A];
        i += 1;
    }
    out
}

/// El patch de un instrumento de la familia con sus valores por defecto:
/// mono, con el accent del bombo (un 40 % más fuerte), la raíz en `root` y
/// la ganancia de salida `level`.
pub(crate) fn patch(kind: DrumKind, root: f32, level: f32, params: &[PresetParam]) -> Patch {
    let mut patch = Patch {
        wave: Wave::Sine,
        filter: FilterMode::Lowpass,
        unison: 1,
        voices: 1,
        mono: true,
        root,
        // No se usan: las envolventes del golpe son las suyas.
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
        accent: Accent {
            gain: 0.4,
            octaves: 0.0,
            decay_ms: None,
            sweep_ms: 0.0,
        },
        seed: 0,
        level,
        zero_phase: true,
        sub_div: 2,
        sub_wave: Wave::Square,
        layers: None,
        analog: None,
        kick: None,
        fm: None,
        drum: Some(Drum::new(kind)),
        params: super::PARAMS.map(|p| p.default),
        expr: [None; super::AXES],
    };
    patch.params[super::ACCENT] = 1.0;
    patch.params[super::RESONANCE] = 0.0;
    defaults(&mut patch, params);
    patch
}

/// Ganancias de cada parte (con su nivel a 1) para que un golpe por
/// defecto pique más o menos como el del bombo: el ruido filtrado del
/// chasquido, el paso banda del charles y el de las palmas dejan pasar
/// poco de un ruido blanco.
const SNAP_GAIN: f32 = 1.6;
const METAL_GAIN: f32 = 6.0;
const BAND_GAIN: f32 = 2.0;
const CLAP_GAIN: f32 = 3.0;
/// El ataque del cuerpo y del chasquido de la caja (ms).
pub const SNARE_ATTACK_MS: f32 = 0.3;
/// El segundo seno de la caja cae en esta parte del decay del primero.
pub const BODY2_DECAY: f32 = 0.6;
/// Cada ráfaga de las palmas cae 60 dB en esta parte de su separación.
pub const BURST_DECAY: f32 = 0.8;

/// La resonancia más alta de los filtros de la familia con `q` = 1 (la
/// del paso alto del chasquido; el paso banda es de pico constante).
pub const MAX_RES: f32 = 0.85;

/// Paso banda de pico constante (1 en el centro con cualquier `q`, de 0
/// a 1): `q` lo estrecha sin subirlo.
#[inline]
fn band_pass(svf: &mut super::filter::Svf, x: f32, g: f32, q: f32) -> f32 {
    let k = 2.0 - 1.96 * q.clamp(0.0, 1.0);
    k * svf.next(x, g, q, FilterMode::Bandpass)
}

/// El filtro del chasquido: el paso banda de pico constante o un paso alto
/// con la resonancia hasta [`MAX_RES`] (un pico de unos 10 dB).
#[inline]
fn snap_filter(svf: &mut super::filter::Svf, x: f32, g: f32, q: f32, mode: FilterMode) -> f32 {
    match mode {
        FilterMode::Bandpass => band_pass(svf, x, g, q),
        _ => svf.next(x, g, MAX_RES * q, mode),
    }
}

/// La frecuencia (Hz) de la nota MIDI `pitch`.
#[inline]
fn hz(pitch: f32) -> f32 {
    440.0 * ((pitch - 69.0) / 12.0).exp2()
}

impl super::Voice {
    /// Suma en `out` un golpe de percusión ([`Drum`]).
    pub(super) fn render_drum(&mut self, out: &mut [f32], b: &super::Block, drum: &Drum) {
        use super::*;
        let patch = b.patch;
        let frames = out.len() / 2;
        let step = 1.0 / frames as f32;
        let sr = b.sample_rate;
        // Lo que el paso cambia del golpe manda sobre el patch y sus curvas.
        let note = self.perc.note;
        let (mut from, mut to) = (b.from, b.to);
        note.apply(&mut from);
        note.apply(&mut to);
        let jit = self.perc.jitter;
        let twice = drum.quality == 2;
        let rate = if twice { 2.0 * sr } else { sr };
        let over = if twice { 2 } else { 1 };
        // Lo que se calcula una vez por bloque (con los valores del final).
        let decay = jit.decay
            * match drum.kind {
                DrumKind::Hat if note.open => to[OPEN_DECAY],
                _ => to[KICK_DECAY],
            };
        let rates = match drum.kind {
            DrumKind::Snare => [
                Rates::one_shot(SNARE_ATTACK_MS, decay, sr),
                Rates::one_shot(SNARE_ATTACK_MS, BODY2_DECAY * decay, sr),
                Rates::one_shot(SNARE_ATTACK_MS, jit.decay * to[SNAP_DECAY], sr),
            ],
            DrumKind::Hat => [Rates::one_shot(to[ATTACK], decay, sr); 3],
            DrumKind::Clap => [Rates::default(); 3],
        };
        let decay_frames = (decay / 1000.0 * sr).max(1.0);
        let attack_frames = (to[ATTACK] / 1000.0 * sr).max(1.0);
        let tilt_c = tilt_coef(rate);
        // Las palmas: cada ráfaga y la cola caen 60 dB en su tiempo.
        let sixty = |frames: f32| (-6.907_755 / frames.max(1.0)).exp();
        let burst_fall = sixty(BURST_DECAY * self.perc.spacing as f32);
        let tail_fall = sixty(decay_frames);
        let (metal_g, noise_g) = drum.source.gains();
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if !self.active {
                break;
            }
            let t = i as f32 * step;
            let p = |k: usize| from[k] + (to[k] - from[k]) * t;
            if self.perc.fresh {
                // Lo que el golpe lee al nacer.
                self.perc.fresh = false;
                self.perc.drop_frames = (p(SWEEP_TIME) / 1000.0 * sr).max(1.0);
                self.perc.curve = 12.0 * p(SWEEP_CURVE);
                self.perc.bursts = p(BURSTS).round().clamp(1.0, 8.0) as u32;
                self.perc.spacing = ((p(SPACING) / 1000.0 * sr) as u32).max(1);
                self.perc.level = 0.0;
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
            // La nota del golpe: la frecuencia del cuerpo de la caja; en el
            // charles y las palmas, cuánto se suben sus frecuencias.
            let pitch = self.pitch + bend + jit.semitones;
            let scale = ((pitch - patch.root) / 12.0).exp2();
            let accent = 1.0 + patch.accent.gain * p(ACCENT) * self.accent;
            let mut level = self.gain * accent * patch.level * p(LEVEL) * jit.level;
            if b.expr {
                level *= b.gain.0 + (b.gain.1 - b.gain.0) * t;
            }
            let (pre, post) = drive_gains(p(DRIVE));
            let drive = p(DRIVE) > 0.0;
            let at = self.perc.t;
            self.perc.t = at.saturating_add(1);
            let mut x = 0.0;
            let finished = match drum.kind {
                DrumKind::Snare => {
                    let u = at as f32 / self.perc.drop_frames;
                    let drop = p(DROP) * sweep_shape(u, self.perc.curve);
                    let f1 = hz(pitch + drop).clamp(1.0, 0.45 * rate);
                    let f2 = f1 * p(RATIO2);
                    let g2 = below_nyquist(f2, rate);
                    let e1 = hit_env(&mut self.perc.env[0], &rates[0]);
                    let e2 = hit_env(&mut self.perc.env[1], &rates[1]);
                    let es = hit_env(&mut self.perc.env[2], &rates[2]);
                    let mix = p(NOISE_MIX);
                    let body = p(BODY) * (2.0 * (1.0 - mix)).min(1.0);
                    let snap = SNAP_GAIN * p(CLICK) * (2.0 * mix).min(1.0) * es;
                    let (b1, b2) = (body * e1, body * p(BODY2) * g2 * e2);
                    let g = super::filter::warp(jit.tone * p(CLICK_TONE), rate);
                    let mode = match drum.snap {
                        SnapFilter::Highpass => FilterMode::Highpass,
                        SnapFilter::Bandpass => FilterMode::Bandpass,
                    };
                    let (dt1, dt2) = ((f1 / rate) as f64, (f2 / rate) as f64);
                    let (res, tilt) = (p(RESONANCE), p(TILT));
                    for _ in 0..over {
                        let y1 = osc::shape(Wave::Sine, self.osc[0].phase, dt1, 0.5) as f32;
                        let y2 = osc::shape(Wave::Sine, self.osc[1].phase, dt2, 0.5) as f32;
                        self.osc[0].phase = (self.osc[0].phase + dt1).fract();
                        self.osc[1].phase = (self.osc[1].phase + dt2).fract();
                        let mut y = b1 * y1 + b2 * y2;
                        if snap > 0.0 {
                            let n = self.perc.tilt.next(self.noise.next(), tilt_c, tilt);
                            y += snap * snap_filter(&mut self.perc.svf[0], n, g, res, mode);
                        }
                        x = self.saturate_push(y, drive, pre, post, twice);
                    }
                    self.perc.env.iter().all(Env::is_idle)
                }
                DrumKind::Hat => {
                    let e = hit_env(&mut self.perc.env[0], &rates[0]);
                    let c = p(CURVE);
                    let amp = if c > 0.0 {
                        let u = (at as f32 / decay_frames).min(1.0);
                        let held = (1.0 - u * u * u * u) * (at as f32 / attack_frames).min(1.0);
                        e + (held - e) * c
                    } else {
                        e
                    };
                    // `metal` sube las cuadradas y, a medias (en octavas),
                    // los filtros; la nota, todo.
                    let metal = p(METAL) * scale;
                    let shift = jit.tone * p(METAL).sqrt() * scale;
                    let g_hp = super::filter::warp(shift * p(HP), rate);
                    let g_bp = super::filter::warp(shift * p(CLICK_TONE), rate);
                    let (res, bright) = (p(RESONANCE), p(BRIGHT));
                    let mut dts = [0.0f64; super::hat::METAL_HZ.len()];
                    let mut gains = [0.0f32; super::hat::METAL_HZ.len()];
                    for (k, &f) in super::hat::METAL_HZ.iter().enumerate() {
                        let f = f * metal;
                        gains[k] = below_nyquist(f, rate);
                        dts[k] = (f.min(0.45 * rate) / rate) as f64;
                    }
                    for _ in 0..over {
                        let mut sq = 0.0f32;
                        if metal_g > 0.0 {
                            for k in 0..dts.len() {
                                let o = &mut self.osc[k];
                                sq += gains[k]
                                    * osc::shape(Wave::Square, o.phase, dts[k], 0.5) as f32;
                                o.phase = (o.phase + dts[k]).fract();
                            }
                        }
                        let mut y = METAL_GAIN * metal_g * sq / dts.len() as f32;
                        if noise_g > 0.0 {
                            y += noise_g * self.noise.next();
                        }
                        let high = self.perc.svf[0].next(y, g_hp, 0.0, FilterMode::Highpass);
                        let high = self.perc.svf[2].next(high, g_hp, 0.0, FilterMode::Highpass);
                        let band = band_pass(&mut self.perc.svf[1], high, g_bp, res);
                        let y = (high * bright + BAND_GAIN * band * (1.0 - bright)) * amp;
                        x = self.saturate_push(y, drive, pre, post, twice);
                    }
                    self.perc.env[0].is_idle()
                }
                DrumKind::Clap => {
                    // Una ráfaga empieza cada `spacing` frames; la última es
                    // la cola.
                    let (bursts, spacing) = (self.perc.bursts, self.perc.spacing);
                    let j = at / spacing;
                    let last = j + 1 >= bursts;
                    if (at.is_multiple_of(spacing) && j < bursts) || at == 0 {
                        self.perc.level = 1.0;
                    } else {
                        self.perc.level *= if last { tail_fall } else { burst_fall };
                    }
                    let e = self.perc.level;
                    let g = super::filter::warp(jit.tone * scale * p(CLICK_TONE), rate);
                    let res = p(RESONANCE);
                    for _ in 0..over {
                        let n = self.noise.next();
                        let y = CLAP_GAIN * e * band_pass(&mut self.perc.svf[0], n, g, res);
                        x = self.saturate_push(y, drive, pre, post, twice);
                    }
                    last && e < SILENT
                }
            };
            if twice {
                x = self.down[0].output();
            }
            // Sin continua tras la saturación, y el paso bajo.
            x = self.filter[0].hp.next(x, b.kick_dc);
            let lp = super::filter::warp(p(CUTOFF), sr);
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
            if finished {
                self.active = false;
            }
        }
    }

    /// Satura `y` (si `drive`) y, al doble, la pasa al diezmado; devuelve
    /// la muestra a la frecuencia del motor (al doble, la deja en el
    /// diezmado y devuelve 0: se lee al final).
    #[inline]
    fn saturate_push(&mut self, y: f32, drive: bool, pre: f32, post: f32, twice: bool) -> f32 {
        let y = if drive { soft(pre * y) * post } else { y };
        if twice {
            self.down[0].push(y);
            0.0
        } else {
            y
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sweep_shape_goes_from_one_to_zero() {
        for c in [0.0, 1.0, 7.2] {
            assert!((sweep_shape(0.0, c) - 1.0).abs() < 1e-6);
            assert_eq!(sweep_shape(1.0, c), 0.0);
            assert!(sweep_shape(0.5, c) > 0.0 && sweep_shape(0.5, c) < 1.0);
        }
    }

    #[test]
    fn without_variation_every_hit_has_the_same_jitter() {
        let a = Jitter::of(7, 1, 0.0);
        assert_eq!(a, Jitter::of(7, 99, 0.0));
        let b = Jitter::of(7, 1, 1.0);
        assert_eq!(b, Jitter::of(7, 1, 1.0));
        assert_ne!(b, Jitter::of(7, 2, 1.0));
        assert!(b.semitones.abs() <= JITTER_SEMITONES);
        assert!((b.decay - 1.0).abs() <= JITTER_DECAY);
    }

    #[test]
    fn a_drum_note_replaces_and_caps() {
        let mut n = DrumNote::default();
        n.put(3, 1.0).unwrap();
        n.put(3, 2.0).unwrap();
        assert_eq!(n.len, 1);
        assert_eq!(n.get(3), Some(2.0));
        for k in 0..7 {
            n.put(10 + k, 0.0).unwrap();
        }
        assert!(n.put(40, 0.0).is_err());
    }

    #[test]
    fn nyquist_gain_fades_out_before_folding() {
        assert_eq!(below_nyquist(1000.0, 48_000.0), 1.0);
        assert_eq!(below_nyquist(0.45 * 48_000.0, 48_000.0), 0.0);
        let mid = below_nyquist(0.425 * 48_000.0, 48_000.0);
        assert!(mid > 0.4 && mid < 0.6);
    }
}
