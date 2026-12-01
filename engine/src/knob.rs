//! Mandos MIDI asignados a parámetros (MIDI learn). Un mando mueve un
//! parámetro de efecto de una pista, su volumen, pan o envíos, un
//! parámetro de los buses o de un sintetizador, entre un mínimo y un máximo
//! con su curva.
//!
//! - **La tabla** ([`Knobs`]) entra con el lote, al empezar el compás (va con
//!   la canción: sus índices son los de sus pistas y sus efectos).
//! - **El valor** ([`crate::Controller::move_knob`]) entra ya: cada trozo
//!   lo sigue con un polo de [`KNOB_SMOOTHING_SECONDS`] (los 128 pasos de un
//!   CC no se oyen como escalones) y después el parámetro tiene su
//!   suavizado de siempre (~5 ms).
//! - **Quién manda**: el mando entra en [`TAKEOVER_SECONDS`] desde que se
//!   mueve. Sobre un parámetro con curva (`ramp`, `lfo`, `macro`), cuando
//!   lleva [`HOLD_SECONDS`] quieto devuelve el control en
//!   [`RETURN_SECONDS`]; sobre un valor fijo se queda donde se dejó
//!   ([`KnobMap::latch`]).
//!
//! - **El gesto** ([`GESTURES`] ranuras): para ajustar un número del código
//!   con el ratón mientras suena. Cada ranura es un parámetro (un número
//!   puede mover varios: una variable que va a dos sitios). Su destino entra
//!   ya ([`crate::Controller::gesture`]), no al compás; manda sobre los
//!   mandos MIDI del mismo parámetro y se queda donde se deja. Se retira con
//!   el lote de la carga que trae el texto con el valor nuevo
//!   ([`crate::Batch::release_gestures`]), al empezar el compás: el
//!   parámetro pasa de su valor al mismo valor escrito. Quitado o retirado,
//!   no salta: su peso baja a 0 en [`GESTURE_RETURN_SECONDS`] (si el valor
//!   escrito no coincide con el último en vivo, es un empalme suavizado).
//!   Desde el hilo de control, [`LiveQueue`] junta los valores que llegan
//!   antes de poder mandarlos (solo cuenta el último de cada ranura) y los
//!   manda a [`LIVE_RATE`] por segundo como mucho.
//!
//! Todo es de tamaño fijo y `Copy`: el hilo de audio no reserva nada.

use crate::automation::mix;

/// Mandos asignados como mucho.
pub const MAX_KNOBS: usize = 16;
/// Ranuras del gesto (ajustar un número con el ratón), tras los mandos: los
/// parámetros que un mismo gesto puede mover a la vez.
pub const GESTURES: usize = 8;
/// Mandos y gesto.
const SLOTS: usize = MAX_KNOBS + GESTURES;
/// Lo que tarda un gesto quitado o retirado en devolver el parámetro a su
/// valor (fundido del peso, sin salto).
pub const GESTURE_RETURN_SECONDS: f32 = 0.02;
/// Valores del gesto por segundo como mucho (por ranura) desde el hilo de
/// control ([`LiveQueue`]).
pub const LIVE_RATE: f32 = 60.0;
/// Lo que tarda el valor del mando en seguir al CC.
pub const KNOB_SMOOTHING_SECONDS: f32 = 0.03;
/// Lo que tarda el mando en mandar desde que se mueve.
pub const TAKEOVER_SECONDS: f32 = 0.03;
/// El gesto llega a unos 30 valores por segundo (no los 128 escalones de
/// un CC): se suaviza menos, para que se oiga antes.
pub const GESTURE_SMOOTHING_SECONDS: f32 = 0.015;
pub const GESTURE_TAKEOVER_SECONDS: f32 = 0.01;
/// Quieto este tiempo, un mando sobre una curva la suelta...
pub const HOLD_SECONDS: f32 = 1.5;
/// ... y la curva vuelve a mandar en esto.
pub const RETURN_SECONDS: f32 = 0.5;

/// Qué mueve un mando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobTarget {
    /// El parámetro `param` del efecto de la ranura `slot` de la pista.
    Fx { track: u8, slot: u8, param: u8 },
    /// Volumen, pan o envío de la pista (índices de
    /// [`crate::automation::MixCurves`]).
    Mix { track: u8, index: u8 },
    /// Un parámetro de los buses (índices de [`crate::bus::BusCurves`]).
    Bus { param: u8 },
    /// Un parámetro del sintetizador de la pista (índices de
    /// [`crate::synth::SynthCurves`]).
    Synth { track: u8, param: u8 },
}

/// Cómo va el mando de su mínimo a su máximo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnobCurve {
    /// En línea recta.
    #[default]
    Linear,
    /// En escala logarítmica (frecuencias, tiempos): la mitad del mando es
    /// la media geométrica. Con un extremo de 0 o menos, en línea recta.
    Log,
    /// Al cuadrado: más fino cerca del mínimo.
    Square,
}

/// Un mando asignado.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnobMap {
    pub target: KnobTarget,
    pub min: f32,
    pub max: f32,
    pub curve: KnobCurve,
    /// El parámetro no tiene curva: el mando se queda donde se deja (no
    /// devuelve el control).
    pub latch: bool,
}

impl KnobMap {
    /// El valor del parámetro con el mando en `t` (de 0 a 1).
    pub fn value(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self.curve {
            KnobCurve::Linear => mix(self.min, self.max, t, false),
            KnobCurve::Log => mix(self.min, self.max, t, self.min > 0.0 && self.max > 0.0),
            KnobCurve::Square => mix(self.min, self.max, t * t, false),
        }
    }
}

/// La tabla de mandos: el índice es el del mando.
pub type Knobs = [Option<KnobMap>; MAX_KNOBS];

/// Lo que mandan los mandos en un trozo: por cada uno, su destino, el
/// valor del parámetro y cuánto manda (0: nada, 1: todo).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KnobLive {
    entries: [Option<(KnobTarget, f32, f32)>; SLOTS],
}

impl KnobLive {
    /// El valor y el peso del mando que mueve `target`, si alguno manda
    /// (el gesto, antes que los mandos).
    pub fn find(&self, target: KnobTarget) -> Option<(f32, f32)> {
        self.entries[MAX_KNOBS..]
            .iter()
            .chain(&self.entries[..MAX_KNOBS])
            .flatten()
            .find(|(t, _, _)| *t == target)
            .map(|&(_, v, w)| (v, w))
    }

    /// `base` (el valor fijo, o el de su curva ahora) con el mando que
    /// mueve `target` encima, según cuánto mande (`log`: el parámetro se
    /// mueve en escala logarítmica).
    pub fn apply(&self, target: KnobTarget, base: f32, log: bool) -> f32 {
        match self.find(target) {
            Some((value, weight)) => mix(base, value, weight, log),
            None => base,
        }
    }

    /// Algún mando manda ahora en lo que cumple `what`.
    pub fn any(&self, what: impl Fn(KnobTarget) -> bool) -> bool {
        self.entries.iter().flatten().any(|&(t, _, _)| what(t))
    }

    /// Algún mando manda en los efectos de la pista `track`.
    pub fn on_fx(&self, track: usize) -> bool {
        self.any(|t| matches!(t, KnobTarget::Fx { track: k, .. } if k as usize == track))
    }

    /// Algún mando manda en el volumen, el pan o los envíos de `track`.
    pub fn on_mix(&self, track: usize) -> bool {
        self.any(|t| matches!(t, KnobTarget::Mix { track: k, .. } if k as usize == track))
    }

    /// Algún mando manda en los buses.
    pub fn on_buses(&self) -> bool {
        self.any(|t| matches!(t, KnobTarget::Bus { .. }))
    }
}

/// Los mandos en el motor: la tabla que suena, la que espera al compás, y
/// el estado de cada uno.
#[derive(Debug, Clone, Copy)]
pub(crate) struct KnobState {
    pub map: Knobs,
    pub pending: Option<Knobs>,
    pub staged: Option<Knobs>,
    /// Las ranuras del gesto (ver la cabecera), las que se están yendo
    /// (fundido del peso) y las que un lote retira al compás (una máscara).
    gesture: [Option<KnobMap>; GESTURES],
    leaving: [bool; GESTURES],
    pub release_pending: u8,
    pub release_staged: u8,
    /// Lo último que llegó del CC (0 a 1) y lo que suena (suavizado).
    value: [f32; SLOTS],
    smoothed: [f32; SLOTS],
    /// Cuánto manda cada uno, y frames desde que se movió por última vez
    /// (`None`: no se ha movido nunca).
    weight: [f32; SLOTS],
    idle: [Option<u64>; SLOTS],
}

impl Default for KnobState {
    fn default() -> Self {
        KnobState {
            map: [None; MAX_KNOBS],
            pending: None,
            staged: None,
            gesture: [None; GESTURES],
            leaving: [false; GESTURES],
            release_pending: 0,
            release_staged: 0,
            value: [0.0; SLOTS],
            smoothed: [0.0; SLOTS],
            weight: [0.0; SLOTS],
            idle: [None; SLOTS],
        }
    }
}

impl KnobState {
    /// El mando `index` se ha movido a `value` (de 0 a 1).
    pub fn moved(&mut self, index: usize, value: f32) {
        if index >= SLOTS {
            return;
        }
        // La primera vez, sin glide desde 0: desde donde está.
        if self.idle[index].is_none() {
            self.smoothed[index] = value;
        }
        self.value[index] = value;
        self.idle[index] = Some(0);
    }

    /// Entra la tabla nueva (al empezar el compás). Un mando que cambia de
    /// destino empieza sin mandar.
    pub fn set_map(&mut self, map: Knobs) {
        for (i, (old, new)) in self.map.iter().zip(map.iter()).enumerate() {
            if old.map(|m| m.target) != new.map(|m| m.target) {
                self.weight[i] = 0.0;
            }
        }
        self.map = map;
    }

    /// La ranura `slot` del gesto: su destino (`None` lo quita, con un
    /// fundido) y su valor (de 0 a 1). Un destino nuevo empieza desde el
    /// valor, sin glide.
    pub fn set_gesture(&mut self, slot: usize, map: Option<KnobMap>, value: f32) {
        if slot >= GESTURES {
            return;
        }
        let i = MAX_KNOBS + slot;
        let bit = 1u8 << slot;
        match map {
            Some(map) => {
                if self.gesture[slot].map(|m| m.target) != Some(map.target) {
                    self.weight[i] = 0.0;
                    self.idle[i] = None;
                }
                // Otro valor antes de que entre la carga que lo retiraba:
                // manda él, y su carga lo retirará.
                self.release_pending &= !bit;
                self.release_staged &= !bit;
                self.leaving[slot] = false;
                self.gesture[slot] = Some(map);
                self.moved(i, value);
            }
            None => {
                self.release_pending &= !bit;
                self.release_staged &= !bit;
                if self.gesture[slot].is_some() {
                    self.leaving[slot] = true;
                }
            }
        }
    }

    /// Al empezar el compás: las ranuras que pidió un lote se retiran (con
    /// su fundido).
    pub fn release_due(&mut self) {
        let mask = std::mem::take(&mut self.release_pending);
        for slot in 0..GESTURES {
            if mask & (1 << slot) != 0 {
                self.set_gesture(slot, None, 0.0);
            }
        }
    }

    /// Alguna ranura del gesto tiene destino (también yéndose).
    pub fn gesturing(&self) -> bool {
        self.gesture.iter().any(Option::is_some)
    }

    fn map_of(&self, i: usize) -> Option<KnobMap> {
        if i >= MAX_KNOBS {
            self.gesture[i - MAX_KNOBS]
        } else {
            self.map[i]
        }
    }

    /// Avanza `frames` frames y da lo que mandan en ese trozo. Sin mandos
    /// asignados ni gesto, nada (y nada que calcular).
    pub fn advance(&mut self, frames: usize, sample_rate: u32) -> KnobLive {
        let mut live = KnobLive::default();
        if !self.gesturing() && self.map.iter().all(Option::is_none) {
            return live;
        }
        let rate = sample_rate as f32;
        let n = frames as f32;
        let follow = 1.0 - (-n / (KNOB_SMOOTHING_SECONDS * rate)).exp();
        let gesture_follow = 1.0 - (-n / (GESTURE_SMOOTHING_SECONDS * rate)).exp();
        let hold = (HOLD_SECONDS * rate) as u64;
        for i in 0..SLOTS {
            let Some(map) = self.map_of(i) else { continue };
            let Some(idle) = self.idle[i] else { continue };
            let gesture = i >= MAX_KNOBS;
            let (follow, takeover) = if gesture {
                (gesture_follow, GESTURE_TAKEOVER_SECONDS)
            } else {
                (follow, TAKEOVER_SECONDS)
            };
            self.smoothed[i] += (self.value[i] - self.smoothed[i]) * follow;
            if gesture && self.leaving[i - MAX_KNOBS] {
                self.weight[i] = (self.weight[i] - n / (GESTURE_RETURN_SECONDS * rate)).max(0.0);
                if self.weight[i] == 0.0 {
                    let slot = i - MAX_KNOBS;
                    self.gesture[slot] = None;
                    self.leaving[slot] = false;
                    self.idle[i] = None;
                    continue;
                }
            } else if idle < hold || map.latch {
                self.weight[i] = (self.weight[i] + n / (takeover * rate)).min(1.0);
            } else {
                self.weight[i] = (self.weight[i] - n / (RETURN_SECONDS * rate)).max(0.0);
            }
            self.idle[i] = Some(idle.saturating_add(frames as u64));
            if self.weight[i] > 0.0 {
                live.entries[i] = Some((map.target, map.value(self.smoothed[i]), self.weight[i]));
            }
        }
        live
    }

    /// Lo que mandan ahora, sin avanzar.
    #[cfg(test)]
    pub fn live(&self) -> KnobLive {
        let mut live = KnobLive::default();
        for i in 0..SLOTS {
            if let Some(map) = self.map_of(i)
                && self.weight[i] > 0.0
            {
                live.entries[i] = Some((map.target, map.value(self.smoothed[i]), self.weight[i]));
            }
        }
        live
    }
}

/// Lo que espera turno en una ranura del gesto.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Waiting {
    Set(KnobMap, f32),
    Clear,
}

/// La cola del gesto en el hilo de control: junta lo que llega (solo
/// cuenta lo último de cada ranura) y lo manda por la cola de órdenes del
/// motor a [`LIVE_RATE`] por segundo como mucho por ranura. Si la cola de
/// órdenes está llena, lo de esa ranura sigue esperando (y lo que llegue
/// después lo sustituye): nunca bloquea, y es de tamaño fijo.
#[derive(Debug, Clone, Copy, Default)]
pub struct LiveQueue {
    waiting: [Option<Waiting>; GESTURES],
    sent: [Option<std::time::Instant>; GESTURES],
    /// Valores sustituidos por otro antes de salir (para los tests).
    merged: u64,
    /// Órdenes mandadas al motor.
    delivered: u64,
}

impl LiveQueue {
    /// La ranura `slot` a `value` (de 0 a 1; lo que no es un número, 0)
    /// sobre `map`.
    pub fn set(&mut self, slot: usize, map: KnobMap, value: f32) {
        let value = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.put(slot, Waiting::Set(map, value));
    }

    /// Quita la ranura `slot` (con el fundido del motor).
    pub fn clear(&mut self, slot: usize) {
        self.put(slot, Waiting::Clear);
    }

    fn put(&mut self, slot: usize, what: Waiting) {
        if slot >= GESTURES {
            return;
        }
        if self.waiting[slot].replace(what).is_some() {
            self.merged += 1;
        }
    }

    /// Queda algo por mandar.
    pub fn pending(&self) -> bool {
        self.waiting.iter().any(Option::is_some)
    }

    /// Manda lo que espera y ya le toca (`now`); con `force`, todo lo que
    /// quepa, sin mirar el ritmo. Devuelve cuántas órdenes salieron.
    pub fn flush(
        &mut self,
        controller: &mut crate::Controller,
        now: std::time::Instant,
        force: bool,
    ) -> usize {
        let every = std::time::Duration::from_secs_f32(1.0 / LIVE_RATE);
        let mut out = 0;
        for slot in 0..GESTURES {
            let Some(what) = self.waiting[slot] else {
                continue;
            };
            let due =
                force || self.sent[slot].is_none_or(|s| now.saturating_duration_since(s) >= every);
            if !due {
                continue;
            }
            let result = match what {
                Waiting::Set(map, value) => controller.gesture(slot, Some(map), value),
                Waiting::Clear => controller.gesture(slot, None, 0.0),
            };
            match result {
                Ok(()) => {
                    self.waiting[slot] = None;
                    self.sent[slot] = Some(now);
                    self.delivered += 1;
                    out += 1;
                }
                // Llena: espera a la próxima vez.
                Err(crate::SendError::QueueFull) => break,
                // Un destino que no existe: se tira.
                Err(_) => self.waiting[slot] = None,
            }
        }
        out
    }

    /// Valores sustituidos antes de salir y órdenes mandadas.
    pub fn counts(&self) -> (u64, u64) {
        (self.merged, self.delivered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn cutoff(latch: bool) -> Knobs {
        let mut map = [None; MAX_KNOBS];
        map[0] = Some(KnobMap {
            target: KnobTarget::Fx {
                track: 0,
                slot: 0,
                param: 0,
            },
            min: 200.0,
            max: 8000.0,
            curve: KnobCurve::Log,
            latch,
        });
        map
    }

    #[test]
    fn curves_go_from_min_to_max() {
        let map = cutoff(false)[0].unwrap();
        assert_eq!(map.value(0.0), 200.0);
        assert_eq!(map.value(1.0), 8000.0);
        assert!((map.value(0.5) - (200.0f32 * 8000.0).sqrt()).abs() < 1.0);
        let lin = KnobMap {
            curve: KnobCurve::Linear,
            ..map
        };
        assert_eq!(lin.value(0.5), 4100.0);
        let sq = KnobMap {
            curve: KnobCurve::Square,
            ..map
        };
        assert_eq!(sq.value(0.5), 200.0 + 0.25 * 7800.0);
    }

    #[test]
    fn a_knob_takes_over_while_it_moves_and_gives_back_a_curve() {
        let mut state = KnobState::default();
        state.set_map(cutoff(false));
        let target = cutoff(false)[0].unwrap().target;
        // Sin moverlo, no manda.
        assert_eq!(state.advance(256, RATE).find(target), None);
        state.moved(0, 1.0);
        // Entra en 30 ms (1440 frames).
        let mut live = state.advance(256, RATE);
        assert!(live.find(target).unwrap().1 < 1.0);
        for _ in 0..6 {
            live = state.advance(256, RATE);
        }
        let (value, weight) = live.find(target).unwrap();
        assert_eq!((value, weight), (8000.0, 1.0));
        // Quieto hasta casi 1,5 s, sigue mandando; después suelta en 0,5 s.
        for _ in 0..(48_000 * 3 / 2 / 256 - 8) {
            live = state.advance(256, RATE);
        }
        assert_eq!(live.find(target).map(|f| f.1), Some(1.0));
        for _ in 0..(48_000 / 256 + 10) {
            live = state.advance(256, RATE);
        }
        assert_eq!(live.find(target), None);
        assert_eq!(live.apply(target, 1234.0, true), 1234.0);
    }

    #[test]
    fn on_a_fixed_value_it_stays_where_it_was_left() {
        let mut state = KnobState::default();
        state.set_map(cutoff(true));
        let target = cutoff(true)[0].unwrap().target;
        state.moved(0, 0.0);
        for _ in 0..(48_000 * 5 / 256) {
            state.advance(256, RATE);
        }
        assert_eq!(state.live().find(target), Some((200.0, 1.0)));
    }

    #[test]
    fn the_value_is_smoothed() {
        let mut state = KnobState::default();
        state.set_map(cutoff(false));
        let target = cutoff(false)[0].unwrap().target;
        state.moved(0, 0.0);
        state.advance(256, RATE);
        state.moved(0, 1.0);
        let first = state.advance(32, RATE).find(target).unwrap().0;
        // A 32 frames de un salto de todo el recorrido, apenas se ha movido.
        assert!(first > 200.0 && first < 300.0, "{first}");
        for _ in 0..100 {
            state.advance(256, RATE);
        }
        assert!((state.live().find(target).unwrap().0 - 8000.0).abs() < 1.0);
    }

    #[test]
    fn the_gesture_enters_now_wins_over_a_knob_and_leaves_with_the_batch() {
        let mut state = KnobState::default();
        state.set_map(cutoff(true));
        let target = cutoff(true)[0].unwrap().target;
        state.moved(0, 0.0);
        let gesture = KnobMap {
            min: 20.0,
            max: 20000.0,
            ..cutoff(true)[0].unwrap()
        };
        state.set_gesture(0, Some(gesture), 1.0);
        for _ in 0..20 {
            state.advance(256, RATE);
        }
        assert_eq!(state.live().find(target), Some((20000.0, 1.0)));
        // Quieto mucho tiempo, se queda (como un valor fijo).
        for _ in 0..(48_000 * 3 / 256) {
            state.advance(256, RATE);
        }
        assert_eq!(state.live().find(target), Some((20000.0, 1.0)));
        // El lote lo pide; hasta el compás, sigue.
        state.release_pending = 1;
        state.advance(256, RATE);
        assert_eq!(state.live().find(target).map(|f| f.0), Some(20000.0));
        state.release_due();
        // Se va con un fundido de 20 ms (960 frames), sin saltar.
        let leaving = state.advance(256, RATE).find(target).unwrap();
        assert_eq!(leaving.0, 20000.0);
        assert!(leaving.1 > 0.0 && leaving.1 < 1.0, "{leaving:?}");
        for _ in 0..4 {
            state.advance(256, RATE);
        }
        // Vuelve a mandar el mando MIDI.
        assert_eq!(state.live().find(target), Some((200.0, 1.0)));
        assert!(!state.gesturing());
        // Quitarlo ya también vale.
        state.set_gesture(0, Some(gesture), 0.0);
        state.set_gesture(0, None, 0.0);
        for _ in 0..5 {
            state.advance(256, RATE);
        }
        assert_eq!(state.live().find(target), Some((200.0, 1.0)));
        assert_eq!(state.release_pending, 0);
    }

    /// Lo que tarda el gesto en llegar al 90 % de un valor nuevo, en trozos
    /// de 128 frames (el bloque de la salida suele ser de 128 a 1024).
    #[test]
    fn the_gesture_reaches_a_new_value_in_tens_of_milliseconds() {
        let mut state = KnobState::default();
        let map = KnobMap {
            min: 0.0,
            max: 1.0,
            curve: KnobCurve::Linear,
            ..cutoff(true)[0].unwrap()
        };
        let target = map.target;
        let reach = |state: &mut KnobState, to: f32, from: f32| {
            let mut frames = 0;
            loop {
                let live = state.advance(128, RATE);
                frames += 128;
                let (v, w) = live.find(target).unwrap_or((0.0, 0.0));
                let heard = from + (v - from) * w;
                if (heard - from).abs() >= 0.9 * (to - from).abs() {
                    return frames as f32 * 1000.0 / RATE as f32;
                }
                assert!(frames < RATE as usize, "no llega");
            }
        };
        // Al empezar (el mando entra), y un cambio a mitad del gesto.
        state.set_gesture(0, Some(map), 1.0);
        let start = reach(&mut state, 1.0, 0.0);
        state.set_gesture(0, Some(map), 0.0);
        let change = reach(&mut state, 0.0, 1.0);
        eprintln!(
            "latencia del gesto en el motor: al entrar {start:.1} ms, un cambio {change:.1} ms"
        );
        assert!(start <= 12.0, "{start}");
        assert!(change <= 40.0, "{change}");
    }

    fn gain_map() -> KnobMap {
        KnobMap {
            target: KnobTarget::Mix { track: 0, index: 0 },
            min: 0.0,
            max: 1.0,
            curve: KnobCurve::Linear,
            latch: true,
        }
    }

    /// Lo que suena del gesto en el motor tras unos bloques.
    fn heard(engine: &mut crate::Engine, target: KnobTarget) -> Option<(f32, f32)> {
        let mut out = vec![0.0f32; 256 * 2];
        for _ in 0..60 {
            engine.process(&mut out, 2);
        }
        // El suavizado deja un resto de menos de una millonésima.
        engine
            .knobs_for_test()
            .live()
            .find(target)
            .map(|(v, w)| ((v * 1e4).round() / 1e4, w))
    }

    #[test]
    fn the_queue_merges_values_and_keeps_the_last() {
        let (mut controller, mut engine) = crate::new_engine(RATE);
        let mut queue = LiveQueue::default();
        let now = std::time::Instant::now();
        for v in [0.1, 0.2, 0.3, 0.4, 0.9] {
            queue.set(0, gain_map(), v);
        }
        assert_eq!(queue.flush(&mut controller, now, false), 1);
        assert_eq!(queue.counts(), (4, 1));
        assert_eq!(
            heard(&mut engine, gain_map().target).map(|h| h.0),
            Some(0.9)
        );
        // Dos ranuras, una orden cada una.
        let other = KnobMap {
            target: KnobTarget::Mix { track: 1, index: 0 },
            ..gain_map()
        };
        queue.set(0, gain_map(), 0.5);
        queue.set(1, other, 0.25);
        let later = now + std::time::Duration::from_millis(20);
        assert_eq!(queue.flush(&mut controller, later, false), 2);
        let live = {
            heard(&mut engine, gain_map().target);
            engine.knobs_for_test().live()
        };
        let near = |t: KnobTarget, v: f32| live.find(t).is_some_and(|h| (h.0 - v).abs() < 1e-4);
        assert!(near(gain_map().target, 0.5));
        assert!(near(other.target, 0.25));
    }

    #[test]
    fn the_queue_respects_its_rate_and_never_blocks_when_full() {
        let (mut controller, mut engine) = crate::new_engine(RATE);
        let mut queue = LiveQueue::default();
        let now = std::time::Instant::now();
        queue.set(0, gain_map(), 0.2);
        assert_eq!(queue.flush(&mut controller, now, false), 1);
        // Antes de 1/60 s, espera (y lo que llega lo sustituye).
        queue.set(0, gain_map(), 0.3);
        queue.set(0, gain_map(), 0.6);
        let soon = now + std::time::Duration::from_millis(5);
        assert_eq!(queue.flush(&mut controller, soon, false), 0);
        assert!(queue.pending());
        // La cola de órdenes llena: no sale, no bloquea, sigue esperando.
        while controller.move_knob(0, 0.5).is_ok() {}
        let late = now + std::time::Duration::from_millis(40);
        assert_eq!(queue.flush(&mut controller, late, false), 0);
        assert!(queue.pending());
        queue.set(0, gain_map(), 0.7);
        // El motor vacía la cola; entonces sale el último.
        let mut out = vec![0.0f32; 256 * 2];
        engine.process(&mut out, 2);
        assert_eq!(queue.flush(&mut controller, late, false), 1);
        assert!(!queue.pending());
        assert_eq!(
            heard(&mut engine, gain_map().target).map(|h| h.0),
            Some(0.7)
        );
    }

    #[test]
    fn the_queue_clamps_to_the_range_and_drops_nan() {
        let (mut controller, mut engine) = crate::new_engine(RATE);
        let mut queue = LiveQueue::default();
        let now = std::time::Instant::now();
        queue.set(0, gain_map(), 7.0);
        queue.flush(&mut controller, now, true);
        assert_eq!(
            heard(&mut engine, gain_map().target).map(|h| h.0),
            Some(1.0)
        );
        queue.set(0, gain_map(), f32::NAN);
        queue.flush(&mut controller, now, true);
        assert_eq!(
            heard(&mut engine, gain_map().target).map(|h| h.0),
            Some(0.0)
        );
        queue.set(0, gain_map(), f32::INFINITY);
        queue.flush(&mut controller, now, true);
        assert_eq!(
            heard(&mut engine, gain_map().target).map(|h| h.0),
            Some(0.0)
        );
        // Una ranura que no existe no hace nada.
        queue.set(GESTURES, gain_map(), 0.5);
        assert!(!queue.pending());
    }

    #[test]
    fn several_gesture_slots_move_their_own_parameter_and_leave_smoothly() {
        let mut state = KnobState::default();
        let a = gain_map();
        let b = KnobMap {
            target: KnobTarget::Synth { track: 2, param: 0 },
            ..gain_map()
        };
        state.set_gesture(0, Some(a), 1.0);
        state.set_gesture(3, Some(b), 0.5);
        for _ in 0..10 {
            state.advance(256, RATE);
        }
        assert_eq!(state.live().find(a.target), Some((1.0, 1.0)));
        assert_eq!(state.live().find(b.target), Some((0.5, 1.0)));
        // Retirar solo la 3: la 0 sigue.
        state.release_pending = 1 << 3;
        state.release_due();
        let mut last = 1.0;
        for _ in 0..10 {
            let w = state.advance(64, RATE).find(b.target).map_or(0.0, |f| f.1);
            // El peso baja poco a poco (un paso de 64 frames es ~7 %).
            assert!(last - w < 0.1, "{last} {w}");
            last = w;
        }
        for _ in 0..10 {
            state.advance(256, RATE);
        }
        assert_eq!(state.live().find(b.target), None);
        assert_eq!(state.live().find(a.target), Some((1.0, 1.0)));
        // Un valor nuevo cancela una retirada pendiente.
        state.release_pending = 1;
        state.set_gesture(0, Some(a), 0.2);
        state.release_due();
        for _ in 0..10 {
            state.advance(256, RATE);
        }
        assert!(state.live().find(a.target).is_some());
    }
}
