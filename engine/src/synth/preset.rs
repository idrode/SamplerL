//! Presets: cada instrumento sintetizado (el acid, el sub...) es una forma
//! de llenar un [`Patch`] del núcleo con unos pocos parámetros con nombre.
//! Un parámetro de un preset va a un parámetro continuo del núcleo (con
//! otra escala, si hace falta) o a la envolvente de amplitud.

use super::{Patch, Wave};
use crate::automation::Curve;

/// Adónde va un parámetro de un preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Un parámetro continuo del núcleo (índice de [`super::PARAMS`]):
    /// admite curvas.
    Param(usize),
    /// El ataque de la envolvente de amplitud (ms).
    Attack,
    /// El decay de la envolvente de amplitud (ms).
    Decay,
    /// El sustain de la envolvente de amplitud (0 a 1).
    Sustain,
    /// El release de la envolvente de amplitud (ms).
    Release,
    /// El divisor del sub ([`Patch::sub_div`]): un entero.
    SubDiv,
    /// Las voces ([`Patch::voices`]; con una, mono): un entero.
    Voices,
    /// El paso alto de la voz analógica ([`super::Analog::hpf`]): un
    /// entero.
    Hpf,
    /// El sobremuestreo del filtro de la voz analógica
    /// ([`super::Analog::quality`]): 1 o 2.
    Quality,
    /// Los ciclos del LFO por compás de la voz analógica
    /// ([`super::Analog::lfo_sync`]; 0, libre): un entero.
    LfoSync,
    /// La fase en que empieza cada golpe del bombo
    /// ([`super::Kick::phase`], grados).
    Phase,
    /// El fundido del golpe cortado del bombo ([`super::Kick::choke_ms`])
    /// o de la percusión ([`super::perc::Drum::choke_ms`]).
    Choke,
    /// Cuánto cambia cada golpe de la percusión
    /// ([`super::perc::Drum::variation`]).
    Variation,
    /// FM ([`super::fm::Fm`]): el número del algoritmo (desde 1).
    Algorithm,
    /// FM: el retraso del vibrato (ms).
    VibDelay,
    /// FM: de cada operador (su índice), el ratio, la frecuencia fija (0,
    /// ninguna), la envolvente, la sensibilidad a la velocidad y el
    /// seguimiento de teclado.
    OpRatio(u8),
    OpFixed(u8),
    OpAttack(u8),
    OpDecay(u8),
    OpSustain(u8),
    OpRelease(u8),
    OpVel(u8),
    OpKey(u8),
}

/// Un parámetro de un preset: su nombre, adónde va, cuánto se multiplica
/// su valor al pasar al núcleo (`scale`), su rango y su valor por defecto
/// (en las unidades del preset).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresetParam {
    pub name: &'static str,
    pub target: Target,
    pub scale: f32,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

impl PresetParam {
    /// Pone el parámetro (en las unidades del preset) en el patch.
    pub fn set(&self, patch: &mut Patch, value: f32) {
        let value = value * self.scale;
        match self.target {
            Target::Param(i) => patch.params[i] = value,
            Target::Attack => patch.amp.attack_ms = value,
            Target::Decay => patch.amp.decay_ms = value,
            Target::Sustain => patch.amp.sustain = value,
            Target::Release => patch.amp.release_ms = value,
            Target::SubDiv => patch.sub_div = value.round() as u8,
            Target::Voices => {
                patch.voices = value.round() as u8;
                patch.mono = patch.voices == 1;
            }
            Target::Hpf => {
                if let Some(analog) = &mut patch.analog {
                    analog.hpf = value.round() as u8;
                }
            }
            Target::Quality => {
                if let Some(analog) = &mut patch.analog {
                    analog.quality = value.round() as u8;
                }
                if let Some(kick) = &mut patch.kick {
                    kick.quality = value.round() as u8;
                }
                if let Some(fm) = &mut patch.fm {
                    fm.quality = value.round() as u8;
                }
                if let Some(drum) = &mut patch.drum {
                    drum.quality = value.round() as u8;
                }
            }
            Target::Phase => {
                if let Some(kick) = &mut patch.kick {
                    kick.phase = value;
                }
            }
            Target::Choke => {
                if let Some(kick) = &mut patch.kick {
                    kick.choke_ms = value;
                }
                if let Some(drum) = &mut patch.drum {
                    drum.choke_ms = value;
                }
            }
            Target::Variation => {
                if let Some(drum) = &mut patch.drum {
                    drum.variation = value;
                }
            }
            Target::LfoSync => {
                if let Some(analog) = &mut patch.analog {
                    analog.lfo_sync = value.round() as u8;
                }
            }
            Target::Algorithm => {
                if let Some(fm) = &mut patch.fm {
                    fm.algorithm = (value.round() as u8).saturating_sub(1);
                }
            }
            Target::VibDelay => {
                if let Some(fm) = &mut patch.fm {
                    fm.vib_delay_ms = value;
                }
            }
            Target::OpRatio(i)
            | Target::OpFixed(i)
            | Target::OpAttack(i)
            | Target::OpDecay(i)
            | Target::OpSustain(i)
            | Target::OpRelease(i)
            | Target::OpVel(i)
            | Target::OpKey(i) => {
                if let Some(fm) = &mut patch.fm {
                    let op = &mut fm.ops[i as usize];
                    match self.target {
                        Target::OpRatio(_) => op.ratio = value,
                        Target::OpFixed(_) => op.fixed = (value > 0.0).then_some(value),
                        Target::OpAttack(_) => op.env.attack_ms = value,
                        Target::OpDecay(_) => op.env.decay_ms = value,
                        Target::OpSustain(_) => op.env.sustain = value,
                        Target::OpRelease(_) => op.env.release_ms = value,
                        Target::OpVel(_) => op.vel = value,
                        _ => op.key = value,
                    }
                }
            }
        }
    }

    /// Su valor en el patch, en las unidades del preset.
    pub fn get(&self, patch: &Patch) -> f32 {
        let value = match self.target {
            Target::Param(i) => patch.params[i],
            Target::Attack => patch.amp.attack_ms,
            Target::Decay => patch.amp.decay_ms,
            Target::Sustain => patch.amp.sustain,
            Target::Release => patch.amp.release_ms,
            Target::SubDiv => patch.sub_div as f32,
            Target::Voices => patch.voices as f32,
            Target::Hpf => patch.analog.map_or(0.0, |a| a.hpf as f32),
            Target::Quality => patch
                .analog
                .map(|a| a.quality)
                .or(patch.kick.map(|k| k.quality))
                .or(patch.fm.map(|f| f.quality))
                .or(patch.drum.map(|d| d.quality))
                .map_or(1.0, |q| q as f32),
            Target::Phase => patch.kick.map_or(0.0, |k| k.phase),
            Target::Choke => patch
                .kick
                .map(|k| k.choke_ms)
                .or(patch.drum.map(|d| d.choke_ms))
                .unwrap_or(0.0),
            Target::Variation => patch.drum.map_or(0.0, |d| d.variation),
            Target::Algorithm => patch.fm.map_or(1.0, |f| f.algorithm as f32 + 1.0),
            Target::VibDelay => patch.fm.map_or(0.0, |f| f.vib_delay_ms),
            Target::OpRatio(i)
            | Target::OpFixed(i)
            | Target::OpAttack(i)
            | Target::OpDecay(i)
            | Target::OpSustain(i)
            | Target::OpRelease(i)
            | Target::OpVel(i)
            | Target::OpKey(i) => patch.fm.map_or(0.0, |f| {
                let op = &f.ops[i as usize];
                match self.target {
                    Target::OpRatio(_) => op.ratio,
                    Target::OpFixed(_) => op.fixed.unwrap_or(0.0),
                    Target::OpAttack(_) => op.env.attack_ms,
                    Target::OpDecay(_) => op.env.decay_ms,
                    Target::OpSustain(_) => op.env.sustain,
                    Target::OpRelease(_) => op.env.release_ms,
                    Target::OpVel(_) => op.vel,
                    _ => op.key,
                }
            }),
            Target::LfoSync => patch.analog.map_or(0.0, |a| a.lfo_sync as f32),
        };
        value / self.scale
    }

    /// Admite `ramp()` y `lfo()`: los que van a un parámetro continuo (la
    /// envolvente se fija con el patch).
    pub fn moves(&self) -> bool {
        matches!(self.target, Target::Param(_))
    }

    /// La curva llevada a las unidades del núcleo (las curvas son rectas y
    /// senos entre dos extremos: basta escalarlos) y el parámetro que
    /// mueve; `None` si no admite curvas.
    pub fn curve(&self, curve: Curve) -> Option<(usize, Curve)> {
        let Target::Param(index) = self.target else {
            return None;
        };
        let s = self.scale;
        let scaled = match curve {
            Curve::Ramp { from, to, steps } => Curve::Ramp {
                from: from * s,
                to: to * s,
                steps,
            },
            Curve::Hit { from, to, steps } => Curve::Hit {
                from: from * s,
                to: to * s,
                steps,
            },
            Curve::Lfo { min, max, rate } => Curve::Lfo {
                min: min * s,
                max: max * s,
                rate,
            },
            Curve::Macro { index, from, to } => Curve::Macro {
                index,
                from: from * s,
                to: to * s,
            },
            // Los puntos de una lane están en la tabla: los escala quien la
            // hace (con `scale`); aquí, sus extremos.
            Curve::Lane { index, min, max } => Curve::Lane {
                index,
                min: min * s,
                max: max * s,
            },
        };
        Some((index, scaled))
    }
}

/// Un instrumento sintetizado.
#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub name: &'static str,
    /// Formas de onda que admite (la primera, la de por defecto).
    pub waves: &'static [Wave],
    /// Raíz por defecto (nota MIDI).
    pub root: i32,
    pub params: &'static [PresetParam],
    /// El patch con sus valores por defecto y la raíz dada.
    build: fn(f32) -> Patch,
}

impl Preset {
    pub const fn new(
        name: &'static str,
        waves: &'static [Wave],
        root: i32,
        params: &'static [PresetParam],
        build: fn(f32) -> Patch,
    ) -> Preset {
        Preset {
            name,
            waves,
            root,
            params,
            build,
        }
    }

    /// El patch con sus valores por defecto, con la raíz en `root` (nota
    /// MIDI).
    pub fn patch(&self, root: f32) -> Patch {
        (self.build)(root)
    }

    pub fn param(&self, name: &str) -> Option<&'static PresetParam> {
        self.params.iter().find(|p| p.name == name)
    }
}

/// El bloque sub, en cualquier bajo: nivel, divisor, pan y saturación
/// (su forma de onda, `sub_wave`, es un nombre: la lee el script). Ver
/// [`super::SubNote`].
pub const SUB_BLOCK: [PresetParam; 4] = [
    PresetParam {
        name: "sub",
        target: Target::Param(super::SUB),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "sub_div",
        target: Target::SubDiv,
        scale: 1.0,
        min: 1.0,
        max: super::MAX_SUB_DIV as f32,
        default: 2.0,
    },
    PresetParam {
        name: "sub_pan",
        target: Target::Param(super::SUB_PAN),
        scale: 1.0,
        min: -1.0,
        max: 1.0,
        default: 0.0,
    },
    PresetParam {
        name: "sub_drive",
        target: Target::Param(super::SUB_DRIVE),
        scale: 1.0,
        min: 0.0,
        max: 1.0,
        default: 0.0,
    },
];

/// Los parámetros propios de un preset seguidos de los del bloque sub
/// (`C` = `A` + 4).
pub(crate) const fn with_sub_block<const A: usize, const C: usize>(
    own: [PresetParam; A],
) -> [PresetParam; C] {
    assert!(C == A + SUB_BLOCK.len());
    let mut out = [SUB_BLOCK[0]; C];
    let mut i = 0;
    while i < A {
        out[i] = own[i];
        i += 1;
    }
    while i < C {
        out[i] = SUB_BLOCK[i - A];
        i += 1;
    }
    out
}

/// Un sonido de partida de un instrumento (`kick{ preset = "techno" }`,
/// `fm{ preset = "campana" }`): su raíz y los valores de algunos de sus
/// parámetros (los demás, los de siempre).
#[derive(Debug, Clone, Copy)]
pub struct Sound {
    /// Los parámetros del instrumento (donde se buscan los de `values`).
    pub params: &'static [PresetParam],
    pub name: &'static str,
    /// Qué es, para la guía y la ayuda.
    pub summary: &'static str,
    /// Raíz (nota MIDI).
    pub root: i32,
    pub values: &'static [(&'static str, f32)],
}

impl Sound {
    /// Pone sus valores en el patch (su raíz la pone quien lo llama).
    pub fn apply(&self, patch: &mut Patch) {
        for &(name, value) in self.values {
            self.params
                .iter()
                .find(|p| p.name == name)
                .expect("cada valor de un sonido es un parámetro de su instrumento")
                .set(patch, value);
        }
    }
}

/// Los instrumentos sintetizados.
pub const PRESETS: [&Preset; 10] = [
    &super::acid::PRESET,
    &super::sub::PRESET,
    &super::subharm::PRESET,
    &super::sh101::PRESET,
    &super::kick::PRESET,
    &super::fm::PRESET,
    &super::snare::PRESET,
    &super::hat::PRESET,
    &super::clap::PRESET,
    &super::tom::PRESET,
];

/// El preset que se llama `name`.
pub fn preset(name: &str) -> Option<&'static Preset> {
    PRESETS.into_iter().find(|p| p.name == name)
}

/// Llena el patch con los valores por defecto de los parámetros.
pub(crate) fn defaults(patch: &mut Patch, params: &[PresetParam]) {
    for p in params {
        p.set(patch, p.default);
    }
}
