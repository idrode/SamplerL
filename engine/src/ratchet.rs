//! Rampas a lo largo de un redoble (`xr8{vol=0.3..1,pitch=0..7}`): el paso
//! se divide en N golpes (el retrigger de siempre, `rN`, en posiciones
//! exactas del compás) y cada uno toma su parte de la rampa, del primero
//! al último.
//!
//! Todo se resuelve **al cargar**, en el hilo de control: [`Ramp::expand`]
//! da una tabla de N golpes ([`SubHit`]) con el volumen, el factor de
//! velocidad de lectura y lo que cambia del golpe de un bombo o de una
//! percusión ya calculados; el motor solo lee la entrada de cada golpe
//! (ni una potencia ni una interpolación en el hilo de audio). Las tablas
//! van en el patrón, sin repetirlas, como los efectos de paso.

use crate::sequencer::{MAX_GAIN, MAX_RETRIG, MAX_SEMITONES};
use crate::synth::perc::DrumNote;
use crate::synth::{KickNote, PARAMS};

/// Parámetros del golpe que un redoble puede recorrer a la vez.
pub const RAMP_PARAMS: usize = 4;

/// Tablas de redoble distintas en un patrón, como mucho (cada una, 16
/// golpes).
pub const MAX_RAMPS: usize = 256;

/// Adónde van los parámetros de una rampa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RampTarget {
    /// A ninguno (un redoble de cortes o de un instrumento: solo `vol` y
    /// `pitch`).
    #[default]
    None,
    /// A lo que cambia el golpe de un bombo ([`KickNote`]).
    Kick,
    /// A lo que cambia el golpe de una percusión ([`DrumNote`]).
    Drum,
}

/// Lo que recorre un redoble, del primer golpe al último (lo escrito en
/// el paso).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ramp {
    /// Volumen de cada golpe (multiplica el del paso).
    pub gain: Option<(f32, f32)>,
    /// Semitonos de más de cada golpe (se suman a los del paso).
    pub semitones: Option<(f32, f32)>,
    /// (parámetro del núcleo, desde, hasta); solo los `len` primeros.
    pub params: [(u8, f32, f32); RAMP_PARAMS],
    pub len: u8,
    pub target: RampTarget,
    /// Se escribió con una clave que solo es de la percusión (`snap`,
    /// `ruido`...), aunque vaya a un parámetro que comparte con el bombo:
    /// la carga no la deja en un bombo.
    pub drum_only: bool,
}

/// Un golpe de un redoble, ya resuelto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SubHit {
    /// Multiplica el volumen del paso.
    pub gain: f32,
    /// Multiplica la velocidad de lectura (la del paso y las del acorde).
    pub rate: f64,
    /// Lo que cambia del golpe (manda sobre lo del paso).
    pub kick: Option<KickNote>,
    pub drum: Option<DrumNote>,
}

impl SubHit {
    const PLAIN: SubHit = SubHit {
        gain: 1.0,
        rate: 1.0,
        kick: None,
        drum: None,
    };
}

/// La tabla de un redoble: un golpe por parte (las que sobran, sin
/// cambios).
pub(crate) type SubHits = [SubHit; MAX_RETRIG as usize];

impl Ramp {
    /// Los parámetros que recorre.
    pub fn values(&self) -> &[(u8, f32, f32)] {
        &self.params[..self.len as usize]
    }

    /// Añade un parámetro; error si ya estaba o no cabe.
    pub fn put(&mut self, param: usize, from: f32, to: f32) -> Result<(), &'static str> {
        if self.values().iter().any(|&(k, _, _)| k as usize == param) {
            return Err("ese parámetro ya tiene rampa");
        }
        if self.len as usize == RAMP_PARAMS {
            return Err("un redoble recorre como mucho 4 parámetros del golpe (más vol y pitch)");
        }
        self.params[self.len as usize] = (param as u8, from, to);
        self.len += 1;
        Ok(())
    }

    /// Comprueba los rangos con los semitonos del paso.
    pub fn validate(&self, semitones: f32) -> Result<(), &'static str> {
        if let Some((a, b)) = self.gain
            && !(0.0..=MAX_GAIN).contains(&a.min(b)) | !(0.0..=MAX_GAIN).contains(&a.max(b))
        {
            return Err("vol del redoble fuera de rango (0 a 4)");
        }
        if let Some((a, b)) = self.semitones {
            let range = -MAX_SEMITONES..=MAX_SEMITONES;
            if !range.contains(&(semitones + a)) || !range.contains(&(semitones + b)) {
                return Err("pitch del redoble fuera de rango (con el del paso, -36 a 36)");
            }
        }
        if self.len as usize > RAMP_PARAMS {
            return Err("un redoble recorre como mucho 4 parámetros del golpe");
        }
        if self.len > 0 && self.target == RampTarget::None {
            return Err("los parámetros del golpe solo se recorren en un bombo o una percusión");
        }
        for &(k, a, b) in self.values() {
            let Some(p) = PARAMS.get(k as usize) else {
                return Err("parámetro del redoble que no existe");
            };
            if ![a, b].iter().all(|v| (p.min..=p.max).contains(v)) {
                return Err("rampa del redoble fuera del rango de su parámetro");
            }
            if self.target == RampTarget::Kick
                && !KickNote::default()
                    .fields()
                    .iter()
                    .any(|&(i, _)| i == k as usize)
            {
                return Err("ese parámetro no lo cambia un paso del bombo");
            }
        }
        Ok(())
    }

    /// Los `count` golpes del redoble, con lo que el paso ya cambia del
    /// golpe (`kick`, `drum`) debajo: el primero con los valores de
    /// partida, el último con los de llegada y los de en medio repartidos
    /// en línea recta.
    pub(crate) fn expand(
        &self,
        count: u8,
        kick: Option<KickNote>,
        drum: Option<DrumNote>,
    ) -> Result<SubHits, &'static str> {
        let mut out = [SubHit::PLAIN; MAX_RETRIG as usize];
        let n = count.clamp(1, MAX_RETRIG) as usize;
        for (i, hit) in out.iter_mut().enumerate().take(n) {
            let u = if n > 1 {
                i as f32 / (n - 1) as f32
            } else {
                0.0
            };
            let lerp = |(a, b): (f32, f32)| a + (b - a) * u;
            if let Some(g) = self.gain {
                hit.gain = lerp(g);
            }
            if let Some(s) = self.semitones {
                hit.rate = (lerp(s) as f64 / 12.0).exp2();
            }
            match self.target {
                RampTarget::None => {}
                RampTarget::Kick => {
                    let mut note = kick.unwrap_or_default();
                    for &(k, a, b) in self.values() {
                        let v = Some(lerp((a, b)));
                        match k as usize {
                            crate::synth::SWEEP => note.sweep = v,
                            crate::synth::SWEEP_TIME => note.sweep_t = v,
                            crate::synth::KICK_DECAY => note.decay = v,
                            crate::synth::TAIL => note.tail = v,
                            crate::synth::CLICK => note.click = v,
                            crate::synth::CUTOFF => note.cutoff = v,
                            _ => return Err("ese parámetro no lo cambia un paso del bombo"),
                        }
                    }
                    hit.kick = Some(note);
                }
                RampTarget::Drum => {
                    let mut note = drum.unwrap_or_default();
                    for &(k, a, b) in self.values() {
                        note.put(k as usize, lerp((a, b)))?;
                    }
                    hit.drum = Some(note);
                }
            }
        }
        Ok(out)
    }
}

/// El golpe número `index` (desde 0) de un redoble con su tabla: el
/// volumen, la velocidad de lectura y lo que cambia del golpe.
pub(crate) fn apply(hit: &mut crate::sequencer::Trigger, table: &SubHits, index: u8) {
    let Some(sub) = table.get(index as usize) else {
        return;
    };
    hit.playback.gain *= sub.gain;
    if sub.rate != 1.0 {
        hit.playback.rate *= sub.rate;
        for rate in hit.chord.iter_mut().flatten() {
            *rate *= sub.rate;
        }
    }
    if sub.kick.is_some() {
        hit.kick = sub.kick;
    }
    if sub.drum.is_some() {
        hit.drum = sub.drum;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_spreads_from_the_first_hit_to_the_last() {
        let mut ramp = Ramp {
            gain: Some((0.25, 1.0)),
            semitones: Some((0.0, 12.0)),
            target: RampTarget::Drum,
            ..Ramp::default()
        };
        ramp.put(crate::synth::KICK_DECAY, 20.0, 200.0).unwrap();
        ramp.validate(0.0).unwrap();
        let t = ramp.expand(4, None, None).unwrap();
        assert_eq!(t[0].gain, 0.25);
        assert_eq!(t[3].gain, 1.0);
        assert!((t[1].gain - 0.5).abs() < 1e-6);
        assert_eq!(t[0].rate, 1.0);
        assert!((t[3].rate - 2.0).abs() < 1e-12);
        let decay = |i: usize| t[i].drum.unwrap().get(crate::synth::KICK_DECAY).unwrap();
        assert_eq!((decay(0), decay(3)), (20.0, 200.0));
        assert!((decay(2) - 140.0).abs() < 1e-4);
        // Lo que sobra, sin cambios.
        assert_eq!(t[4], SubHit::PLAIN);
    }

    #[test]
    fn a_ramp_out_of_range_is_an_error() {
        let ramp = Ramp {
            semitones: Some((0.0, 30.0)),
            ..Ramp::default()
        };
        assert!(ramp.validate(10.0).is_err());
        let mut ramp = Ramp {
            target: RampTarget::Kick,
            ..Ramp::default()
        };
        ramp.put(crate::synth::DROP, 0.0, 1.0).unwrap();
        assert!(ramp.validate(0.0).is_err());
    }
}
