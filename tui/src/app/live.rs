//! Que suene mientras se ajusta un número: la parte en vivo del gesto de
//! `adjust.rs`.
//!
//! Al empezar el gesto, una copia de lo que usa la evaluación va al hilo de
//! la sombra ([`script::shadow::Shadow`]), que evalúa el texto de partida y
//! comprueba que sale lo mismo que suena. Después, cada valor nuevo del
//! texto se evalúa allí (20 veces por segundo como mucho; solo cuenta la
//! última pendiente) y lo que diga la diferencia con lo que suena se
//! manda al motor:
//!
//! - parámetros continuos con valor fijo: a una ranura del gesto
//!   ([`engine::LiveQueue`], que junta los valores y los manda a 60 por
//!   segundo como mucho); macros: `set_macro`; lanes: la tabla ya;
//! - valores por golpe: el patrón de esa pista, ya (lo oye el golpe
//!   siguiente);
//! - lo estructural, o si el script falla: nada (al compás siguiente).
//!
//! Si el texto de partida no da lo mismo (azar sin semilla), se usa lo que
//! se sepa seguro del literal ([`script::live`]); si no, nada en vivo.
//!
//! Al acabar, la carga normal; con ella, las ranuras se retiran al compás
//! (el valor escrito y el último en vivo son el mismo: se manda el de la
//! carga antes del compás). Si la carga falla, o con Esc, todo vuelve a lo
//! que sonaba (con un fundido).

use std::time::{Duration, Instant};

use engine::{GESTURES, KnobTarget, LiveQueue};
use script::shadow::{KnobChange, NowParts, Shadow, Verdict, When};

use super::App;

/// Lo que se enseña mientras se comprueba el texto de partida.
const CHECKING: &str = "comprobando si suena en vivo...";

/// El gesto en curso de este editor o, en la principal con el editor fuera,
/// el de su ventana (con préstamos por campo, para usar a la vez la cola y
/// el motor).
macro_rules! glive {
    ($app:expr) => {
        match $app.adjust.gesture.as_mut() {
            Some(g) => Some(&mut g.live),
            None => $app.live.remote.as_mut(),
        }
    };
}

/// Lo menos que pasa entre dos evaluaciones en sombra: 20 por segundo.
/// Cada una cuesta ~1,5 ms a toda velocidad, pero con huecos entre ellas
/// la CPU baja de frecuencia (`powersave`) y llega a ~6 ms: a 30 por
/// segundo eran más de 20 puntos de un núcleo durante el gesto (medido con
/// `scripts/medir-consumo.py`, escenarios `ajuste` y `ajuste-pesado`).
pub const SHADOW_EVERY: Duration = Duration::from_millis(50);

/// Lo que dura más allá de un gesto: el hilo de la sombra, la cola del
/// motor y de quién es cada ranura.
#[derive(Default)]
pub(crate) struct LiveState {
    shadow: Option<Shadow>,
    pub queue: LiveQueue,
    owners: [Option<Owner>; GESTURES],
    seq: u64,
    /// En la principal con el editor fuera: el gesto de la ventana del
    /// editor, y si su carga es la siguiente.
    remote: Option<GestureLive>,
    remote_ending: bool,
    /// Para los tests y la medición.
    pub sent: u64,
    pub evals: u64,
    pub eval_time: Duration,
    pub latency: Vec<Duration>,
}

impl std::fmt::Debug for LiveState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveState")
            .field("owners", &self.owners)
            .field("sent", &self.sent)
            .finish()
    }
}

/// De quién es una ranura del gesto.
#[derive(Debug, Clone, Copy)]
struct Owner {
    target: KnobTarget,
    /// Su carga entró en el lote del compás siguiente a este: hasta que
    /// pase, la ranura no se da a otro parámetro.
    released: Option<u64>,
}

/// Cómo suena un gesto.
#[derive(Debug)]
enum Mode {
    /// Esperando a la comprobación del texto de partida.
    Checking,
    /// La sombra dice lo que suena.
    Shadow,
    /// Lo que se sabe seguro del literal (sin la sombra), en esa ranura.
    Site(script::live::LiveTarget, usize),
    /// Nada en vivo (el motivo va en `when`).
    Off,
    /// En la ventana del editor: lo hace la principal, que dice cuándo se
    /// oye.
    Remote,
}

/// La parte en vivo de un gesto.
#[derive(Debug)]
pub(crate) struct GestureLive {
    id: u64,
    mode: Mode,
    next: u64,
    asked: Option<Instant>,
    /// El texto que espera a su evaluación, y cuándo cambió.
    waiting: Option<(String, Instant)>,
    /// Cuándo se pidió cada evaluación (para la latencia).
    asked_at: Vec<(u64, Instant)>,
    handled: u64,
    /// Lo que se ha movido: la ranura y el cambio (con su valor de antes).
    knobs: Vec<(usize, KnobChange)>,
    macros: Vec<(usize, f32)>,
    lanes: bool,
    hits: Vec<String>,
    /// Lo que se enseña: cuándo se oye.
    when: String,
    /// Lo que dijo la última evaluación.
    last: Option<When>,
}

impl GestureLive {
    /// Lo que dice la principal de un gesto de la ventana del editor.
    pub fn set_remote_when(&mut self, when: String) {
        if matches!(self.mode, Mode::Remote) {
            self.when = when;
        }
    }

    /// Se oye algo en vivo (o se oirá si la comprobación dice que sí).
    pub fn is_live(&self) -> bool {
        match self.mode {
            Mode::Site(..) => true,
            Mode::Shadow => matches!(self.last, Some(When::Live | When::NextHit)),
            _ => false,
        }
    }

    /// Lo que se enseña en la línea del gesto.
    pub fn when(&self) -> &str {
        &self.when
    }

    fn off(why: impl Into<String>) -> GestureLive {
        let why = why.into();
        GestureLive {
            id: 0,
            when: format!("al compás siguiente ({why})"),
            mode: Mode::Off,
            next: 1,
            asked: None,
            waiting: None,
            asked_at: Vec::new(),
            handled: 0,
            knobs: Vec::new(),
            macros: Vec::new(),
            lanes: false,
            hits: Vec::new(),
            last: None,
        }
    }
}

impl App {
    /// Empieza la parte en vivo del gesto sobre `literal`: la sombra, si se
    /// puede.
    pub(super) fn live_begin(&mut self) -> GestureLive {
        let text = self.text();
        if self.editor_window() {
            // Lo hace la principal (tiene el motor).
            self.send_gesture(crate::link::GestureMsg::Start(text));
            return GestureLive {
                mode: Mode::Remote,
                when: CHECKING.into(),
                ..GestureLive::off("")
            };
        }
        self.live_begin_text(text)
    }

    /// La parte en vivo de un gesto que empieza con el texto `text` (de este
    /// editor o del de su ventana).
    fn live_begin_text(&mut self, text: String) -> GestureLive {
        if self.loaded_text.as_deref() != Some(text.as_str()) {
            return GestureLive::off("el texto no es el cargado");
        }
        let name = self.file_name();
        let base = self
            .path
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_path_buf();
        let Some(setup) = self.host.shadow_setup(text, &name, &base) else {
            return GestureLive::off("no hay nada cargado");
        };
        self.live.seq += 1;
        let id = self.live.seq;
        self.live
            .shadow
            .get_or_insert_with(Shadow::new)
            .start(id, setup);
        GestureLive {
            id,
            mode: Mode::Checking,
            when: CHECKING.into(),
            ..GestureLive::off("")
        }
    }

    /// El texto del gesto ha cambiado (`value`: el número nuevo).
    pub(super) fn live_changed(&mut self, value: f64, now: Instant) {
        let text = self.text();
        self.live_text_changed(text, Some(value), now);
    }

    fn live_text_changed(&mut self, text: String, value: Option<f64>, now: Instant) {
        let Some(g) = glive!(self) else {
            return;
        };
        match &g.mode {
            Mode::Checking | Mode::Shadow => {
                g.waiting = Some((text, now));
                self.live_ask(now);
            }
            Mode::Site(target, slot) => {
                let (map, slot) = (target.map, *slot);
                let Some(value) = value else { return };
                let at = target.position(value);
                self.live.queue.set(slot, map, at);
                self.live_flush(now, false);
            }
            Mode::Remote => self.send_gesture(crate::link::GestureMsg::Value(text)),
            Mode::Off => {}
        }
    }

    /// Pide la evaluación del texto que espera, si le toca.
    fn live_ask(&mut self, now: Instant) {
        let Some(g) = glive!(self) else {
            return;
        };
        if !matches!(g.mode, Mode::Shadow) {
            return;
        }
        let due = g
            .asked
            .is_none_or(|a| now.saturating_duration_since(a) >= SHADOW_EVERY);
        if !due {
            return;
        }
        let Some((text, changed)) = g.waiting.take() else {
            return;
        };
        let id = g.next;
        g.next += 1;
        g.asked = Some(now);
        g.asked_at.push((id, changed));
        let gesture = g.id;
        if let Some(shadow) = self.live.shadow.as_mut() {
            shadow.eval(gesture, id, text);
        }
    }

    /// En cada vuelta del bucle: lo que ha salido de la sombra, lo que
    /// espera turno y la cola del motor.
    pub(super) fn live_tick(&mut self, now: Instant) {
        let outcomes = self.live.shadow.as_ref().map_or(Vec::new(), Shadow::poll);
        for outcome in outcomes {
            self.live_outcome(outcome, now);
        }
        self.live_ask(now);
        self.live_flush(now, false);
    }

    fn live_flush(&mut self, now: Instant, force: bool) {
        self.live.sent += self.live.queue.flush(&mut self.controller, now, force) as u64;
    }

    /// Lo que dice una evaluación en sombra.
    fn live_outcome(&mut self, outcome: script::shadow::Outcome, now: Instant) {
        let Some(g) = glive!(self) else {
            return;
        };
        if outcome.gesture != g.id {
            return;
        }
        self.live.evals += 1;
        self.live.eval_time += outcome.took;
        if outcome.id == 0 {
            // La comprobación del texto de partida.
            match outcome.verdict {
                Verdict::Live(d) if d.when() == When::Nothing => {
                    g.mode = Mode::Shadow;
                    g.when = "en vivo".into();
                    self.live_ask(now);
                }
                verdict => {
                    let why = match verdict {
                        Verdict::Bar(why) => why,
                        Verdict::Live(_) => {
                            "el script no da lo mismo dos veces (¿azar sin semilla?)".into()
                        }
                    };
                    self.live_fallback(why, now);
                }
            }
            return;
        }
        if outcome.id <= g.handled {
            return;
        }
        g.handled = outcome.id;
        if let Some(i) = g.asked_at.iter().position(|(id, _)| *id == outcome.id) {
            let (_, asked) = g.asked_at[i];
            g.asked_at.drain(..=i);
            self.live.latency.push(now.saturating_duration_since(asked));
        }
        match outcome.verdict {
            Verdict::Live(d) => self.live_apply(&d, outcome.now, now),
            Verdict::Bar(why) => {
                if let Some(g) = glive!(self) {
                    g.last = None;
                    g.when = format!("al compás siguiente ({why})");
                }
            }
        }
    }

    /// La sombra no sirve en este gesto: lo que se sepa seguro del literal,
    /// o nada.
    fn live_fallback(&mut self, why: String, now: Instant) {
        let Some(g) = self.adjust.gesture.as_ref() else {
            // El de la ventana del editor no tiene el literal: nada en vivo.
            if let Some(r) = self.live.remote.as_mut() {
                r.waiting = None;
                r.when = format!("al compás siguiente ({why})");
                r.mode = Mode::Off;
            }
            return;
        };
        let (place, original, value, spec) = (
            g.place.clone(),
            g.original.parse::<f64>().ok(),
            g.stepper.value(),
            g.stepper.spec(),
        );
        let range = spec.map(|s| (s.min, s.max, s.log));
        let site = original
            .ok_or("no es un número")
            .and_then(|o| self.host.live_target(&place, o, range));
        let slot = site
            .ok()
            .and_then(|t| self.live_slot(t.map.target).map(|s| (t, s)));
        let Some(g) = self.adjust.gesture.as_mut() else {
            return;
        };
        g.live.waiting = None;
        match slot {
            Some((target, slot)) => {
                g.live.mode = Mode::Site(target, slot);
                g.live.when = "en vivo".into();
                g.live.last = Some(When::Live);
                self.live_changed(value, now);
            }
            None => {
                g.live.when = format!("al compás siguiente ({why})");
                g.live.mode = Mode::Off;
            }
        }
    }

    /// La ranura del gesto para `target`: la que ya lo tiene (de este gesto
    /// o de uno cuya carga aún no ha entrado) o una libre.
    fn live_slot(&mut self, target: KnobTarget) -> Option<usize> {
        let (running, bar) = self.status.map_or((false, 0), |s| (s.running, s.bar));
        let slot = self
            .live
            .owners
            .iter()
            .position(|o| o.is_some_and(|o| o.target == target))
            .or_else(|| {
                self.live.owners.iter().position(|o| match o {
                    None => true,
                    // Libre cuando ya entró la carga que la retiraba.
                    Some(o) => o.released.is_some_and(|at| running && bar > at),
                })
            })?;
        self.live.owners[slot] = Some(Owner {
            target,
            released: None,
        });
        Some(slot)
    }

    /// Manda lo que dice la diferencia (y devuelve a su valor lo que dejó
    /// de cambiar).
    fn live_apply(&mut self, d: &script::shadow::LiveDiff, parts: NowParts, now: Instant) {
        // Las ranuras de lo que cambia.
        let mut wanted = Vec::new();
        for change in &d.knobs {
            if let Some(slot) = self.live_slot(change.map.target) {
                wanted.push((slot, change.clone()));
            }
        }
        let missing = wanted.len() < d.knobs.len();
        let Some(g) = glive!(self) else {
            return;
        };
        for (slot, change) in &wanted {
            if !g.knobs.iter().any(|(s, _)| s == slot) {
                g.knobs.push((*slot, change.clone()));
            }
            self.live.queue.set(*slot, change.map, change.after);
        }
        // Lo que se movió y ya no cambia: a su valor de antes.
        for (slot, before) in &g.knobs {
            if !wanted.iter().any(|(s, _)| s == slot) {
                self.live.queue.set(*slot, before.map, before.before);
            }
        }
        for m in &d.macros {
            if !g.macros.iter().any(|(i, _)| *i == m.index) {
                g.macros.push((m.index, m.before));
            }
            let _ = self.controller.set_macro(m.index, m.after);
        }
        for (index, before) in &g.macros {
            if !d.macros.iter().any(|m| m.index == *index) {
                let _ = self.controller.set_macro(*index, *before);
            }
        }
        if let Some(lanes) = parts.lanes {
            g.lanes = true;
            let _ = self.controller.set_lanes_now(lanes);
        }
        let hits = d.hit_tracks();
        for (slot, pattern) in parts.patterns {
            let _ = self.controller.set_pattern_now(slot, pattern);
        }
        let back_lanes = g.lanes && d.lanes.is_empty();
        let back_hits: Vec<String> = g
            .hits
            .iter()
            .filter(|t| !hits.contains(t))
            .cloned()
            .collect();
        for t in hits {
            if !g.hits.contains(&t) {
                g.hits.push(t);
            }
        }
        g.last = Some(d.when());
        g.when = match d.when() {
            When::Live => "en vivo".into(),
            When::NextHit => "en el siguiente golpe".into(),
            When::Automated => format!(
                "automatizado ({}): el cambio queda en el código y entra al soltar, \
                 pero la curva manda",
                d.automated.join(", ")
            ),
            When::Nothing => "no cambia lo que suena".into(),
        };
        if missing {
            g.when
                .push_str(" (sin ranura libre para todo hasta el compás)");
        }
        if back_lanes {
            g.lanes = false;
        }
        self.live_restore_parts(back_lanes, &back_hits);
        self.live_flush(now, false);
    }

    /// Vuelve a mandar ya lo que suena (la canción cargada) de las lanes y
    /// de los patrones de `tracks`.
    fn live_restore_parts(&mut self, lanes: bool, tracks: &[String]) {
        if !lanes && tracks.is_empty() {
            return;
        }
        let Some(song) = self.host.song() else {
            return;
        };
        let Ok(parts) = NowParts::build(song, song, tracks, lanes, self.host.slots()) else {
            return;
        };
        if let Some(table) = parts.lanes {
            let _ = self.controller.set_lanes_now(table);
        }
        for (slot, pattern) in parts.patterns {
            let _ = self.controller.set_pattern_now(slot, pattern);
        }
    }

    /// Todo lo del gesto vuelve a lo que suena, con un fundido (Esc, o la
    /// carga no llegó).
    pub(super) fn live_restore(&mut self, live: &GestureLive) {
        if matches!(live.mode, Mode::Remote) {
            self.send_gesture(crate::link::GestureMsg::Cancel);
            return;
        }
        for (slot, _) in &live.knobs {
            self.live.queue.clear(*slot);
            self.live.owners[*slot] = None;
        }
        if let Mode::Site(_, slot) = live.mode {
            self.live.queue.clear(slot);
            self.live.owners[slot] = None;
        }
        for (index, before) in &live.macros {
            let _ = self.controller.set_macro(*index, *before);
        }
        self.live_restore_parts(live.lanes, &live.hits);
        self.live_flush(Instant::now(), true);
    }

    /// En la principal: un paso del gesto de la ventana del editor.
    pub(super) fn live_remote(&mut self, step: crate::link::GestureMsg) {
        use crate::link::GestureMsg;
        let now = Instant::now();
        match step {
            GestureMsg::Start(text) => {
                if let Some(old) = self.live.remote.take() {
                    self.live_restore(&old);
                }
                self.live.remote_ending = false;
                let g = self.live_begin_text(text);
                self.live.remote = Some(g);
            }
            GestureMsg::Value(text) => self.live_text_changed(text, None, now),
            GestureMsg::End => self.live.remote_ending = true,
            GestureMsg::Cancel => {
                if let Some(g) = self.live.remote.take() {
                    self.live_restore(&g);
                }
            }
        }
    }

    /// En la principal, antes de cargar lo que manda el editor: si es la
    /// carga del final de un gesto, lo que hay que retirar con ella.
    pub(super) fn live_remote_before_load(
        &mut self,
    ) -> Option<(GestureLive, Option<script::Song>)> {
        if !std::mem::take(&mut self.live.remote_ending) {
            return None;
        }
        let g = self.live.remote.take()?;
        let before = self.live_before_load(&g);
        Some((g, before))
    }

    /// Después de esa carga (`loaded`: llegó al motor).
    pub(super) fn live_remote_after_load(
        &mut self,
        gesture: Option<(GestureLive, Option<script::Song>)>,
        loaded: bool,
    ) {
        if let Some((g, before)) = gesture {
            self.live_after_load(&g, before, loaded);
        }
    }

    /// Cuándo se oye el gesto de la ventana del editor (para mandárselo).
    pub(crate) fn live_remote_when(&self) -> Option<String> {
        self.live.remote.as_ref().map(|g| g.when.clone())
    }

    /// Las ranuras del gesto (una máscara).
    fn live_mask(live: &GestureLive) -> u8 {
        let mut mask = 0u8;
        for (slot, _) in &live.knobs {
            mask |= 1 << slot;
        }
        if let Mode::Site(_, slot) = live.mode {
            mask |= 1 << slot;
        }
        mask
    }

    /// Antes de la carga del final del gesto: la carga retira sus ranuras
    /// al compás. Devuelve lo que suena ahora (para comparar después).
    pub(super) fn live_before_load(&mut self, live: &GestureLive) -> Option<script::Song> {
        if matches!(live.mode, Mode::Remote) {
            // La carga que sigue (por el enlace) lleva el texto final.
            self.send_gesture(crate::link::GestureMsg::End);
            return None;
        }
        let mask = Self::live_mask(live);
        if mask != 0 {
            self.host.release_gestures(mask);
        }
        (mask != 0).then(|| self.host.song().cloned()).flatten()
    }

    /// Tras la carga del final del gesto: si llegó, el valor en vivo de cada
    /// ranura es el que trae la carga (sin esperar a la última evaluación) y
    /// las ranuras quedan retiradas en el compás siguiente; si no llegó, todo
    /// vuelve a lo que sonaba.
    pub(super) fn live_after_load(
        &mut self,
        live: &GestureLive,
        before: Option<script::Song>,
        loaded: bool,
    ) {
        if matches!(live.mode, Mode::Remote) {
            return;
        }
        if !loaded {
            self.live_restore(live);
            return;
        }
        let bar = self.status.map_or(0, |s| s.bar);
        if let (Some(before), Some(after)) = (before, self.host.song())
            && let Verdict::Live(d) = script::shadow::diff(&before, after, self.host.slots())
        {
            for change in &d.knobs {
                if let Some((slot, _)) = live
                    .knobs
                    .iter()
                    .find(|(_, c)| c.map.target == change.map.target)
                {
                    self.live.queue.set(*slot, change.map, change.after);
                }
            }
        }
        let mask = Self::live_mask(live);
        for slot in 0..GESTURES {
            if mask & (1 << slot) != 0
                && let Some(owner) = self.live.owners[slot].as_mut()
            {
                owner.released = Some(bar);
            }
        }
        self.live_flush(Instant::now(), true);
    }
}

#[cfg(test)]
impl App {
    /// Espera a la sombra hasta que haya contestado a todo lo pedido (como
    /// en las vueltas del bucle, en el instante `now`).
    pub fn live_settle_for_test(&mut self, now: Instant) {
        for _ in 0..200 {
            let pending = glive!(self).is_some_and(|g| {
                matches!(g.mode, Mode::Checking) || g.waiting.is_some() || g.handled + 1 < g.next
            });
            if !pending {
                break;
            }
            // Sin respuesta en 5 s, no espera más (el test verá lo que haya).
            let Some(outcome) = self
                .live
                .shadow
                .as_ref()
                .and_then(|s| s.wait(Duration::from_secs(5)))
            else {
                break;
            };
            self.live_outcome(outcome, now);
            self.live_ask(now + SHADOW_EVERY);
        }
        self.live_flush(now, true);
    }

    /// Valores mandados al motor por la cola del gesto.
    pub fn live_sent_for_test(&self) -> u64 {
        self.live.sent
    }
}

#[cfg(test)]
impl App {
    /// Evaluaciones hechas, su tiempo y la latencia de cada una (del paso
    /// al valor listo para el motor).
    pub fn live_stats_for_test(&self) -> (u64, Duration, Vec<Duration>) {
        (
            self.live.evals,
            self.live.eval_time,
            self.live.latency.clone(),
        )
    }
}
