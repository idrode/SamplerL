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
    ACCENT, Block, CUTOFF, FEEDBACK, FilterMode, LEVEL, OP_FINE, OP_LEVEL, PAN, Voice,
    constant_power, sin_cycles,
};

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
        let rate = sr;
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
            let bend = if b.expr {
                b.bend.0 + (b.bend.1 - b.bend.0) * t
            } else {
                0.0
            };
            let note = self.pitch + bend;
            let base = 440.0 * ((note - 69.0) / 12.0).exp2();
            // Nivel y frecuencia de cada operador en esta muestra.
            let mut level = [0.0f32; OPS];
            let mut dt = [0.0f64; OPS];
            for k in 0..n {
                let op = &fm.ops[k];
                let env = self.op_env[k].next(&b.fm_rates[k]);
                let hz = op.fixed.unwrap_or(base * op.ratio) * (p(OP_FINE[k]) / 1200.0).exp2();
                let carrier = algo.carriers & (1 << k) != 0;
                let scale = if carrier { 1.0 } else { MAX_INDEX };
                level[k] = p(OP_LEVEL[k]) * env * scale * nyquist_gain(hz, rate);
                dt[k] = (hz / rate) as f64;
            }
            let fb = p(FEEDBACK) * MAX_FEEDBACK;
            let mut y = [0.0f32; OPS];
            let mut x = 0.0f32;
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
                    x += y[k];
                }
                let next = self.osc[k].phase + dt[k];
                self.osc[k].phase = next - next.floor();
            }
            // Sin continua (la realimentación la crea) y el paso bajo.
            x = self.filter[0].hp.next(x, b.kick_dc);
            let lp = warp(p(CUTOFF), sr);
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
