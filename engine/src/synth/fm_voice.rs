//! El camino de la voz FM ([`super::fm::Fm`]): modulación de fase con el
//! seno portable ([`super::sin_cycles`]).
//!
//! Por muestra, los operadores se calculan del número más alto al 1 (cada
//! uno solo lo modulan los de número mayor). La salida de un modulador va
//! en radianes (`nivel · MAX_INDEX · envolvente · seno`) y se suma a la
//! fase de los que modula; la de una portadora es su volumen. El operador
//! con realimentación se modula a sí mismo con la media de sus dos últimas
//! salidas (sin ella, con mucha realimentación oscila entre dos valores).
//! Cada fase se acumula desde su frecuencia (`fase += f/fs`, en `f64`).

use super::filter::warp;
use super::fm::{Fm, MAX_FEEDBACK, MAX_INDEX, OPS};
use super::{
    ACCENT, Block, CUTOFF, FEEDBACK, FilterMode, LEVEL, LFO_PITCH, LFO_RATE, OP_FINE, OP_LEVEL,
    PAN, Voice, constant_power, sin_cycles,
};

/// El nivel de un operador con la velocidad `v` (el volumen de la nota, de
/// 0 a 4) y su sensibilidad `vel`: con 0, igual con cualquiera; con 1, el
/// nivel la sigue (`@0.5` lo deja a la mitad).
pub fn velocity_scale(vel: f32, v: f32) -> f32 {
    1.0 - vel * (1.0 - v)
}

/// El nivel de un operador en la nota `note` con su seguimiento de
/// teclado `key`: con 1, la mitad por cada octava por encima de C4 (y el
/// doble por cada una por debajo, como mucho el doble).
pub fn key_scale(key: f32, note: f32) -> f32 {
    (-(key * (note - 60.0) / 12.0)).exp2().min(2.0)
}

/// Lo que se apaga un operador cerca de Nyquist: suena entero hasta el 40 %
/// de la frecuencia de muestreo (la de dentro, con `quality = 2`) y se calla
/// al llegar al 50 % (más arriba se plegaría).
fn nyquist_gain(hz: f32, rate: f32) -> f32 {
    ((0.5 * rate - hz) / (0.1 * rate)).clamp(0.0, 1.0)
}

impl Voice {
    /// Suma la voz FM en `out`.
    pub(super) fn render_fm(&mut self, out: &mut [f32], b: &Block, fm: &Fm) {
        let patch = b.patch;
        let algo = fm.algorithm();
        let n = algo.ops;
        let frames = out.len() / 2;
        let step = 1.0 / frames as f32;
        let sr = b.sample_rate;
        // Con `quality` 2, los operadores van al doble y se diezman.
        let twice = fm.quality == 2;
        let rate = if twice { 2.0 * sr } else { sr };
        // Lo que no cambia en el bloque: la velocidad, el teclado (con la
        // altura del principio del bloque) y el fino, en sus dos extremos.
        let v = self.gain;
        let mut scale = [0.0f32; OPS];
        let mut fine = [(1.0f32, 1.0f32); OPS];
        for k in 0..n {
            let op = &fm.ops[k];
            scale[k] = velocity_scale(op.vel, v) * key_scale(op.key, self.pitch);
            fine[k] = (
                (b.from[OP_FINE[k]] / 1200.0).exp2(),
                (b.to[OP_FINE[k]] / 1200.0).exp2(),
            );
        }
        let vib_frames = fm.vib_delay_ms / 1000.0 * sr;
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if !self.active {
                break;
            }
            let t = i as f32 * step;
            let p = |k: usize| b.from[k] + (b.to[k] - b.from[k]) * t;
            if self.gate != super::HELD {
                if self.gate == 0 {
                    self.release(false);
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
            // El vibrato: un seno de `vib_hz`, `vib_prof` semitonos, que
            // sube desde 0 en `vib_ret` ms.
            let depth = p(LFO_PITCH);
            let vib = if depth > 0.0 {
                let ramp = if vib_frames > 0.0 {
                    (self.fm_frames as f32 / vib_frames).min(1.0)
                } else {
                    1.0
                };
                let next = self.lfo_phase + p(LFO_RATE) as f64 / sr as f64;
                self.lfo_phase = next - next.floor();
                sin_cycles(self.lfo_phase as f32) * depth * ramp
            } else {
                0.0
            };
            self.fm_frames = self.fm_frames.saturating_add(1);
            let note = self.pitch + bend + vib;
            let base = 440.0 * ((note - 69.0) / 12.0).exp2();
            // Nivel y frecuencia de cada operador en esta muestra.
            let mut level = [0.0f32; OPS];
            let mut dt = [0.0f64; OPS];
            for k in 0..n {
                let op = &fm.ops[k];
                let env = self.op_env[k].next(&b.fm_rates[k]);
                let hz =
                    op.fixed.unwrap_or(base * op.ratio) * (fine[k].0 + (fine[k].1 - fine[k].0) * t);
                let carrier = algo.carriers & (1 << k) != 0;
                let index = if carrier { 1.0 } else { MAX_INDEX };
                // El índice, como mucho el máximo (la velocidad sube de 1).
                let amount = (p(OP_LEVEL[k]) * scale[k]).min(1.0);
                level[k] = amount * env * index * nyquist_gain(hz, rate);
                dt[k] = (hz / rate) as f64;
            }
            let fb = p(FEEDBACK) * MAX_FEEDBACK;
            let mut x = 0.0f32;
            for _ in 0..if twice { 2 } else { 1 } {
                let mut y = [0.0f32; OPS];
                let mut sum = 0.0f32;
                for k in (0..n).rev() {
                    let mut m = 0.0f32;
                    for (j, &yj) in y.iter().enumerate() {
                        if algo.mods[k] & (1 << j) != 0 {
                            m += yj;
                        }
                    }
                    if k == algo.feedback && fb > 0.0 {
                        m += fb * 0.5 * (self.fb_hist[0] + self.fb_hist[1]);
                    }
                    let phase = self.osc[k].phase as f32;
                    let s = sin_cycles(phase + m * (1.0 / std::f32::consts::TAU));
                    if k == algo.feedback {
                        self.fb_hist = [s, self.fb_hist[0]];
                    }
                    y[k] = s * level[k];
                    if algo.carriers & (1 << k) != 0 {
                        sum += y[k];
                    }
                    let next = self.osc[k].phase + dt[k];
                    self.osc[k].phase = next - next.floor();
                }
                if twice {
                    self.down[0].push(sum);
                } else {
                    x = sum;
                }
            }
            if twice {
                x = self.down[0].output();
            }
            // Sin continua (la realimentación la crea) y el paso bajo.
            x = self.filter[0].hp.next(x, b.kick_dc);
            let lp = warp(self.kick_note.cutoff.unwrap_or_else(|| p(CUTOFF)), sr);
            x = self.filter[0].next(x, lp, 0.0, FilterMode::Lowpass);
            let accent = 1.0 + patch.accent.gain * p(ACCENT) * self.accent;
            let mut gain = accent * patch.level * p(LEVEL);
            if b.expr {
                gain *= b.gain.0 + (b.gain.1 - b.gain.0) * t;
            }
            let x = x * gain;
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
            // Se apaga cuando todas sus portadoras han acabado.
            let sounding =
                (0..n).any(|k| algo.carriers & (1 << k) != 0 && !self.op_env[k].is_idle());
            if !sounding {
                self.active = false;
            }
        }
    }
}
