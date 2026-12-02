//! Ajustar un número mientras suena: **evaluación en sombra y diferencia**.
//!
//! Mientras dura el gesto de ajustar un número con el ratón, el texto con el
//! número nuevo se evalúa en un hilo aparte ([`Shadow`]) con los mismos
//! límites de memoria y tiempo que una carga, sin mandar nada al motor, y lo
//! que sale se compara con lo que suena ([`diff`]):
//!
//! - **Solo cambian valores de parámetros continuos que ya existen** (efectos
//!   de pista, volumen, pan, envíos, sintetizadores, buses), el valor de
//!   partida de una macro o los valores de los puntos de una lane: suenan en
//!   vivo ([`When::Live`]).
//! - **Cambian valores que cada golpe lee al nacer** (los de los pasos, la
//!   forma de los cortes, el pitch y el formante de la pista, el swing, los
//!   efectos por corte, los granos): el patrón de esa pista entra ya y lo
//!   oye el golpe siguiente ([`When::NextHit`]).
//! - **Cambia un parámetro que sigue una curva** (lane, `ramp`, `lfo`,
//!   macro): el valor escrito no se oye mientras la curva mande
//!   ([`When::Automated`]).
//! - **Cualquier otra diferencia es estructural** (pasos, cortes, pistas,
//!   efectos, tipos, longitudes, tempo, secciones...), o el script falla:
//!   no suena nada en vivo y el cambio entra al compás siguiente, como
//!   cualquier carga ([`Verdict::Bar`], con el motivo).
//!
//! Antes del primer valor, el texto de partida se evalúa igual y se
//! compara con lo que suena: si no sale lo mismo (azar sin semilla, o el
//! texto no es el cargado), la diferencia no dice nada fiable y el gesto
//! entero va al compás (o a lo que sepa seguro [`crate::live`]).
//!
//! La comparación no interpreta el texto: no importa si el número está
//! escrito tal cual, en una variable, en un bucle o en una expresión.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use engine::{KnobCurve, KnobMap, MAX_TRACKS, Pattern, SliceShape, Step};

use crate::learn::{self, Learned};
use crate::live::LiveTarget;
use crate::{ScriptError, ScriptHost, Song, TrackDef};

/// La pista del motor de cada nombre.
pub type Slots = [Option<String>; MAX_TRACKS];

/// Un parámetro continuo que cambia de valor: va a una ranura del gesto.
#[derive(Debug, Clone, PartialEq)]
pub struct KnobChange {
    /// `drums · lowpass.cutoff`.
    pub label: String,
    pub map: KnobMap,
    /// Dónde está en el rango del mando, antes y ahora (de 0 a 1).
    pub before: f32,
    pub after: f32,
    /// El valor nuevo, en sus unidades.
    pub value: f32,
}

/// El valor de partida de una macro (`macro_init`) cambia.
#[derive(Debug, Clone, PartialEq)]
pub struct MacroChange {
    pub index: usize,
    pub name: String,
    pub before: f32,
    pub after: f32,
}

/// Lo que cambia sin cambiar la estructura.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveDiff {
    pub knobs: Vec<KnobChange>,
    pub macros: Vec<MacroChange>,
    /// Las lanes cuyos puntos cambian de valor o de posición (su etiqueta).
    pub lanes: Vec<String>,
    /// Lo que cada golpe lee al nacer y cambia: la pista y qué.
    pub hits: Vec<(String, String)>,
    /// Parámetros con otro valor escrito que siguen una curva.
    pub automated: Vec<String>,
}

/// Cuándo se oye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// No cambia nada de lo que suena.
    Nothing,
    Live,
    NextHit,
    Automated,
}

impl LiveDiff {
    pub fn when(&self) -> When {
        if !self.hits.is_empty() {
            When::NextHit
        } else if !self.knobs.is_empty() || !self.macros.is_empty() || !self.lanes.is_empty() {
            When::Live
        } else if !self.automated.is_empty() {
            When::Automated
        } else {
            When::Nothing
        }
    }

    /// Las pistas con valores por golpe que cambian.
    pub fn hit_tracks(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (track, _) in &self.hits {
            if !out.contains(track) {
                out.push(track.clone());
            }
        }
        out
    }
}

/// Lo que dice la comparación.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Live(LiveDiff),
    /// Al compás siguiente, por esto.
    Bar(String),
}

/// Compara lo que suena (`old`, con las pistas del motor `slots`) con lo
/// que sale del texto nuevo (`new`).
pub fn diff(old: &Song, new: &Song, slots: &Slots) -> Verdict {
    match diff_song(old, new, slots) {
        Ok(d) => Verdict::Live(d),
        Err(why) => Verdict::Bar(why),
    }
}

fn diff_song(old: &Song, new: &Song, slots: &Slots) -> Result<LiveDiff, String> {
    let differs = |what: &str| Err(what.to_string());
    if !old.sections.is_empty() || !new.sections.is_empty() {
        return differs("la canción tiene secciones");
    }
    if old.variant.is_some() || new.variant.is_some() {
        return differs("la canción tiene variantes");
    }
    if old.bpm != new.bpm || old.tempo_ramp != new.tempo_ramp {
        return differs("cambia el tempo (entra al compás)");
    }
    if old.meter != new.meter {
        return differs("cambia el compás");
    }
    if old.metronome != new.metronome {
        return differs("cambia el metrónomo");
    }
    if old.groups != new.groups {
        return differs("cambia un grupo (los grupos entran al compás)");
    }
    if old.mod_sets != new.mod_sets {
        return differs("cambia un mod set (entra al compás)");
    }
    if old.viz != new.viz {
        return differs("cambia una visualización");
    }
    if old.tracks.len() != new.tracks.len()
        || old
            .tracks
            .iter()
            .zip(&new.tracks)
            .any(|(a, b)| a.name != b.name)
    {
        return differs("cambian las pistas");
    }
    let mut d = LiveDiff::default();
    for (a, b) in old.tracks.iter().zip(&new.tracks) {
        diff_track(a, b, old, slots, &mut d)?;
    }
    diff_buses(old, new, slots, &mut d)?;
    diff_macros(old, new, &mut d)?;
    diff_lanes(old, new, &mut d)?;
    Ok(d)
}

/// Lo que se compara de una pista. Destructura la pista entera: un campo
/// nuevo obliga a decidir aquí si es estructura o valor.
fn diff_track(
    a: &TrackDef,
    b: &TrackDef,
    old: &Song,
    slots: &Slots,
    d: &mut LiveDiff,
) -> Result<(), String> {
    let TrackDef {
        name,
        sample,
        path,
        slices,
        length,
        steps,
        bars,
        gain,
        fx,
        labels: _,
        adjusted: _,
        swing,
        humanize,
        automation,
        sends,
        pan,
        pitch,
        pitch_curve,
        formant_curve,
        mix_curves,
        shapes,
        gate,
        choke,
        midi,
        mute,
        solo,
        origin,
        stretch,
        rendered,
        lanes,
        instrument,
        granular,
        formant,
        sidechains,
        slice_fx,
        modset,
        tag: _,
        spans: _,
        melody: _,
        frozen,
    } = b;
    let n = name.as_str();
    let structural = |what: &str| Err(format!("{what} de «{n}»"));
    if !same_sample(&a.sample, sample) || a.path != *path {
        return structural("cambia el sample");
    }
    if a.slices != *slices || a.origin != *origin {
        return structural("cambian los cortes");
    }
    if a.length != *length {
        return structural("cambia la longitud");
    }
    if a.stretch != *stretch {
        return structural("cambia el time-stretch");
    }
    let keys = |r: &[(engine::RenderKey, Arc<engine::Sample>)]| {
        r.iter().map(|(k, _)| *k).collect::<Vec<_>>()
    };
    if keys(&a.rendered) != keys(rendered) {
        return structural("cambian los cortes precalculados (warp, smear)");
    }
    if a.gate != *gate || a.choke != *choke || a.midi != *midi {
        return structural("cambia el modo, el choke o el MIDI");
    }
    if a.mute != *mute || a.solo != *solo {
        return structural("cambia el mute o el solo");
    }
    if a.lanes != *lanes || a.sidechains != *sidechains || a.modset != *modset {
        return structural("cambian sus lanes, sidechains o mod set");
    }
    if a.frozen != *frozen {
        return structural("cambia la congelación");
    }
    let automations = |x: &[engine::Automation]| {
        x.iter()
            .map(|a| (a.fx, a.param, strip(Some(a.curve))))
            .collect::<Vec<_>>()
    };
    if automations(&a.automation) != automations(automation)
        || a.mix_curves.map(strip) != mix_curves.map(strip)
        || strip(a.pitch_curve) != strip(*pitch_curve)
        || strip(a.formant_curve) != strip(*formant_curve)
    {
        return structural("cambia una curva (ramp, lfo, macro o lane)");
    }
    let mut hits: Vec<&str> = Vec::new();
    // Los pasos: los mismos golpes en los mismos sitios; sus valores
    // pueden cambiar.
    match same_bars(std::slice::from_ref(&a.steps), std::slice::from_ref(steps))
        .and_then(|s| same_bars(&a.bars, bars).map(|t| s || t))
    {
        None => return structural("cambian los pasos"),
        Some(true) => hits.push("valores de los pasos"),
        Some(false) => {}
    }
    if a.swing != *swing {
        hits.push("swing");
    }
    match (a.humanize, *humanize) {
        (x, y) if x == y => {}
        (Some(_), Some(_)) => hits.push("humanize"),
        _ => return structural("cambia el humanize"),
    }
    if a.pitch != *pitch {
        hits.push("pitch");
    }
    match (a.formant, *formant) {
        (x, y) if x == y => {}
        (Some(_), Some(_)) => hits.push("formant"),
        _ => return structural("cambia el formante"),
    }
    match (&a.granular, granular) {
        (x, y) if x == y => {}
        (Some(_), Some(_)) => hits.push("granos"),
        _ => return structural("cambian los granos"),
    }
    if a.shapes.len() != shapes.len() {
        return structural("cambian los cortes");
    }
    if a.shapes != *shapes {
        if a.shapes.iter().zip(shapes).any(|(x, y)| !same_shape(x, y)) {
            return structural("cambia la forma de un corte (play, dur, fit, rev, warp...)");
        }
        hits.push("forma de los cortes");
    }
    if a.slice_fx != *slice_fx {
        if a.slice_fx.len() != slice_fx.len()
            || a.slice_fx.iter().zip(slice_fx).any(|(x, y)| {
                x.automation != y.automation
                    || x.modset != y.modset
                    || !same_chain_but_values(&x.fx, &y.fx, |_, _| true)
            })
        {
            return structural("cambian los efectos de un corte");
        }
        hits.push("efectos por corte");
    }
    // El volumen, el pan y los envíos.
    let mix = |index: usize, x: f32, y: f32, param: String, d: &mut LiveDiff| {
        if x == y {
            return Ok(());
        }
        if a.mix_curves[index].is_some() {
            d.automated.push(format!("{n} · {param}"));
            return Ok(());
        }
        let range = match index {
            engine::MIX_GAIN => (0.0, engine::MAX_GAIN, false),
            engine::MIX_PAN => (-1.0, 1.0, false),
            _ => (0.0, engine::bus::MAX_SEND, false),
        };
        knob(d, old, slots, n, param, range, x, y)
    };
    mix(engine::MIX_GAIN, a.gain, *gain, "gain".into(), d)?;
    mix(engine::MIX_PAN, a.pan, *pan, "pan".into(), d)?;
    for (i, bus) in crate::api::BUSES.iter().enumerate() {
        mix(
            engine::MIX_SEND + i,
            a.sends[i],
            sends[i],
            format!("send.{}", bus.name),
            d,
        )?;
    }
    // Los efectos de la pista.
    if a.fx.len() != fx.len() {
        return structural("cambian sus efectos");
    }
    let smooth = |f: &engine::Fx, p: usize| learn::smooth_fx(f, f.params()[p]);
    if !same_chain_but_values(&a.fx, fx, smooth) {
        return structural("cambia un efecto (su tipo, o algo que no se mueve en vivo)");
    }
    for (slot, (x, y)) in a.fx.iter().zip(fx).enumerate() {
        for p in 0..y.params().len() {
            let (before, after) = (x.param_value(p), y.param_value(p));
            if before == after {
                continue;
            }
            let param = format!("{}.{}", learn::fx_name(&a.fx, slot), y.params()[p]);
            if a.automation.iter().any(|c| c.fx == slot && c.param == p) {
                d.automated.push(format!("{n} · {param}"));
                continue;
            }
            let range = y.param_range(p).unwrap_or((0.0, 1.0, false));
            knob(
                d,
                old,
                slots,
                n,
                param,
                range,
                before.unwrap_or(0.0),
                after.unwrap_or(0.0),
            )?;
        }
    }
    // El instrumento y el sintetizador.
    match (&a.instrument, instrument) {
        (None, None) => {}
        (Some(x), Some(y)) => {
            if x.root != y.root || x.loop_ms != y.loop_ms || x.engine != y.engine {
                return structural("cambia el instrumento");
            }
            match (&x.synth, &y.synth) {
                (None, None) => {}
                (Some(sx), Some(sy)) => {
                    if sx.kind != sy.kind
                        || sx.seed != sy.seed
                        || sx.curves.map(strip) != sy.curves.map(strip)
                    {
                        return structural("cambia el sintetizador");
                    }
                    let mut probe = sy.patch;
                    let live = |i: usize| {
                        synth_param(sx.kind, i, crate::api::Auto::Smooth).is_some()
                            && learn::synth_has(&sx.patch, i)
                    };
                    let per_hit = |i: usize| {
                        synth_param(sx.kind, i, crate::api::Auto::PerHit).is_some()
                            && learn::synth_has(&sx.patch, i)
                    };
                    for i in 0..engine::synth::PARAM_COUNT {
                        if live(i) || per_hit(i) {
                            probe.params[i] = sx.patch.params[i];
                        }
                    }
                    if (0..engine::synth::PARAM_COUNT)
                        .any(|i| per_hit(i) && sx.patch.params[i] != sy.patch.params[i])
                    {
                        hits.push("parámetros por golpe del sintetizador");
                    }
                    if probe != sx.patch {
                        return structural(
                            "cambia un parámetro del sintetizador que no se mueve en vivo",
                        );
                    }
                    for i in (0..engine::synth::PARAM_COUNT).filter(|&i| live(i)) {
                        let (before, after) = (sx.patch.params[i], sy.patch.params[i]);
                        if before == after {
                            continue;
                        }
                        let shown =
                            synth_param(sx.kind, i, crate::api::Auto::Smooth).unwrap_or_default();
                        if sx.curves[i].is_some() {
                            d.automated.push(format!("{n} · synth.{shown}"));
                        } else {
                            let p = &engine::synth::PARAMS[i];
                            knob(
                                d,
                                old,
                                slots,
                                n,
                                format!("synth.{}", p.name),
                                (p.min, p.max, p.log),
                                before,
                                after,
                            )?;
                            if let Some(last) = d.knobs.last_mut() {
                                last.label = format!("{n} · synth.{shown}");
                            }
                        }
                    }
                }
                _ => return structural("cambia el sintetizador"),
            }
        }
        _ => return structural("cambia el instrumento"),
    }
    for what in hits {
        d.hits.push((n.to_string(), what.to_string()));
    }
    Ok(())
}

/// Una curva sin los extremos de una lane (salen de sus puntos: cambian
/// con sus valores, y el motor solo los usa sin tabla).
fn strip(curve: Option<engine::Curve>) -> Option<engine::Curve> {
    curve.map(|c| match c {
        engine::Curve::Lane { index, .. } => engine::Curve::Lane {
            index,
            min: 0.0,
            max: 0.0,
        },
        c => c,
    })
}

/// El nombre en el registro del parámetro `index` del núcleo en un
/// sintetizador `kind`, si se mueve como dice `how` (continuo o por golpe).
fn synth_param(kind: &str, index: usize, how: crate::api::Auto) -> Option<&'static str> {
    let preset = engine::synth::preset::preset(kind)?;
    let registry = crate::api::SYNTHS.iter().find(|s| s.name == kind)?;
    preset
        .params
        .iter()
        .filter(|p| p.target == engine::synth::preset::Target::Param(index))
        .find(|p| {
            registry
                .params
                .iter()
                .any(|r| r.name == p.name && r.automate == how)
        })
        .map(|p| p.name)
}

/// El mismo sample: el mismo `Arc` (la caché de samples lo conserva entre
/// cargas) o, los que se hacen al evaluar (el frame de silencio de un
/// sintetizador), los mismos frames.
fn same_sample(a: &Arc<engine::Sample>, b: &Arc<engine::Sample>) -> bool {
    Arc::ptr_eq(a, b)
        || (a.frames() == b.frames()
            && a.frames() <= 64
            && a.sample_rate() == b.sample_rate()
            && (0..a.frames()).all(|i| a.frame(i) == b.frame(i)))
}

/// Las dos cadenas son iguales salvo en los valores de los parámetros que
/// cumplen `value` (el mismo número de efectos, del mismo tipo).
fn same_chain_but_values(
    a: &[engine::Fx],
    b: &[engine::Fx],
    value: impl Fn(&engine::Fx, usize) -> bool,
) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            if std::mem::discriminant(x) != std::mem::discriminant(y) {
                return false;
            }
            let mut probe = *y;
            for p in 0..y.params().len() {
                if value(y, p)
                    && let Some(v) = x.param_value(p)
                {
                    probe = probe.with_param_value(p, v);
                }
            }
            probe == *x
        })
}

/// Las mismas vueltas con los mismos golpes en los mismos pasos (y los
/// mismos cortes, retrigger, acordes...): `Some(true)` si cambia algún
/// valor, `Some(false)` si nada; `None` si cambia la estructura.
fn same_bars(a: &[crate::Bar], b: &[crate::Bar]) -> Option<bool> {
    if a.len() != b.len() {
        return None;
    }
    let mut values = false;
    for (x, y) in a.iter().zip(b) {
        if x.len() != y.len() {
            return None;
        }
        for (s, t) in x.iter().zip(y) {
            match (s, t) {
                (None, None) => {}
                (Some(s), Some(t)) => {
                    if !same_step(s, t) {
                        return None;
                    }
                    values |= s != t;
                }
                _ => return None,
            }
        }
    }
    Some(values)
}

/// Lo que es estructura de un golpe: qué corte, el retrigger, lo que dura,
/// si va al revés o ligado, su mod set y qué llaves lleva; los números
/// (volumen, pitch, retraso, valores de las llaves) pueden cambiar.
fn same_step(s: &Step, t: &Step) -> bool {
    s.slice == t.slice
        && s.keep == t.keep
        && s.reverse == t.reverse
        && s.retrig == t.retrig
        && s.hold == t.hold
        && s.accent == t.accent
        && s.slide == t.slide
        && s.modset == t.modset
        && s.lock.is_some() == t.lock.is_some()
        && s.chord.map(|c| c.is_some()) == t.chord.map(|c| c.is_some())
        && s.fx.is_some() == t.fx.is_some()
        && s.sub.is_some() == t.sub.is_some()
        && s.kick.is_some() == t.kick.is_some()
        && drum_keys(s) == drum_keys(t)
}

/// Qué cambia el paso del golpe de una percusión (sin los valores): si va
/// abierto y qué parámetros.
fn drum_keys(s: &Step) -> Option<(bool, Vec<u8>)> {
    s.drum
        .map(|d| (d.open, d.values().iter().map(|&(k, _)| k).collect()))
}

/// La forma de un corte sin sus valores por golpe (`attack`, `release`,
/// `pan`, `length`, `crossfade`, `bend`, `bend_time`, `formant`).
fn same_shape(a: &SliceShape, b: &SliceShape) -> bool {
    let strip = |s: &SliceShape| SliceShape {
        attack_ms: 0.0,
        release_ms: 0.0,
        pan: 0.0,
        length: 0.0,
        crossfade_ms: 0.0,
        bend: 0.0,
        bend_ms: 0.0,
        formant: s.formant.map(|_| 0.0),
        curves: s.curves.map(strip),
        ..*s
    };
    strip(a) == strip(b)
}

fn diff_buses(old: &Song, new: &Song, slots: &Slots, d: &mut LiveDiff) -> Result<(), String> {
    let (a, b) = (&old.buses, &new.buses);
    if a == b {
        return Ok(());
    }
    let mut probe = *b;
    for (_, index) in learn::BUS_PARAMS {
        probe.set(*index, a.value(*index));
    }
    if probe != *a {
        return Err("cambia algo de los buses que no se mueve en vivo (time)".into());
    }
    for (param, index) in learn::BUS_PARAMS {
        let (before, after) = (a.value(*index), b.value(*index));
        if before == after {
            continue;
        }
        if a.curves[*index].is_some() {
            d.automated.push(format!("bus · {param}"));
        } else {
            let (min, max) = engine::bus::param_range(*index);
            knob(
                d,
                old,
                slots,
                learn::BUS,
                param.to_string(),
                (min, max, false),
                before,
                after,
            )?;
        }
    }
    Ok(())
}

fn diff_macros(old: &Song, new: &Song, d: &mut LiveDiff) -> Result<(), String> {
    if old.macros.len() != new.macros.len()
        || old
            .macros
            .iter()
            .zip(&new.macros)
            .any(|(a, b)| a.name != b.name)
    {
        return Err("cambian las macros".into());
    }
    for (index, (a, b)) in old.macros.iter().zip(&new.macros).enumerate() {
        if a.value != b.value {
            d.macros.push(MacroChange {
                index,
                name: a.name.clone(),
                before: a.value,
                after: b.value.clamp(0.0, 1.0),
            });
        }
    }
    Ok(())
}

fn diff_lanes(old: &Song, new: &Song, d: &mut LiveDiff) -> Result<(), String> {
    if old.lanes.len() != new.lanes.len() {
        return Err("cambian las lanes".into());
    }
    for (a, b) in old.lanes.iter().zip(&new.lanes) {
        let (a, b) = match (a, b) {
            (None, None) => continue,
            (Some(a), Some(b)) => (a, b),
            _ => return Err("cambian las lanes".into()),
        };
        if a == b {
            continue;
        }
        // Lo que no es de los puntos ni de su escala, igual.
        let probe = crate::lanes::LaneDef {
            lane: a.lane,
            points: a.points.clone(),
            range: a.range,
            bounds: a.bounds,
            scale: a.scale,
            written: a.written.clone(),
            ..b.clone()
        };
        let (x, y) = (&a.lane, &b.lane);
        let shape = x.length() == y.length()
            && x.is_log() == y.is_log()
            && x.mode() == y.mode()
            && x.offset() == y.offset()
            && x.points().len() == y.points().len()
            && x.points()
                .iter()
                .zip(y.points())
                .all(|(p, q)| p.curve == q.curve);
        if probe != *a || !shape || a.points.len() != b.points.len() {
            return Err("cambia la forma de una lane (puntos, longitud, modo u offset)".into());
        }
        // El valor fijo de fuera de la lane solo suena con `once`.
        let rest = x.mode() == engine::LaneMode::Once && x.rest() != y.rest();
        if x.points() != y.points() || rest {
            d.lanes.push(match &a.track {
                Some(track) => format!("{track} · {}", a.param),
                None => "lane()".to_string(),
            });
        }
    }
    Ok(())
}

/// Un parámetro continuo con valor fijo pasa de `before` a `after`.
#[allow(clippy::too_many_arguments)]
fn knob(
    d: &mut LiveDiff,
    old: &Song,
    slots: &Slots,
    track: &str,
    param: String,
    (min, max, log): (f32, f32, bool),
    before: f32,
    after: f32,
) -> Result<(), String> {
    let label = format!("{track} · {param}");
    let learned = Learned {
        channel: None,
        cc: 0,
        track: track.to_string(),
        param,
        min: 0.0,
        max: 1.0,
        curve: KnobCurve::Linear,
    };
    let Some((target, fixed)) = learn::target(&learned, old, slots) else {
        return Err(format!("{label} no se mueve en vivo"));
    };
    if !fixed {
        d.automated.push(label);
        return Ok(());
    }
    let map = KnobMap {
        target,
        min,
        max,
        curve: if log && min > 0.0 {
            KnobCurve::Log
        } else {
            KnobCurve::Linear
        },
        latch: true,
    };
    let at = |v: f32| LiveTarget { map }.position(v as f64);
    d.knobs.push(KnobChange {
        label,
        map,
        before: at(before),
        after: at(after),
        value: after,
    });
    if d.knobs.len() > engine::GESTURES {
        return Err(format!(
            "cambian más de {} parámetros a la vez",
            engine::GESTURES
        ));
    }
    Ok(())
}

/// Lo que entra ya para lo que no va por el gesto: los patrones de las
/// pistas con valores por golpe que cambian (con la etiqueta de los que
/// suenan, para que el resaltado siga) y la tabla de lanes.
#[derive(Default)]
pub struct NowParts {
    pub patterns: Vec<(usize, Pattern)>,
    pub lanes: Option<Box<engine::Lanes>>,
}

impl NowParts {
    /// Lo de `song` (la nueva, o la que suena para volver a ella) para los
    /// patrones de `tracks` y, con `lanes`, la tabla de lanes, sobre lo que
    /// suena (`loaded`).
    pub fn build(
        song: &Song,
        loaded: &Song,
        tracks: &[String],
        lanes: bool,
        slots: &Slots,
    ) -> Result<NowParts, ScriptError> {
        let mut parts = NowParts::default();
        for name in tracks {
            let (Some(track), Some(sounding), Some(slot)) = (
                song.tracks.iter().find(|t| &t.name == name),
                loaded.tracks.iter().find(|t| &t.name == name),
                slots
                    .iter()
                    .position(|s| s.as_deref() == Some(name.as_str())),
            ) else {
                continue;
            };
            let mut track = track.clone();
            track.tag = sounding.tag;
            parts
                .patterns
                .push((slot, crate::track_pattern(&track, slots)?));
        }
        if lanes {
            parts.lanes = Some(Box::new(crate::lane_table(song)?));
        }
        Ok(parts)
    }

    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty() && self.lanes.is_none()
    }
}

/// Lo que necesita la sombra de un gesto: una copia de lo que usa la
/// evaluación, lo que suena y el texto de partida.
pub struct Setup {
    pub host: ScriptHost,
    pub loaded: Song,
    pub slots: Slots,
    /// Las macros en vivo (ver [`ScriptHost::live_macros`]).
    pub macros: HashMap<String, (f32, f32)>,
    pub name: String,
    pub base_dir: PathBuf,
    pub text: String,
}

/// Lo que sale de una evaluación en sombra.
pub struct Outcome {
    /// El gesto y la evaluación (0: la del texto de partida).
    pub gesture: u64,
    pub id: u64,
    pub verdict: Verdict,
    /// Lo que entra ya (vacío si no hace falta o en [`Verdict::Bar`]).
    pub now: NowParts,
    /// Lo que tardó (evaluar y comparar).
    pub took: Duration,
}

#[derive(Default)]
struct Queue {
    setup: Option<(u64, Box<Setup>)>,
    pending: Option<(u64, u64, String)>,
    quit: bool,
}

/// El hilo de la evaluación en sombra: guarda solo la última evaluación
/// pendiente (las que llegan antes de poder hacerse se descartan) y
/// devuelve lo que sale por un canal. Vive mientras vive este valor.
pub struct Shadow {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    results: mpsc::Receiver<Outcome>,
    /// Evaluaciones descartadas por llegar otra antes (para la medición).
    dropped: u64,
}

impl Default for Shadow {
    fn default() -> Self {
        Self::new()
    }
}

impl Shadow {
    pub fn new() -> Shadow {
        let shared: Arc<(Mutex<Queue>, Condvar)> = Arc::default();
        let (tx, results) = mpsc::channel();
        let worker = shared.clone();
        // Si no se puede crear el hilo, no hay sombra: todo al compás.
        let _ = std::thread::Builder::new()
            .name("sombra".into())
            .spawn(move || run(&worker, &tx));
        Shadow {
            shared,
            results,
            dropped: 0,
        }
    }

    /// Empieza el gesto `gesture`: evalúa el texto de partida y lo compara
    /// con lo que suena. Lo que esperaba de otro gesto se descarta.
    pub fn start(&mut self, gesture: u64, setup: Setup) {
        let (lock, wake) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            q.setup = Some((gesture, Box::new(setup)));
            q.pending = None;
            wake.notify_one();
        }
    }

    /// Evalúa `text` en el gesto `gesture` (sustituye a la que esperaba).
    pub fn eval(&mut self, gesture: u64, id: u64, text: String) {
        let (lock, wake) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            if q.pending.replace((gesture, id, text)).is_some() {
                self.dropped += 1;
            }
            wake.notify_one();
        }
    }

    /// Lo que ha salido desde la última vez.
    pub fn poll(&self) -> Vec<Outcome> {
        self.results.try_iter().collect()
    }

    /// Espera a lo siguiente que salga, como mucho `timeout` (para los
    /// tests y las mediciones).
    pub fn wait(&self, timeout: Duration) -> Option<Outcome> {
        self.results.recv_timeout(timeout).ok()
    }

    /// Evaluaciones descartadas por llegar otra antes.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

impl Drop for Shadow {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            q.quit = true;
            wake.notify_one();
        }
        // Sin esperar: una evaluación a medias acaba sola (con su límite de
        // tiempo).
    }
}

/// El bucle del hilo de la sombra.
fn run(shared: &(Mutex<Queue>, Condvar), tx: &mpsc::Sender<Outcome>) {
    let (lock, wake) = shared;
    let mut current: Option<(u64, Box<Setup>)> = None;
    loop {
        enum Job {
            Setup(u64, Box<Setup>),
            Eval(u64, u64, String),
        }
        let job = {
            let Ok(mut q) = lock.lock() else { return };
            loop {
                if q.quit {
                    return;
                }
                if let Some((g, s)) = q.setup.take() {
                    break Job::Setup(g, s);
                }
                if let Some((g, id, text)) = q.pending.take() {
                    break Job::Eval(g, id, text);
                }
                q = match wake.wait(q) {
                    Ok(q) => q,
                    Err(_) => return,
                };
            }
        };
        let outcome = match job {
            Job::Setup(gesture, setup) => {
                let text = setup.text.clone();
                current = Some((gesture, setup));
                let (_, setup) = current.as_mut().expect("recién puesto");
                evaluate(setup, gesture, 0, &text)
            }
            Job::Eval(gesture, id, text) => match current.as_mut() {
                Some((g, setup)) if *g == gesture => evaluate(setup, gesture, id, &text),
                _ => continue,
            },
        };
        if tx.send(outcome).is_err() {
            return;
        }
    }
}

/// Evalúa `text` con la copia del gesto y lo compara con lo que suena.
fn evaluate(setup: &mut Setup, gesture: u64, id: u64, text: &str) -> Outcome {
    let started = Instant::now();
    let result = crate::panics::catch(|| {
        let mut song = setup
            .host
            .eval(text, &setup.name, &setup.base_dir)
            .map_err(|e| e.message)?;
        crate::apply_live_macros(&mut song, &setup.macros);
        let verdict = diff(&setup.loaded, &song, &setup.slots);
        let now = match &verdict {
            Verdict::Live(d) if d.when() == When::NextHit || !d.lanes.is_empty() => {
                NowParts::build(
                    &song,
                    &setup.loaded,
                    &d.hit_tracks(),
                    !d.lanes.is_empty(),
                    &setup.slots,
                )
                .map_err(|e| e.message)?
            }
            _ => NowParts::default(),
        };
        Ok::<_, String>((verdict, now))
    });
    let (verdict, now) = match result {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => (
            Verdict::Bar(format!("el script falla: {e}")),
            NowParts::default(),
        ),
        Err(panic) => (
            Verdict::Bar(format!("error interno: {panic}")),
            NowParts::default(),
        ),
    };
    Outcome {
        gesture,
        id,
        verdict,
        now,
        took: started.elapsed(),
    }
}
