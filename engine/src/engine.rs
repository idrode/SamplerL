use std::fmt;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};

use crate::arrangement::{Arrangement, Place, Playlist, resume};
use crate::automation::{
    Automation, CurveEnv, MAX_MACROS, MIX_GAIN, MIX_PAN, MIX_PARAMS, MIX_SEND, Macros, MixCurves,
    mix,
};
use crate::bus::{BUSES, Buses, Rack};
use crate::fx::{Fx, FxState, MAX_FX, MAX_PARAMS};
use crate::grain::{Cloud, Position};
use crate::group::{GROUP_TAIL_SECONDS, GroupState, Groups, MAX_GROUPS};
use crate::instrument::{MAX_VOICES, Note, NoteOn};
use crate::limiter::{LIMIT_THRESHOLD, soft_limit};
use crate::metronome::Metronome;
use crate::modfx::{LfoAt, Lines};
use crate::sample::Sample;
use crate::sequencer::{Meter, Pattern, TempoRamp, Transport, Trigger, valid_bpm};
use crate::shift::Shift;
use crate::slice::Slices;
use crate::slice_fx::VoiceFx;
use crate::status::{SharedStatus, Status};
use crate::synth;
use crate::synth::{NoteEvent, Patch, SongClock, Synth};

const COMMAND_CAPACITY: usize = 64;
// A la basura solo va un `Arc` cuando el motor no guarda otra referencia al
// mismo sample (ver `Engine::discard`), así que las voces que dispara el
// secuenciador no la llenan: cada elemento sale de un comando y el
// controlador la recoge antes de cada envío.
const GARBAGE_CAPACITY: usize = COMMAND_CAPACITY * 2;
/// Notas MIDI que caben en la cola de salida sin que nadie las lea (si se
/// llena, las siguientes se pierden: nunca se bloquea ni se reserva).
const MIDI_CAPACITY: usize = 512;

/// Una nota MIDI que sale de una pista (`Pattern::with_midi`), con el frame
/// exacto del motor en que toca. Velocidad 0: note off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNote {
    /// Frame desde que arrancó el transporte.
    pub frame: u64,
    /// Canal, de 1 a 16.
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
}

impl MidiNote {
    /// Los tres bytes del mensaje (note on, o note off con velocidad 0).
    pub fn bytes(&self) -> [u8; 3] {
        let channel = (self.channel.clamp(1, 16) - 1) & 0x0f;
        if self.velocity == 0 {
            [0x80 | channel, self.note, 0]
        } else {
            [0x90 | channel, self.note, self.velocity]
        }
    }
}

/// Número máximo de pistas. Cada una tiene su patrón y su voz.
pub const MAX_TRACKS: usize = 8;

/// Semitonos de bend de una nota como mucho (±96: el rango de MPE más
/// grande es ±96).
pub const MAX_BEND: f32 = 96.0;

/// Comprueba el valor de un eje de la expresión por nota.
fn valid_axis(axis: usize, value: f32) -> Result<(), SendError> {
    let ok = match axis {
        synth::BEND => (-MAX_BEND..=MAX_BEND).contains(&value),
        a if a < synth::AXES => (0.0..=1.0).contains(&value),
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(SendError::InvalidSynth(
            "expresión por nota: eje o valor fuera de rango (bend ±96, presión y slide de 0 a 1)",
        ))
    }
}

/// Compás más alto en que puede arrancar el transporte
/// ([`Controller::start_at`]): más de 14 horas a 300 BPM.
pub const MAX_START_BAR: u64 = 1 << 16;
/// Frames por trozo de mezcla. Los buffers de pista y maestro tienen este
/// tamaño fijo; los bloques del callback se procesan en trozos.
pub(crate) const CHUNK: usize = 256;
/// Constante de tiempo del suavizado del volumen de pista.
pub(crate) const GAIN_SMOOTHING_SECONDS: f32 = 0.005;
/// Frames entre recálculos de los parámetros automatizados.
pub(crate) const MOD_BLOCK: usize = 32;
/// Duración de los fundidos de entrada y salida de cada voz.
const FADE_SECONDS: f32 = 0.0015;

// `Pattern` va dentro del comando y no en una `Box`: liberar la `Box` en el
// hilo de audio rompería la regla de no liberar memoria en el callback.
#[allow(clippy::large_enum_variant)]
enum Command {
    /// Reproduce los frames `start..end` del sample en la pista 0.
    Play {
        track: usize,
        sample: Arc<Sample>,
        start: usize,
        end: usize,
        playback: Playback,
        /// Corte del sample de la pista que toca (un pad): suena con sus
        /// efectos de corte.
        slice: Option<usize>,
    },
    /// Arreglo (secciones y línea de tiempo) para el siguiente compás;
    /// `None` lo quita (vuelven los patrones sueltos).
    SetArrangement(Option<Arrangement>),
    /// Saltar a esa entrada de la línea de tiempo al empezar el compás
    /// siguiente.
    JumpTo(usize),
    /// Repetir la entrada que suena (o volver a seguir la línea de tiempo).
    LoopSection(bool),
    /// Patrón de una pista para el siguiente compás (`None` la silencia).
    SetPattern {
        track: usize,
        pattern: Option<Pattern>,
    },
    /// BPM para el siguiente compás.
    SetBpm(f64),
    /// Parámetros de los buses de envío para el siguiente compás.
    SetBuses(Buses),
    /// Grupos (y a cuál va cada pista) para el siguiente compás.
    SetGroups(Groups),
    /// Valor de todas las macros desde el siguiente compás (al cargar).
    SetMacros(Macros),
    /// Valor de una macro (inmediato: en vivo).
    SetMacro { index: usize, value: f32 },
    /// Tabla de mandos MIDI desde el siguiente compás (al cargar).
    SetKnobs(crate::knob::Knobs),
    /// Tabla de lanes de automatización desde el siguiente compás (al
    /// cargar; en caja: la tabla es grande).
    SetLanes(Box<crate::lane::Lanes>),
    /// Tabla de mod sets desde el siguiente compás (ver
    /// [`crate::modulation`]).
    SetModSets(Box<crate::modulation::ModTable>),
    /// Qué fuentes copian sus muestras para las visualizaciones, desde el
    /// siguiente compás.
    SetViz([bool; crate::viz::VIZ_SOURCES]),
    /// Un mando se ha movido a `value` (de 0 a 1; inmediato).
    MoveKnob { index: usize, value: f32 },
    /// Una ranura del gesto (ajustar un número con el ratón): su destino y
    /// su valor, ya; `None` la quita ya, con un fundido (ver
    /// [`crate::knob`]).
    Gesture {
        slot: usize,
        map: Option<crate::knob::KnobMap>,
        value: f32,
    },
    /// Retira las ranuras del gesto de la máscara al empezar el compás en
    /// que entra el lote.
    ReleaseGesture(u8),
    /// Tabla de lanes ya, sin esperar al compás: solo cambian valores de
    /// sus puntos mientras se ajusta un número (ver
    /// [`Controller::set_lanes_now`]).
    SetLanesNow(Box<crate::lane::Lanes>),
    /// El patrón de la pista ya, sin esperar al compás: el mismo patrón con
    /// otros valores por golpe mientras se ajusta un número (ver
    /// [`Controller::set_pattern_now`]).
    SetPatternNow { track: usize, pattern: Pattern },
    /// Rampa de tempo que entra en el siguiente compás.
    SetTempoRamp(TempoRamp),
    /// Compás (pasos y pulso) desde el siguiente compás.
    SetMeter(Meter),
    /// Empieza un lote: los cambios se guardan aparte hasta `CommitBatch`.
    BeginBatch,
    /// Hace efectivos a la vez todos los cambios del lote.
    CommitBatch,
    /// Arranca el secuenciador desde el paso 0.
    Start,
    /// Arranca el secuenciador en el paso 0 de ese compás de la canción
    /// (con línea de tiempo, donde cae en ella), como si hubiera llegado
    /// hasta él.
    StartAt(u64),
    /// Para el secuenciador y la voz que suena.
    Stop,
    /// Mute en vivo de una pista (inmediato, no espera al compás).
    SetMute { track: usize, on: bool },
    /// Solo en vivo de una pista (inmediato).
    SetSolo { track: usize, on: bool },
    /// Enciende o apaga el metrónomo (inmediato).
    SetMetronome(bool),
    /// Preescucha `start..end` del sample en la voz aparte (inmediato).
    Preview {
        sample: Arc<Sample>,
        start: usize,
        end: usize,
    },
    /// Corta la preescucha (con fundido).
    StopPreview,
    /// Nota en vivo de un instrumento (pad o MIDI de entrada): suena hasta
    /// su `NoteOff`. Lleva el sample y el instrumento, como `Play`, así que
    /// suena también con el secuenciador parado.
    NoteOn {
        track: usize,
        sample: Arc<Sample>,
        instrument: crate::instrument::Instrument,
        start: usize,
        end: usize,
        rate: f64,
        gain: f32,
        key: u8,
    },
    /// Nota en vivo de un sintetizador (pad o MIDI de entrada): `pitch`
    /// semitonos sobre la raíz del patch, hasta su `NoteOff`. Lleva el
    /// patch, así que suena también antes de que entre el patrón.
    SynthOn {
        track: usize,
        patch: Patch,
        semitones: f32,
        gain: f32,
        key: u8,
        /// La expresión con la que empieza (ver `NoteMod`); `None`, una
        /// nota sin expresión (un pad del teclado).
        expr: Option<[f32; synth::AXES]>,
    },
    /// Expresión por nota (MPE): el eje `axis` de la nota en vivo de esa
    /// tecla va a `value` (suavizado). Inmediato.
    NoteMod {
        track: usize,
        key: u8,
        axis: u8,
        value: f32,
    },
    /// Suelta la nota en vivo de esa tecla: empieza su release.
    NoteOff { track: usize, key: u8 },
    /// Una nube de granos en vivo (un pad o MIDI) en una pista con granos:
    /// nace de `start..end` al pitch `rate` hasta su `GrainOff`.
    GrainOn {
        track: usize,
        sample: Arc<Sample>,
        start: usize,
        end: usize,
        rate: f64,
        gain: f32,
        key: u8,
    },
    /// Suelta la nube en vivo de esa tecla: no nacen más granos.
    GrainOff { track: usize, key: u8 },
    /// Pánico (inmediato): corta con el fundido mínimo todas las voces que
    /// suenan (cortes, pads, notas, sintetizadores, granos, preescucha y
    /// las colas de los efectos de corte), sin tocar el secuenciador. Con
    /// `hold`, además no deja nacer ninguna hasta `Resume`.
    Panic { hold: bool },
    /// Vuelven a nacer voces tras un pánico con `hold`.
    Resume,
    /// Voces a la vez entre todas las pistas (inmediato).
    SetVoiceLimit(usize),
}

/// Voces que pueden sonar a la vez entre todas las pistas (las notas de
/// los instrumentos y las voces de los sintetizadores), por defecto: al
/// llegar, una nota nueva roba la más antigua de cualquier pista.
pub const DEFAULT_VOICE_LIMIT: usize = 64;
/// Límite de voces más alto que se puede pedir.
pub const MAX_VOICE_LIMIT: usize = 256;

/// Cómo se reproduce un rango: ganancia, velocidad de lectura (pitch),
/// sentido y la forma del corte (envolvente; ver [`SliceShape`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Playback {
    pub gain: f32,
    /// Frames del sample por frame de salida: 2.0 es una octava arriba (y
    /// dura la mitad), 0.5 una octava abajo (y dura el doble).
    pub rate: f64,
    /// El pitch no cambia la duración (ver [`crate::shift`]).
    pub keep: bool,
    /// Formantes con `keep` (ver [`crate::shift`]).
    pub formant: Option<f32>,
    pub reverse: bool,
    pub shape: SliceShape,
}

impl Playback {
    pub const NORMAL: Playback = Playback {
        gain: 1.0,
        rate: 1.0,
        keep: false,
        formant: None,
        reverse: false,
        shape: SliceShape::DEFAULT,
    };
}

/// Cómo se lee un corte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayMode {
    /// Una vez, de principio a fin.
    #[default]
    Once,
    /// En bucle dentro del corte hasta que otro golpe (o la puerta, o el
    /// choke) lo corte.
    Loop,
    /// En bucle de ida y vuelta.
    PingPong,
}

/// Forma de un corte: su envolvente (ataque y cola, en ms; con 0, el
/// fundido mínimo de siempre, 1,5 ms, que evita los clics), su posición
/// en el estéreo, qué parte suena y cómo se lee. Se fija por corte
/// (`Pattern::with_shapes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliceShape {
    /// Rampa de entrada, en ms.
    pub attack_ms: f32,
    /// Rampa de salida al final del corte (o al cerrarse la puerta en el
    /// modo gate), en ms.
    pub release_ms: f32,
    /// Panorama, de -1 (izquierda) a 1 (derecha); 0, al centro sin tocar
    /// nada (ley de balance: el lado contrario baja, el propio no sube).
    pub pan: f32,
    /// Parte del corte que suena, desde su inicio: de 0,01 a 1 (entero).
    pub length: f32,
    pub play: PlayMode,
    /// En bucle (`PlayMode::Loop`), fundido cruzado en el salto, en ms (0:
    /// salto seco). Ver [`Voice::new`].
    pub crossfade_ms: f32,
    /// Curvas (`ramp`, `lfo`) de `attack`, `release`, `pan`, `length` y
    /// `crossfade` (índices [`SHAPE_ATTACK`]...): cada golpe toma su valor
    /// en el momento en que suena (la voz los lee al nacer).
    pub curves: ShapeCurves,
    /// Duración del golpe (`dur`): sin ella, lo que dure el corte (o su
    /// `length`). Se pasa a frames al sonar, con el tempo y el compás de
    /// ese momento ([`Dur::frames`]).
    pub dur: Option<Dur>,
    /// Cómo llega el corte a `dur` (ver [`Fit`]).
    pub fit: Fit,
    /// Con `fit = Loop`, el tramo que se repite, en ms desde el inicio del
    /// corte (en el sentido de lectura); sin ellos, la mitad central (de un
    /// cuarto a tres cuartos del corte).
    pub loop_start_ms: Option<f32>,
    pub loop_end_ms: Option<f32>,
    /// Curva de tono dentro del golpe: `bend` semitonos (negativo, cae;
    /// positivo, sube) en `bend_ms` ms desde que empieza, y luego se
    /// queda ahí. 0, sin curva (lo de siempre). Ver [`Bend`].
    pub bend: f32,
    pub bend_ms: f32,
    /// Suena al revés (como `'` en el paso; los dos juntos, también al
    /// revés).
    pub reverse: bool,
    /// Formantes del corte (semitonos, de ±[`crate::shift::MAX_FORMANT`]):
    /// con `%` o sin pitch, el timbre se mueve sin cambiar la nota (los
    /// granos con la corrección de formantes de siempre); manda sobre el
    /// de la pista. `None`: el de la pista.
    pub formant: Option<f32>,
    /// Curva de tiempo precalculada (ver [`crate::deform`]): el corte
    /// suena de un buffer que el script calcula al cargar
    /// (`Pattern::with_rendered`); aquí solo se dice cuál.
    pub warp: Option<crate::deform::Warp>,
    /// Difuminado con granos, precalculado como `warp`: de 0 a 1.
    pub smear: f32,
}

/// Semitonos máximos de `bend` (arriba o abajo).
pub const MAX_SLICE_BEND: f32 = 36.0;
/// Duración máxima de la curva de `bend`.
pub const MAX_BEND_MS: f32 = 10_000.0;
/// Lo más deprisa o despacio que lee un golpe al acabar su `bend` (la
/// curva se acorta para no pasar de aquí: más, la interpolación cuesta
/// demasiado).
const MAX_BEND_RATE: f64 = 8.0;

/// La curva de tono de un golpe (`bend`): la velocidad de lectura va de
/// `rate` a `rate · 2^(semitonos/12)` en `frames` frames, recta en
/// semitonos (exponencial en velocidad), y luego se queda. La posición es
/// la integral exacta de la velocidad, calculada en cada frame desde su
/// número (sin acumular): determinista y sin deriva.
#[derive(Clone, Copy)]
struct Bend {
    rate: f64,
    /// `semitonos · ln 2 / 12` (nunca 0).
    k: f64,
    frames: f64,
}

impl Bend {
    fn new(rate: f64, semitones: f32, ms: f32, sample_rate: u32) -> Option<Bend> {
        if semitones == 0.0 {
            return None;
        }
        // Que la velocidad final no pase de ×8 ni de ÷8.
        let top = 12.0 * (MAX_BEND_RATE / rate).log2();
        let bottom = 12.0 * (1.0 / (MAX_BEND_RATE * rate)).log2();
        let semitones = (semitones as f64).clamp(bottom, top);
        (semitones != 0.0).then(|| Bend {
            rate,
            k: semitones * std::f64::consts::LN_2 / 12.0,
            frames: ((ms as f64 / 1000.0 * sample_rate as f64).round()).max(1.0),
        })
    }

    /// Velocidad de lectura en el frame de salida `n`.
    #[inline]
    fn rate_at(&self, n: f64) -> f64 {
        self.rate * (self.k * (n / self.frames).min(1.0)).exp()
    }

    /// Frames del sample leídos hasta el frame de salida `n`.
    #[inline]
    fn offset(&self, n: f64) -> f64 {
        let t = self.frames;
        let during = |n: f64| self.rate * t / self.k * ((self.k * n / t).exp() - 1.0);
        if n <= t {
            during(n)
        } else {
            during(t) + self.rate_at(t) * (n - t)
        }
    }

    /// Frames de salida que tarda en leer `span` frames del sample.
    fn frames_for(&self, span: f64) -> f64 {
        let t = self.frames;
        let at_end = self.offset(t);
        if span <= at_end {
            t / self.k * (1.0 + self.k * span / (self.rate * t)).ln()
        } else {
            t + (span - at_end) / self.rate_at(t)
        }
    }
}

/// Duración de un golpe: en ms, en figuras (fracción de redonda, que son
/// 16 pasos: `"1/8"` es una corchea, 2 pasos, sea cual sea el compás) o en
/// compases (los del compás que suena).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dur {
    Ms(f32),
    Note { num: u16, den: u16 },
    Bars(u16),
}

/// Duración máxima de un golpe en ms, en compases y numerador y
/// denominador máximos de una figura.
pub const MAX_DUR_MS: f32 = 60_000.0;
pub const MAX_DUR_BARS: u16 = 16;
pub const MAX_DUR_NOTE: u16 = 256;

impl Dur {
    pub fn validate(&self) -> Result<(), &'static str> {
        match *self {
            Dur::Ms(ms) if !(ms > 0.0 && ms <= MAX_DUR_MS) => {
                Err("dur fuera de rango (más de 0 y hasta 60000 ms)")
            }
            Dur::Note { num, den }
                if !(1..=MAX_DUR_NOTE).contains(&num) || !(1..=MAX_DUR_NOTE).contains(&den) =>
            {
                Err("dur: la figura es n/d con n y d de 1 a 256 (\"1/8\")")
            }
            Dur::Note { num, den } if num as u32 * 16 > den as u32 * 16 * MAX_DUR_BARS as u32 => {
                Err("dur: como mucho 16 redondas")
            }
            Dur::Bars(n) if !(1..=MAX_DUR_BARS).contains(&n) => {
                Err("dur fuera de rango (1 a 16 compases)")
            }
            _ => Ok(()),
        }
    }

    /// Frames que dura (al menos 1) a `bpm` con compases de `bar_steps`
    /// pasos: se calcula de una vez desde el reloj de pasos (frames por
    /// paso por pasos, redondeado como el transporte), sin acumular nada,
    /// así que no deriva.
    pub fn frames(&self, bpm: f64, bar_steps: usize, sample_rate: u32) -> usize {
        let step = crate::sequencer::frames_per_step(bpm, sample_rate);
        let frames = match *self {
            Dur::Ms(ms) => ms as f64 / 1000.0 * sample_rate as f64,
            Dur::Note { num, den } => {
                (crate::sequencer::STEPS as u64 * num as u64) as f64 * step / den as f64
            }
            Dur::Bars(n) => (bar_steps as u64 * n as u64) as f64 * step,
        };
        (frames.round() as usize).max(1)
    }
}

/// Cómo llega un corte a su duración (`dur`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    /// Suena hasta `dur` (o hasta su final, si acaba antes) y se apaga con
    /// su cola (`release`, al menos el fundido mínimo): sin clics.
    #[default]
    Trim,
    /// Dura exactamente `dur` sin cambiar el tono: los granos alineados
    /// del pitch sin cambio de duración ([`crate::shift`]) recorren el
    /// corte más deprisa o más despacio.
    Stretch,
    /// Dura `dur` repitiendo un tramo del corte (`loop_start`..`loop_end`)
    /// con un fundido cruzado (`crossfade`) en la unión, como el bucle
    /// sostenido de un instrumento.
    Loop,
}

/// Lo que un paso cambia de la forma de su corte (`3{dur=1/8,fit=loop}`):
/// cada valor, si está, manda sobre el del corte.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HitShape {
    pub dur: Option<Dur>,
    pub fit: Option<Fit>,
    pub loop_start_ms: Option<f32>,
    pub loop_end_ms: Option<f32>,
    pub bend: Option<f32>,
    pub bend_ms: Option<f32>,
    pub reverse: Option<bool>,
    pub formant: Option<f32>,
    pub warp: Option<crate::deform::Warp>,
    pub smear: Option<f32>,
}

impl HitShape {
    pub fn is_empty(&self) -> bool {
        *self == HitShape::default()
    }
}

/// Parámetros de la forma de un corte que pueden seguir una curva, por
/// golpe (índices de [`ShapeCurves`]).
pub const SHAPE_ATTACK: usize = 0;
pub const SHAPE_RELEASE: usize = 1;
pub const SHAPE_PAN: usize = 2;
pub const SHAPE_LENGTH: usize = 3;
pub const SHAPE_CROSSFADE: usize = 4;
pub const SHAPE_BEND: usize = 5;
pub const SHAPE_BEND_TIME: usize = 6;
pub const SHAPE_FORMANT: usize = 7;
pub const SHAPE_PARAMS: usize = 8;

/// Una curva (o ninguna) por parámetro de la forma de un corte.
pub type ShapeCurves = [Option<crate::automation::Curve>; SHAPE_PARAMS];

impl SliceShape {
    pub const DEFAULT: SliceShape = SliceShape {
        attack_ms: 0.0,
        release_ms: 0.0,
        pan: 0.0,
        length: 1.0,
        play: PlayMode::Once,
        crossfade_ms: 0.0,
        curves: [None; SHAPE_PARAMS],
        dur: None,
        fit: Fit::Trim,
        loop_start_ms: None,
        loop_end_ms: None,
        bend: 0.0,
        bend_ms: DEFAULT_BEND_MS,
        reverse: false,
        formant: None,
        warp: None,
        smear: 0.0,
    };

    /// La forma con lo que cambia el paso (manda el paso).
    pub fn with_hit(mut self, hit: &HitShape) -> SliceShape {
        if hit.dur.is_some() {
            self.dur = hit.dur;
        }
        if let Some(fit) = hit.fit {
            self.fit = fit;
        }
        if hit.loop_start_ms.is_some() {
            self.loop_start_ms = hit.loop_start_ms;
        }
        if hit.loop_end_ms.is_some() {
            self.loop_end_ms = hit.loop_end_ms;
        }
        if let Some(bend) = hit.bend {
            self.bend = bend;
            self.curves[SHAPE_BEND] = None;
        }
        if let Some(ms) = hit.bend_ms {
            self.bend_ms = ms;
            self.curves[SHAPE_BEND_TIME] = None;
        }
        if let Some(reverse) = hit.reverse {
            self.reverse = reverse;
        }
        if hit.formant.is_some() {
            self.formant = hit.formant;
            self.curves[SHAPE_FORMANT] = None;
        }
        if hit.warp.is_some() {
            self.warp = hit.warp;
        }
        if let Some(smear) = hit.smear {
            self.smear = smear;
        }
        self
    }

    /// Hay que precalcular el corte (`warp` o `smear`).
    pub fn rendered(&self) -> bool {
        self.warp.is_some() || self.smear > 0.0
    }

    /// El tramo que repite `fit = Loop` en un corte de `span` frames a
    /// `rate` Hz: desplazamientos desde el inicio (en el sentido de
    /// lectura), dentro del corte y de al menos 2 frames.
    pub(crate) fn loop_span(&self, span: usize, rate: u32) -> Option<(usize, usize)> {
        if span < 4 {
            return None;
        }
        let ms = |ms: f32| (ms as f64 / 1000.0 * rate as f64).round() as usize;
        let start = self.loop_start_ms.map_or(span / 4, ms).min(span - 2);
        let end = self.loop_end_ms.map_or(span * 3 / 4, ms).min(span);
        (end >= start + 2).then_some((start, end))
    }

    /// Rango de cada parámetro con curva.
    pub fn curve_range(param: usize) -> (f32, f32) {
        match param {
            SHAPE_ATTACK => (0.0, MAX_ATTACK_MS),
            SHAPE_RELEASE => (0.0, MAX_RELEASE_MS),
            SHAPE_PAN => (-1.0, 1.0),
            SHAPE_LENGTH => (0.01, 1.0),
            SHAPE_CROSSFADE => (0.0, MAX_CROSSFADE_MS),
            SHAPE_BEND => (-MAX_SLICE_BEND, MAX_SLICE_BEND),
            SHAPE_BEND_TIME => (1.0, MAX_BEND_MS),
            _ => (-crate::shift::MAX_FORMANT, crate::shift::MAX_FORMANT),
        }
    }

    /// Tiene alguna curva.
    pub(crate) fn moving(&self) -> bool {
        self.curves.iter().any(Option::is_some)
    }

    /// La forma con la que suena un golpe en `steps`/`seconds` de la
    /// canción (con las macros en `macros`): los parámetros con curva
    /// toman su valor ahí.
    pub(crate) fn at(&self, steps: f64, seconds: f64, env: &CurveEnv) -> SliceShape {
        let mut shape = *self;
        for (param, curve) in self.curves.iter().enumerate() {
            let Some(curve) = curve else { continue };
            let value = curve.value_in(steps, seconds, 0.0, env, false);
            match param {
                SHAPE_ATTACK => shape.attack_ms = value,
                SHAPE_RELEASE => shape.release_ms = value,
                SHAPE_PAN => shape.pan = value,
                SHAPE_LENGTH => shape.length = value,
                SHAPE_CROSSFADE => shape.crossfade_ms = value,
                SHAPE_BEND => shape.bend = value,
                SHAPE_BEND_TIME => shape.bend_ms = value,
                _ => shape.formant = Some(value),
            }
        }
        shape
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        for (param, curve) in self.curves.iter().enumerate() {
            let Some(curve) = curve else { continue };
            let (lo, hi) = Self::curve_range(param);
            let (a, b) = curve.bounds();
            if ![a, b].iter().all(|v| (lo..=hi).contains(v)) {
                return Err("la curva de la forma del corte se sale del rango del parámetro");
            }
            crate::automation::check_curve(curve)?;
        }
        if !(0.0..=MAX_ATTACK_MS).contains(&self.attack_ms) {
            return Err("ataque fuera de rango (0 a 2000 ms)");
        }
        if !(0.0..=MAX_RELEASE_MS).contains(&self.release_ms) {
            return Err("cola fuera de rango (0 a 5000 ms)");
        }
        if !(-1.0..=1.0).contains(&self.pan) {
            return Err("pan fuera de rango (-1 a 1)");
        }
        if !(0.01..=1.0).contains(&self.length) {
            return Err("length fuera de rango (0.01 a 1: la parte del corte que suena)");
        }
        if !(0.0..=MAX_CROSSFADE_MS).contains(&self.crossfade_ms) {
            return Err("crossfade fuera de rango (0 a 1000 ms)");
        }
        if let Some(dur) = &self.dur {
            dur.validate()?;
            if self.play != PlayMode::Once {
                return Err("dur va con play = \"normal\" (para sostenerlo, fit = \"loop\")");
            }
        }
        if !(-MAX_SLICE_BEND..=MAX_SLICE_BEND).contains(&self.bend) {
            return Err("bend fuera de rango (-36 a 36 semitonos)");
        }
        if !(1.0..=MAX_BEND_MS).contains(&self.bend_ms) {
            return Err("bend_time fuera de rango (1 a 10000 ms)");
        }
        crate::shift::check_formant(self.formant)?;
        if !(0.0..=1.0).contains(&self.smear) {
            return Err("smear fuera de rango (0 a 1)");
        }
        let point = |ms: Option<f32>| ms.is_none_or(|ms| (0.0..=MAX_DUR_MS).contains(&ms));
        if !point(self.loop_start_ms) || !point(self.loop_end_ms) {
            return Err("loop_start y loop_end van en ms desde el inicio del corte (0 o más)");
        }
        if let (Some(a), Some(b)) = (self.loop_start_ms, self.loop_end_ms)
            && b <= a
        {
            return Err("loop_end tiene que ir después de loop_start");
        }
        Ok(())
    }

    /// El rango que suena de un corte (`length`).
    pub fn range(&self, range: Range<usize>) -> Range<usize> {
        if self.length >= 1.0 {
            return range;
        }
        let frames = ((range.len() as f64 * self.length as f64).round() as usize).max(1);
        range.start..(range.start + frames).min(range.end)
    }
}

impl Default for SliceShape {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Ataque y cola máximos de un corte.
pub const MAX_ATTACK_MS: f32 = 2000.0;
/// Fundido máximo en el salto de un bucle de corte.
pub const MAX_CROSSFADE_MS: f32 = 1000.0;
pub const MAX_RELEASE_MS: f32 = 5000.0;
/// Grupos de choke: de 1 a este.
pub const MAX_CHOKE: u8 = 16;
/// Duración por defecto de la curva de `bend`.
pub const DEFAULT_BEND_MS: f32 = 100.0;
/// Lo que más acelera o frena un corte `fit = Stretch` (la proporción
/// entre su duración y `dur`; más allá, se queda en este).
pub const MAX_FIT_STRETCH: f64 = 16.0;

struct Voice {
    sample: Arc<Sample>,
    start: usize,
    end: usize,
    playback: Playback,
    /// Frames de salida ya renderizados y total que dura la voz.
    rendered: usize,
    length: usize,
    /// Fundido mínimo (el de interrumpir una voz), y rampas de entrada y de
    /// salida (al menos el mínimo; más con ataque o cola).
    fade: usize,
    fade_in: usize,
    fade_out: usize,
    /// Fundido de salida en curso: frames que quedan y total (voz
    /// interrumpida o puerta cerrada en el modo gate).
    release: Option<(usize, usize)>,
    /// Modo gate: frame de salida en el que se cierra la puerta.
    gate_at: Option<usize>,
    /// Pitch que conserva la duración: los granos (con pitch 0, ninguno).
    shift: Option<Shift>,
    /// Efectos de su corte, con su estado (sin ellos, ninguno).
    fx: Option<VoiceFx>,
    /// En bucle: el fundido del salto (ver [`Voice::new`]).
    seam: Option<Seam>,
    /// Con `fit = Loop`: el tramo que se repite hasta `dur`.
    sustain: Option<Sustain>,
    /// Curva de tono del golpe (`bend`).
    bend: Option<Bend>,
    /// Sin rampas de entrada ni de salida (una pista congelada); el
    /// fundido de interrumpirla, sí.
    raw: bool,
    /// Su modulación por golpe (sin ella, ninguna).
    modu: Option<VoiceMod>,
}

/// La modulación por golpe de una voz de corte (ver
/// [`crate::modulation`]): volumen, pan, pitch (leyendo el corte a la
/// velocidad que toca en cada frame) y el corte de un filtro paso bajo de
/// la voz.
#[derive(Clone, Copy)]
struct VoiceMod {
    m: crate::modulation::ModVoice,
    /// Lleva pitch (solo sin granos ni `bend`): lo leído del corte desde
    /// su inicio y la velocidad de ahora.
    pitched: bool,
    pos: f64,
    speed: f64,
    /// Lleva filtro: la memoria de cada canal (SVF) y su coeficiente al
    /// principio y al final del trozo de control.
    filtered: bool,
    svf: [[f32; 2]; 2],
    g: (f32, f32),
}

/// El coeficiente `tan(π·f/fs)` del filtro de una voz para el corte
/// normalizado `v`, con la frecuencia por debajo de Nyquist.
fn voice_filter_g(v: f32, sample_rate: f32) -> f32 {
    let hz = crate::modulation::cutoff_hz(v).min(0.45 * sample_rate);
    (std::f32::consts::PI * hz / sample_rate).tan()
}

/// Un paso del filtro paso bajo de una voz (SVF de dos polos, q 0,707):
/// estable con cualquier `g` positivo, aunque cambie en cada muestra.
#[inline]
fn voice_svf(z: &mut [f32; 2], x: f32, g: f32) -> f32 {
    let k = std::f32::consts::SQRT_2;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let v3 = x - z[1];
    let v1 = a1 * z[0] + a2 * v3;
    let v2 = z[1] + a2 * z[0] + a3 * v3;
    z[0] = 2.0 * v1 - z[0];
    z[1] = 2.0 * v2 - z[1];
    if !(z[0].is_finite() && z[1].is_finite()) {
        *z = [0.0; 2];
        return 0.0;
    }
    v2
}

/// El tramo que repite un corte con `fit = Loop`, como desplazamientos
/// desde el inicio de la voz (en frames del sample y en su sentido de
/// lectura), y el fundido cruzado de la unión: los últimos `fade` frames
/// antes de `end` se funden con los de antes de `start`, así al saltar ya
/// suena lo que sigue (como el bucle sostenido de un instrumento).
#[derive(Clone, Copy)]
struct Sustain {
    start: f64,
    end: f64,
    fade: f64,
}

impl Sustain {
    /// Dónde se lee el desplazamiento `offset` y, en el fundido, dónde se
    /// lee lo que entra y cuánto pesa.
    #[inline]
    fn fold(&self, offset: f64) -> (f64, Option<(f64, f32)>) {
        let span = self.end - self.start;
        let q = if offset < self.end {
            offset
        } else {
            self.start + (offset - self.start).rem_euclid(span)
        };
        let from = self.end - self.fade;
        if self.fade > 0.0 && q >= from {
            let t = ((q - from) / self.fade) as f32;
            (q, Some((q - span, t)))
        } else {
            (q, None)
        }
    }
}

/// Fundido cruzado en el salto de un bucle de corte: `frames` frames del
/// sample, con lo que hay antes del inicio (`before`, como el bucle del
/// instrumento) o, si no hay sitio, con lo que sigue al final.
#[derive(Clone, Copy)]
struct Seam {
    frames: usize,
    before: bool,
}

impl Seam {
    /// El fundido de un bucle `start..end` de `sample` así reproducido, si
    /// lo hay: `crossfade_ms` (como mucho el corte entero) con lo de antes
    /// del inicio en el sentido de lectura; si no cabe, con lo de después
    /// del final; si no cabe ninguno entero, con el que más sitio tenga.
    fn new(sample: &Sample, start: usize, end: usize, playback: &Playback) -> Option<Seam> {
        let shape = playback.shape;
        if shape.play != PlayMode::Loop || shape.crossfade_ms <= 0.0 {
            return None;
        }
        let wanted =
            ((shape.crossfade_ms / 1000.0 * sample.sample_rate() as f32) as usize).min(end - start);
        let (head, tail) = (start, sample.frames() - end);
        // Antes del inicio y después del final, en el sentido de lectura.
        let (before, after) = if playback.reverse {
            (tail, head)
        } else {
            (head, tail)
        };
        let seam = if before >= wanted {
            Seam {
                frames: wanted,
                before: true,
            }
        } else if after >= wanted {
            Seam {
                frames: wanted,
                before: false,
            }
        } else {
            Seam {
                frames: before.max(after),
                before: before >= after,
            }
        };
        (seam.frames > 0).then_some(seam)
    }
}

/// Lo que se puede fundir en el salto del bucle del corte `start..end` de un
/// sample de `frames` frames (lo de antes del inicio o lo de después del
/// final, lo que más haya), en frames.
pub fn loop_seam_room(start: usize, end: usize, frames: usize) -> usize {
    start.max(frames.saturating_sub(end))
}

impl Voice {
    fn new(sample: Arc<Sample>, start: usize, end: usize, playback: Playback) -> Self {
        Self::lasting(sample, start, end, playback, None)
    }

    /// Como [`Voice::new`], con la duración `dur` en frames de salida (la
    /// de `SliceShape::dur` ya resuelta) según su `fit`; sin ella, la de
    /// siempre.
    fn lasting(
        sample: Arc<Sample>,
        start: usize,
        end: usize,
        playback: Playback,
        dur: Option<usize>,
    ) -> Self {
        let mut playback = playback;
        if playback.shape.reverse {
            playback.reverse = true;
        }
        // Los formantes del corte mandan; sin pitch, el golpe pasa por los
        // granos como un `%0` (con `^`, los formantes se mueven con el tono
        // como siempre).
        if let Some(formant) = playback.shape.formant {
            playback.formant = Some(formant);
            if !playback.keep && playback.rate == 1.0 {
                playback.keep = true;
            }
        } else if playback.formant.is_some_and(|f| f != 0.0)
            && !playback.keep
            && playback.rate == 1.0
        {
            // El de la pista (`pista:formant`) con la misma regla: en un
            // golpe sin pitch también mueve el timbre (con 0, nada cambia;
            // con `^`, los formantes siguen moviéndose con el tono).
            playback.keep = true;
        }
        let rate = sample.sample_rate() as f32;
        let fade = ((FADE_SECONDS * rate) as usize).max(1);
        let ms = |ms: f32| (ms / 1000.0 * rate) as usize;
        let frames = end - start;
        let fit = dur.map(|d| (d, playback.shape.fit));
        let shift = match fit {
            // Estirado: los granos recorren el corte en `dur` frames y leen
            // al pitch del golpe (el tono no cambia con la duración).
            Some((d, Fit::Stretch)) if frames > 1 => {
                let advance = (frames - 1) as f64 / d.max(2).saturating_sub(1) as f64;
                Some(
                    Shift::new(playback.rate, sample.sample_rate(), playback.formant)
                        .with_advance(advance.clamp(1.0 / MAX_FIT_STRETCH, MAX_FIT_STRETCH)),
                )
            }
            _ => (playback.keep && Shift::needed(playback.rate, playback.formant))
                .then(|| Shift::new(playback.rate, sample.sample_rate(), playback.formant)),
        };
        // Con los granos, la voz avanza por el sample a velocidad 1 (y
        // leen a un tono fijo: sin `bend`).
        let speed = if shift.is_some() { 1.0 } else { playback.rate };
        let bend = match shift {
            Some(_) => None,
            None => Bend::new(
                playback.rate,
                playback.shape.bend,
                playback.shape.bend_ms,
                sample.sample_rate(),
            ),
        };
        // Último frame de salida: el que lee el último frame del rango. En
        // bucle, la voz no acaba sola.
        let natural = match (frames, playback.shape.play, bend) {
            (0, _, _) => 0,
            (_, PlayMode::Loop | PlayMode::PingPong, _) => usize::MAX,
            (frames, PlayMode::Once, None) => ((frames - 1) as f64 / speed).floor() as usize + 1,
            (frames, PlayMode::Once, Some(b)) => {
                b.frames_for((frames - 1) as f64).floor() as usize + 1
            }
        };
        let sustain = match fit {
            Some((_, Fit::Loop)) => {
                playback
                    .shape
                    .loop_span(frames, sample.sample_rate())
                    .map(|(a, b)| Sustain {
                        start: a as f64,
                        end: b as f64,
                        // Como mucho lo que hay antes del inicio y el tramo.
                        fade: ms(playback.shape.crossfade_ms).min(a).min(b - a) as f64,
                    })
            }
            _ => None,
        };
        let length = match fit {
            None | Some((_, Fit::Trim)) => dur.map_or(natural, |d| d.min(natural)),
            Some((d, Fit::Stretch)) => d,
            // Sin tramo que repetir (un corte de muy pocos frames), recorta.
            Some((d, Fit::Loop)) => {
                if sustain.is_some() {
                    d
                } else {
                    d.min(natural)
                }
            }
        };
        let seam = Seam::new(&sample, start, end, &playback);
        Voice {
            sample,
            start,
            end,
            playback,
            rendered: 0,
            length,
            fade,
            fade_in: fade.max(ms(playback.shape.attack_ms)),
            fade_out: fade.max(ms(playback.shape.release_ms)),
            release: None,
            gate_at: None,
            shift,
            fx: None,
            seam,
            sustain,
            bend,
            raw: false,
            modu: None,
        }
    }

    /// Con su modulación por golpe. El pitch solo se mueve sin granos ni
    /// `bend`; con él, la voz lee el corte a la velocidad de cada frame y
    /// acaba al llegar al final (si no lleva `dur` ni bucle).
    fn with_mod(mut self, (m, has): (crate::modulation::ModVoice, [bool; 4])) -> Self {
        use crate::modulation::{CUTOFF, PITCH};
        let pitched = has[PITCH] && self.shift.is_none() && self.bend.is_none();
        if pitched
            && self.playback.shape.play == PlayMode::Once
            && self.sustain.is_none()
            && self.length != 0
        {
            // La duración la da la lectura; con `dur`, la que se pidió
            // (y como mucho, hasta el final del corte).
            self.length = usize::MAX;
        }
        self.modu = Some(VoiceMod {
            m,
            pitched,
            pos: 0.0,
            speed: self.playback.rate,
            filtered: has[CUTOFF],
            svf: [[0.0; 2]; 2],
            g: (0.0, 0.0),
        });
        self
    }

    /// Su modulación es de la tabla de mod sets número `generation`.
    fn uses_mods(&self, generation: u32) -> bool {
        self.modu.is_some_and(|m| m.m.generation == generation)
    }

    /// Sin rampas de entrada ni de salida (ver [`Pattern::with_raw`]).
    fn raw(mut self) -> Self {
        self.raw = true;
        self
    }

    /// La voz pasa por los efectos de su corte.
    fn with_fx(mut self, fx: Option<VoiceFx>) -> Self {
        self.fx = fx;
        self
    }

    /// Ha acabado, pero los efectos de su corte siguen con su cola.
    fn ringing(&self) -> bool {
        !self.is_active() && self.fx.as_ref().is_some_and(VoiceFx::ringing)
    }

    /// Suma la voz en `out` pasando por los efectos de su corte (en
    /// `scratch`, del mismo tamaño); sin efectos, directa. `clock`: la
    /// posición de la canción al empezar `out`.
    fn mix_with_fx(&mut self, out: &mut [f32], scratch: &mut [f32], clock: &Clock) {
        if self.fx.is_none() {
            self.mix_into(out, clock);
            return;
        }
        if !self.is_active() && !self.ringing() {
            return;
        }
        let scratch = &mut scratch[..out.len()];
        scratch.fill(0.0);
        self.mix_into(scratch, clock);
        let ended = !self.is_active();
        let Some(fx) = &mut self.fx else { return };
        fx.process(scratch, clock);
        if ended {
            fx.spend_tail(out.len() / 2);
        }
        for (o, x) in out.iter_mut().zip(scratch.iter()) {
            *o += *x;
        }
    }

    /// Modo gate: la voz empieza su cola tras `frames` frames de salida.
    fn with_gate(mut self, frames: usize) -> Self {
        self.gate_at = Some(frames);
        self
    }

    fn is_active(&self) -> bool {
        self.rendered < self.length && !matches!(self.release, Some((0, _)))
    }

    /// Corta la voz con el fundido mínimo y, con ella, la cola de los
    /// efectos de su corte (el pánico).
    fn hush(&mut self) {
        self.release();
        if let Some(fx) = &mut self.fx {
            fx.hush();
        }
    }

    /// Empieza un fundido de salida aunque el corte no haya terminado.
    fn release(&mut self) {
        if self.release.is_none() {
            self.release = Some((self.fade, self.fade));
        }
    }

    /// Envolvente del frame actual: rampa de entrada desde el inicio de la
    /// reproducción, de salida hacia su final y, si se interrumpió (o se
    /// cerró la puerta), la del release. En tiempo de salida, así es igual
    /// con pitch o reverse.
    fn envelope(&self) -> f32 {
        let from_start = self.rendered as f32 / self.fade_in as f32;
        let mut gain = if self.raw {
            1.0
        } else if self.length == usize::MAX {
            // En bucle no hay final al que llegar.
            from_start.min(1.0)
        } else {
            let to_end = (self.length - 1 - self.rendered) as f32 / self.fade_out as f32;
            from_start.min(to_end).min(1.0)
        };
        if let Some((left, total)) = self.release {
            gain *= (left - 1) as f32 / total as f32;
        }
        gain
    }

    /// Frame del sample para el frame de salida actual, interpolado si la
    /// posición cae entre dos frames o el pitch sube (ver [`crate::interp`]).
    /// Con el pitch que conserva la duración, la suma de sus dos granos
    /// (con la corrección de formantes, si la hay).
    fn read(&mut self) -> (f32, f32) {
        let (start, end, playback, seam) = (self.start, self.end, self.playback, self.seam);
        let sustain = self.sustain;
        let sample = &self.sample;
        // Con la modulación de pitch, lo leído y la velocidad de ahora.
        let pitched = self.modu.filter(|m| m.pitched).map(|m| (m.pos, m.speed));
        // Con `bend`, la velocidad de ahora (para el filtro antialias).
        let speed = match (pitched, self.bend) {
            (Some((_, speed)), _) => speed,
            (None, None) => playback.rate,
            (None, Some(b)) => b.rate_at(self.rendered as f64),
        };
        let plain = |offset: f64| {
            let pos = voice_position(start, end, &playback, offset);
            let main = crate::interp::read(sample, pos, start, end, speed);
            match seam {
                Some(seam) => seam_mix(sample, start, end, &playback, seam, offset, main),
                None => main,
            }
        };
        let read_at = |offset: f64| match sustain {
            None => plain(offset),
            Some(s) => {
                let (q, fade) = s.fold(offset);
                let main = plain(q);
                let Some((from, t)) = fade else { return main };
                let (fl, fr) = plain(from);
                (main.0 + t * (fl - main.0), main.1 + t * (fr - main.1))
            }
        };
        let axis = |offset: f64| match sustain {
            None => offset,
            Some(s) => s.fold(offset).0,
        };
        let Some(shift) = self.shift.as_mut() else {
            return match (pitched, self.bend) {
                (Some((pos, _)), _) => read_at(pos),
                (None, None) => read_at(self.rendered as f64 * playback.rate),
                (None, Some(b)) => read_at(b.offset(self.rendered as f64)),
            };
        };
        let span = (end - start) as f64;
        // Sin bucle, ningún grano pasa del final del corte.
        let fit = (playback.shape.play == PlayMode::Once && sustain.is_none())
            .then(|| span - 1.0 - shift.reach());
        let grains = shift.grains(self.rendered as u64, fit, |offset| {
            crate::shift::mono_at(
                sample,
                voice_position(start, end, &playback, axis(offset)),
                start,
                end,
            )
        });
        let (mut l, mut r) = (0.0, 0.0);
        for (offset, weight) in grains {
            if weight == 0.0 || (fit.is_some() && offset > span - 1.0) {
                continue;
            }
            let (gl, gr) = read_at(offset);
            l += weight * gl;
            r += weight * gr;
        }
        shift.correct((l, r))
    }

    /// Suma la voz en `out` (estéreo entrelazado). `clock`: la canción al
    /// empezar `out` (para los parámetros con curva de la modulación).
    fn mix_into(&mut self, out: &mut [f32], clock: &Clock) {
        if self.modu.is_some() {
            self.mix_modulated(out, clock);
            return;
        }
        for frame in out.as_chunks_mut::<2>().0 {
            // Modo gate: al cerrarse la puerta empieza la cola.
            if self.gate_at == Some(self.rendered) && self.release.is_none() {
                self.release = Some((self.fade_out, self.fade_out));
            }
            if !self.is_active() {
                break;
            }
            let gain = self.playback.gain * self.envelope();
            let (l, r) = self.read();
            // Ley de balance: al centro, los dos lados por 1 (sin cambios).
            let pan = self.playback.shape.pan;
            frame[0] += (1.0 - pan).min(1.0) * (gain * l);
            frame[1] += (1.0 + pan).min(1.0) * (gain * r);
            self.rendered += 1;
            if let Some((left, _)) = &mut self.release {
                *left -= 1;
            }
        }
    }

    /// Como [`Voice::mix_into`], con su modulación por golpe: cada frame,
    /// el volumen, el pan, la velocidad de lectura y el filtro que dan sus
    /// cadenas (ver [`crate::modulation`]).
    fn mix_modulated(&mut self, out: &mut [f32], clock: &Clock) {
        use crate::modulation::{CUTOFF, ModAt, PAN, PITCH, VOL};
        let sr = self.sample.sample_rate() as f32;
        let span = (self.end - self.start) as f64;
        let ends_reading = self.playback.shape.play == PlayMode::Once && self.sustain.is_none();
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if self.gate_at == Some(self.rendered) && self.release.is_none() {
                self.release = Some((self.fade_out, self.fade_out));
            }
            if !self.is_active() {
                break;
            }
            let Some(vm) = &mut self.modu else { break };
            let set = clock
                .mods
                .get(vm.m.generation)
                .and_then(|t| t.get(vm.m.slot as usize));
            let v = vm.m.next(set, || ModAt {
                steps: clock.steps + i as f64 / clock.frames_per_step,
                seconds: clock.seconds + i as f64 / clock.sample_rate as f64,
                frames_per_step: clock.frames_per_step,
                env: &clock.env,
            });
            if vm.filtered && vm.m.fresh() {
                let (a, b, _) = vm.m.segment(CUTOFF);
                vm.g = (voice_filter_g(a, sr), voice_filter_g(b, sr));
            }
            if vm.pitched {
                let semitones = (v[PITCH] * vm.m.range) as f64;
                vm.speed = (self.playback.rate * (semitones / 12.0).exp2())
                    .clamp(1.0 / MAX_BEND_RATE, MAX_BEND_RATE);
                // Al final del corte: un fundido corto y se acaba.
                if ends_reading
                    && self.release.is_none()
                    && span - 1.0 - vm.pos <= self.fade as f64 * vm.speed
                {
                    self.release = Some((self.fade, self.fade));
                }
            }
            let (filtered, g, pitched) = (vm.filtered, vm.g, vm.pitched);
            let u = vm.m.segment(CUTOFF).2;
            let gain = self.playback.gain * self.envelope() * v[VOL];
            let (mut l, mut r) = self.read();
            if filtered && let Some(vm) = &mut self.modu {
                let g = g.0 + (g.1 - g.0) * u;
                l = voice_svf(&mut vm.svf[0], l, g);
                r = voice_svf(&mut vm.svf[1], r, g);
            }
            let pan = (self.playback.shape.pan + v[PAN]).clamp(-1.0, 1.0);
            frame[0] += (1.0 - pan).min(1.0) * (gain * l);
            frame[1] += (1.0 + pan).min(1.0) * (gain * r);
            self.rendered += 1;
            if pitched && let Some(vm) = &mut self.modu {
                vm.pos += vm.speed;
            }
            if let Some((left, _)) = &mut self.release {
                *left -= 1;
            }
        }
    }
}

/// En el fundido del salto de un bucle de corte, `main` (lo que lee la voz
/// en `offset`) mezclado con lo que hay fuera del corte. Con `before`: en
/// los últimos `frames` de cada vuelta, va hacia lo que hay justo antes del
/// inicio, de modo que al saltar ya suena lo que sigue (el inicio). Si no,
/// en los primeros `frames` de cada vuelta salvo la primera, viene de lo
/// que seguiría tras el final. Fuera del fundido, `main` tal cual.
fn seam_mix(
    sample: &Sample,
    start: usize,
    end: usize,
    playback: &Playback,
    seam: Seam,
    offset: f64,
    main: (f32, f32),
) -> (f32, f32) {
    let span = (end - start) as f64;
    let x = seam.frames as f64;
    let q = offset.rem_euclid(span);
    // `t`: lo que pesa lo de fuera; `outside`: dónde se lee (desplazamiento
    // desde el inicio, negativo antes de él).
    let (t, outside) = if seam.before {
        if q < span - x {
            return main;
        }
        ((q - (span - x)) / x, q - span)
    } else {
        if q >= x || offset < span {
            return main;
        }
        (1.0 - q / x, q + span)
    };
    let pos = if playback.reverse {
        (end - 1) as f64 - outside
    } else {
        start as f64 + outside
    };
    let (ol, or) = crate::interp::read(sample, pos, 0, sample.frames(), playback.rate);
    let t = t as f32;
    (main.0 + t * (ol - main.0), main.1 + t * (or - main.1))
}

/// Posición en el sample del desplazamiento `offset` desde el inicio de
/// una voz que toca `start..end` así (con su bucle y su sentido).
fn voice_position(start: usize, end: usize, playback: &Playback, mut offset: f64) -> f64 {
    let span = (end - start) as f64;
    match playback.shape.play {
        PlayMode::Once => {}
        PlayMode::Loop => offset = offset.rem_euclid(span),
        PlayMode::PingPong => {
            // Ida y vuelta sin repetir los extremos: 0, 1 … n-1, n-2 … 1.
            let last = span - 1.0;
            offset = if last > 0.0 {
                let t = offset.rem_euclid(2.0 * last);
                if t <= last { t } else { 2.0 * last - t }
            } else {
                0.0
            };
        }
    }
    if playback.reverse {
        (end - 1) as f64 - offset
    } else {
        start as f64 + offset
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SendError {
    /// La cola de comandos está llena; el comando no se envió.
    QueueFull,
    /// El número de corte no existe.
    NoSuchSlice { index: usize, count: usize },
    /// BPM fuera de rango.
    InvalidBpm(f64),
    /// Parámetro de un paso fuera de rango.
    InvalidStep { step: usize, reason: &'static str },
    /// Número de pista fuera de rango.
    NoSuchTrack(usize),
    /// Volumen de pista fuera de rango.
    InvalidTrackGain(f32),
    /// Efecto de pista con parámetros fuera de rango.
    InvalidFx(&'static str),
    /// Ciclo de patrón con un número de compases fuera de rango.
    InvalidCycle(usize),
    /// Longitud de patrón fuera de rango (o vueltas de distinta longitud).
    InvalidLength(usize),
    /// Envío o parámetro de un bus fuera de rango.
    InvalidBus(&'static str),
    /// Instrumento con parámetros fuera de rango.
    InvalidInstrument(&'static str),
    /// Granos con parámetros fuera de rango.
    InvalidGranular(&'static str),
    /// Sintetizador con parámetros fuera de rango (o en una pista que no
    /// puede tenerlo).
    InvalidSynth(&'static str),
    /// Arreglo (secciones y línea de tiempo) no válido.
    InvalidArrangement(&'static str),
    /// Etiqueta de patrón por encima de `MAX_TAG`.
    InvalidTag(u32),
    /// Compás de arranque por encima de [`MAX_START_BAR`].
    InvalidStartBar(u64),
    /// Grupo con parámetros fuera de rango (o una pista que va a un grupo
    /// que no existe).
    InvalidGroup(&'static str),
    /// Macro que no existe o valor fuera de 0 a 1.
    InvalidMacro(&'static str),
    /// Límite de voces fuera de 1 a [`MAX_VOICE_LIMIT`].
    InvalidVoiceLimit(usize),
    /// Modulación por golpe no válida (ver [`crate::modulation`]).
    InvalidMod(&'static str),
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SendError::QueueFull => write!(f, "cola de comandos llena"),
            SendError::NoSuchSlice { index, count } => {
                write!(f, "no existe el corte {index} (hay {count})")
            }
            SendError::InvalidFx(reason) => write!(f, "efecto: {reason}"),
            SendError::InvalidBus(reason) => write!(f, "envío: {reason}"),
            SendError::InvalidInstrument(reason) => write!(f, "instrumento: {reason}"),
            SendError::InvalidGranular(reason) => write!(f, "granos: {reason}"),
            SendError::InvalidSynth(reason) => write!(f, "sintetizador: {reason}"),
            SendError::InvalidArrangement(reason) => write!(f, "arreglo: {reason}"),
            SendError::InvalidGroup(reason) => write!(f, "grupo: {reason}"),
            SendError::InvalidMacro(reason) => write!(f, "macro: {reason}"),
            SendError::InvalidMod(reason) => write!(f, "modulación: {reason}"),
            SendError::InvalidVoiceLimit(n) => {
                write!(
                    f,
                    "límite de voces {n} fuera de rango (1 a {MAX_VOICE_LIMIT})"
                )
            }
            SendError::InvalidStartBar(bar) => write!(
                f,
                "compás de arranque {bar} fuera de rango (0 a {MAX_START_BAR})"
            ),
            SendError::InvalidTag(tag) => {
                write!(
                    f,
                    "etiqueta de patrón {tag} fuera de rango (0 a {})",
                    crate::MAX_TAG
                )
            }
            SendError::InvalidCycle(bars) => write!(
                f,
                "ciclo de {bars} compases fuera de rango (1 a {})",
                crate::sequencer::MAX_CYCLE_BARS
            ),
            SendError::InvalidLength(steps) => write!(
                f,
                "patrón de {steps} pasos fuera de rango (1 a {})",
                crate::sequencer::MAX_STEPS
            ),
            SendError::InvalidTrackGain(gain) => {
                write!(f, "volumen de pista {gain} fuera de rango (0 a 4)")
            }
            SendError::NoSuchTrack(track) => {
                write!(f, "no existe la pista {track} (máximo {MAX_TRACKS})")
            }
            SendError::InvalidStep { step, reason } => {
                write!(f, "paso {}: {reason}", step + 1)
            }
            SendError::InvalidBpm(bpm) => write!(
                f,
                "BPM {bpm} fuera de rango ({}-{})",
                crate::sequencer::MIN_BPM,
                crate::sequencer::MAX_BPM
            ),
        }
    }
}

impl std::error::Error for SendError {}

/// Cada macro, de 0 a 1.
/// Cada mando con un destino que existe y un rango de números.
fn check_knobs(knobs: &crate::knob::Knobs) -> Result<(), SendError> {
    use crate::knob::KnobTarget;
    for knob in knobs.iter().flatten() {
        let ok = knob.min.is_finite()
            && knob.max.is_finite()
            && match knob.target {
                KnobTarget::Fx { track, slot, param } => {
                    (track as usize) < MAX_TRACKS
                        && (slot as usize) < MAX_FX
                        && (param as usize) < MAX_PARAMS
                }
                KnobTarget::Mix { track, index } => {
                    (track as usize) < MAX_TRACKS && (index as usize) < MIX_PARAMS
                }
                KnobTarget::Bus { param } => (param as usize) < crate::bus::BUS_PARAMS,
                KnobTarget::Synth { track, param } => {
                    (track as usize) < MAX_TRACKS && (param as usize) < crate::synth::PARAM_COUNT
                }
            };
        if !ok {
            return Err(SendError::InvalidMacro(
                "mando con un destino que no existe",
            ));
        }
    }
    Ok(())
}

fn check_macros(macros: &Macros) -> Result<(), SendError> {
    if macros.iter().all(|v| (0.0..=1.0).contains(v)) {
        Ok(())
    } else {
        Err(SendError::InvalidMacro("el valor va de 0 a 1"))
    }
}

/// Cambios que se aplican juntos, en el mismo inicio de compás. Se prepara
/// en el hilo de control y se envía con [`Controller::apply`].
#[derive(Default)]
pub struct Batch {
    bpm: Option<f64>,
    ramp: Option<TempoRamp>,
    meter: Option<Meter>,
    buses: Option<Buses>,
    groups: Option<Groups>,
    macros: Option<Macros>,
    knobs: Option<crate::knob::Knobs>,
    release_gestures: u8,
    lanes: Option<Box<crate::lane::Lanes>>,
    mod_sets: Option<Box<crate::modulation::ModTable>>,
    viz: Option<[bool; crate::viz::VIZ_SOURCES]>,
    patterns: Vec<(usize, Option<Pattern>)>,
    arrangement: Option<Option<Arrangement>>,
}

impl Batch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_bpm(&mut self, bpm: f64) -> &mut Self {
        self.bpm = Some(bpm);
        self
    }

    /// Rampa de tempo (en vez de un tempo fijo).
    pub fn set_tempo_ramp(&mut self, ramp: TempoRamp) -> &mut Self {
        self.ramp = Some(ramp);
        self
    }

    /// Compás (3/4, 7/8...).
    pub fn set_meter(&mut self, meter: Meter) -> &mut Self {
        self.meter = Some(meter);
        self
    }

    /// Parámetros de los buses de envío (delay y reverb).
    pub fn set_buses(&mut self, buses: Buses) -> &mut Self {
        self.buses = Some(buses);
        self
    }

    /// Grupos y a cuál va cada pista (ver [`crate::group`]).
    pub fn set_groups(&mut self, groups: Groups) -> &mut Self {
        self.groups = Some(groups);
        self
    }

    /// Valor de cada macro (de 0 a 1) desde el compás en que entra el
    /// lote; después se mueven en vivo con [`Controller::set_macro`].
    pub fn set_macros(&mut self, macros: Macros) -> &mut Self {
        self.macros = Some(macros);
        self
    }

    /// Retira las ranuras del gesto de la máscara `mask` (ver
    /// [`crate::knob`]) en el compás en que entra el lote: el que trae el
    /// texto con el número ya escrito.
    pub fn release_gestures(&mut self, mask: u8) -> &mut Self {
        self.release_gestures |= mask;
        self
    }

    /// Mandos MIDI asignados (ver [`crate::knob`]): entran con el lote, y
    /// sus valores se mueven en vivo con [`Controller::move_knob`].
    pub fn set_knobs(&mut self, knobs: crate::knob::Knobs) -> &mut Self {
        self.knobs = Some(knobs);
        self
    }

    /// Lanes de automatización (ver [`crate::lane`]): la tabla entera entra
    /// con el lote, en el mismo compás que los patrones que las siguen.
    pub fn set_lanes(&mut self, lanes: crate::lane::Lanes) -> &mut Self {
        self.lanes = Some(Box::new(lanes));
        self
    }

    /// Mod sets (ver [`crate::modulation`]): la tabla entera entra con el
    /// lote, en el mismo compás que los patrones que apuntan a ellos. Los
    /// golpes que ya suenan siguen con la tabla con la que nacieron.
    pub fn set_mod_sets(&mut self, table: Box<crate::modulation::ModTable>) -> &mut Self {
        self.mod_sets = Some(table);
        self
    }

    /// Qué fuentes (cada pista del motor y, la última, el master) copian
    /// sus muestras para las visualizaciones (ver [`crate::viz`]).
    pub fn set_viz(&mut self, on: [bool; crate::viz::VIZ_SOURCES]) -> &mut Self {
        self.viz = Some(on);
        self
    }

    /// Patrón de la pista `track`; `None` la silencia.
    pub fn set_pattern(&mut self, track: usize, pattern: Option<Pattern>) -> &mut Self {
        self.patterns.push((track, pattern));
        self
    }

    /// Arreglo: secciones y línea de tiempo (ver [`crate::arrangement`]);
    /// con él, los patrones de las pistas son los de sus secciones. `None`
    /// quita el que haya (y mandan los de `set_pattern`).
    pub fn set_arrangement(&mut self, arrangement: Option<Arrangement>) -> &mut Self {
        self.arrangement = Some(arrangement);
        self
    }
}

/// Lo que el hilo de audio devuelve al de control para que lo libere allí.
/// Su contenido no se lee: solo se suelta en el hilo de control. El
/// patrón va sin `Box` por lo mismo que en `Command`: meterlo en una caja
/// reservaría memoria en el callback.
#[allow(dead_code, clippy::large_enum_variant)]
enum Garbage {
    Sample(Arc<Sample>),
    /// Un patrón entero: lleva memoria propia (sus compases).
    Pattern(Pattern),
    /// Un arreglo entero (sus secciones y sus patrones).
    Arrangement(Arrangement),
    /// Una tabla de lanes.
    Lanes(Box<crate::lane::Lanes>),
    /// Una tabla de mod sets que ya no usa nadie.
    ModSets(Box<crate::modulation::ModTable>),
}

/// Lado de control (UI/script). Envía comandos al hilo de audio sin bloquear.
pub struct Controller {
    /// Las muestras de cada fuente para las visualizaciones.
    viz: [crate::viz::VizReader; crate::viz::VIZ_SOURCES],
    /// El master en estéreo (la ventana del espectro estéreo).
    stereo: crate::viz::StereoReader,
    commands: Producer<Command>,
    garbage: Consumer<Garbage>,
    midi: Consumer<MidiNote>,
    playing: Arc<AtomicBool>,
    status: Arc<SharedStatus>,
}

/// Una pista en el hilo de audio: su patrón (con cambios pendientes) y su voz.
struct Track {
    pattern: Option<Pattern>,
    /// Cambio que entra en el siguiente compás (`Some(None)` = silenciar).
    pending: Option<Option<Pattern>>,
    /// Cambio de un lote todavía abierto.
    staged: Option<Option<Pattern>>,
    voice: Option<Voice>,
    /// Voz interrumpida que todavía está haciendo su fundido de salida.
    fading: Option<Voice>,
    /// Volumen actual, que se acerca suavemente al del patrón.
    gain: f32,
    /// Pan actual, que se acerca suavemente al del patrón.
    pan: f32,
    /// Estado de los efectos del patrón actual.
    fx: [FxState; MAX_FX],
    /// Las líneas de retardo de sus ranuras (flanger y chorus).
    lines: Lines,
    /// Subdisparos pendientes del paso actual (retrigger).
    retrig: Option<Retrig>,
    /// Mute y solo en vivo (desde la interfaz).
    live_mute: bool,
    live_solo: bool,
    /// Ganancia de mute/solo que se acerca a 0 o 1 (sin clics).
    audible: f32,
    /// La voz acaba de empezar desde el silencio: el mute/solo entra de
    /// golpe (no hay nada que suavizar).
    fresh: bool,
    /// Nivel de cada envío, que se acerca suavemente al del patrón.
    sends: [f32; BUSES],
    /// Nota MIDI que suena (canal, nota) y el frame de su note off.
    midi_off: Option<(u8, u8, u64)>,
    /// Corte del primer filtro puesto por el último golpe (`~`).
    lock: Option<f32>,
    /// Valor (suavizado) de cada parámetro automatizable de cada efecto
    /// mientras se mueve; `None`: el fijo del efecto.
    mods: [[Option<f32>; MAX_PARAMS]; MAX_FX],
    /// Instrumento: las notas que suenan (una por voz) y las robadas o
    /// cortadas que hacen su fundido.
    notes: [Option<Note>; MAX_VOICES],
    tails: [Option<Note>; MAX_VOICES],
    /// Notas abiertas en la pista (orden de llegada, para robar).
    born: u64,
    /// Notas MIDI de un instrumento que siguen encendidas: su note off
    /// sale al acabar su paso, o antes si se roba o se corta la nota.
    midi_notes: [Option<MidiHeld>; MIDI_HELD],
    /// Granos: la nube del último golpe y los granos que suenan.
    cloud: Cloud,
    /// Sintetizador: sus voces y el patch con el que sigue sonando si el
    /// patrón ya no lo tiene (el del último golpe o nota en vivo).
    synth: Synth,
    synth_patch: Option<Patch>,
}

/// Notas MIDI encendidas a la vez por pista de instrumento (si se llenan,
/// se apaga la más antigua).
const MIDI_HELD: usize = 2 * MAX_VOICES;

/// Una nota MIDI de un instrumento encendida.
#[derive(Clone, Copy)]
struct MidiHeld {
    channel: u8,
    note: u8,
    /// Frame del note off (el final de su paso y sus `_`).
    at: u64,
    /// La nota del motor que la toca (`Note::born`).
    born: u64,
}

/// Disparos pendientes de una pista: el golpe empieza en `start` (el
/// frame del paso más su retraso) y dura `length` frames (los del paso);
/// se divide en `count` partes (retrigger) y ya se han disparado `done`.
/// Un golpe retrasado empieza con `done` = 0.
#[derive(Clone, Copy)]
struct Retrig {
    hit: Trigger,
    count: u8,
    done: u8,
    start: u64,
    length: u64,
}

impl Retrig {
    /// Lo que dura el subdisparo `done` (desde 1): su parte del paso; el
    /// último, además, los pasos que se alarga el golpe (`_`).
    fn gate(&self) -> usize {
        let part = self.length / self.count as u64;
        let hold = if self.done >= self.count {
            self.hit.hold as u64 * self.length
        } else {
            0
        };
        (part + hold) as usize
    }

    /// Frame del siguiente subdisparo: round(done · length / count).
    fn next_frame(&self) -> u64 {
        let count = self.count as u64;
        self.start + (self.done as u64 * self.length * 2 + count) / (2 * count)
    }
}

impl Track {
    fn new(sample_rate: u32) -> Self {
        Track {
            pattern: None,
            pending: None,
            staged: None,
            voice: None,
            fading: None,
            gain: 1.0,
            pan: 0.0,
            fx: [FxState::Off; MAX_FX],
            lines: Lines::new(),
            retrig: None,
            live_mute: false,
            live_solo: false,
            audible: 1.0,
            fresh: false,
            sends: [0.0; BUSES],
            midi_off: None,
            lock: None,
            mods: [[None; MAX_PARAMS]; MAX_FX],
            notes: std::array::from_fn(|_| None),
            tails: std::array::from_fn(|_| None),
            born: 0,
            midi_notes: [None; MIDI_HELD],
            cloud: Cloud::default(),
            synth: Synth::new(sample_rate),
            synth_patch: None,
        }
    }
}

impl Track {
    fn muted(&self) -> bool {
        self.live_mute || self.pattern.as_ref().is_some_and(|p| p.mute)
    }

    fn soloed(&self) -> bool {
        self.live_solo || self.pattern.as_ref().is_some_and(|p| p.solo)
    }

    /// Alguna nota del instrumento o del sintetizador suena (o hace su
    /// fundido).
    fn has_notes(&self) -> bool {
        self.notes.iter().chain(&self.tails).any(Option::is_some) || self.synth.is_active()
    }

    /// El patch con el que suena su sintetizador: el del patrón o, si ya no
    /// lo tiene, el último que tocó.
    fn patch(&self) -> Option<&Patch> {
        self.pattern
            .as_ref()
            .and_then(|p| p.synth.as_ref())
            .or(self.synth_patch.as_ref())
    }

    /// Algo suena en la pista: su voz, su fundido, notas o granos.
    fn sounding(&self) -> bool {
        self.voice.as_ref().is_some_and(Voice::is_active)
            || self.fading.is_some()
            || self.has_notes()
            || self.cloud.is_active()
    }
}

/// Lado de audio. Se mueve al callback de audio (o se usa para renderizar
/// offline). `process` no reserva memoria, no bloquea y no hace E/S.
pub struct Engine {
    /// Las colas de las visualizaciones y qué fuentes copian.
    viz: crate::viz::VizTap,
    /// El master en estéreo, si está encendida su cola.
    stereo: crate::viz::StereoTap,
    commands: Consumer<Command>,
    garbage: Producer<Garbage>,
    playing: Arc<AtomicBool>,
    status: Arc<SharedStatus>,
    sample_rate: u32,
    transport: Transport,
    /// En el heap (se crean en `new_engine`): con los filtros de los
    /// formantes de cada voz ocupan cientos de KB, demasiado para la pila.
    tracks: Box<[Track; MAX_TRACKS]>,
    /// Buffers de mezcla (estéreo entrelazado), de tamaño fijo.
    track_buf: [f32; 2 * CHUNK],
    /// Una voz sola, antes de los efectos de su corte.
    voice_buf: [f32; 2 * CHUNK],
    master: [f32; 2 * CHUNK],
    batch_open: bool,
    staged_bpm: Option<f64>,
    metronome: Metronome,
    /// Voz de preescucha: aparte de las pistas (sin su volumen, efectos ni
    /// mute), y la que hace su fundido al ser sustituida.
    preview: Option<Voice>,
    preview_fading: Option<Voice>,
    /// Buses de envío (delay y reverb), sus parámetros pendientes y lo que
    /// les mandan las pistas en cada trozo.
    rack: Rack,
    /// Cola de las notas MIDI que salen de las pistas.
    midi: Producer<MidiNote>,
    pending_buses: Option<Buses>,
    /// Arreglo que suena (con su posición), el que entra en el siguiente
    /// compás y el de un lote todavía abierto (`Some(None)`: quitarlo).
    playlist: Option<Playlist>,
    pending_arrangement: Option<Option<Arrangement>>,
    staged_arrangement: Option<Option<Arrangement>>,
    staged_buses: Option<Buses>,
    staged_ramp: Option<TempoRamp>,
    staged_meter: Option<Meter>,
    send_buf: [[f32; 2 * CHUNK]; BUSES],
    /// La salida (tras sus efectos, antes del volumen) de cada pista que
    /// otra escucha por sidechain, en el trozo que se está mezclando. En el
    /// heap, como las pistas.
    side_buf: Box<[[f32; 2 * CHUNK]; MAX_TRACKS]>,
    /// Lo que se oye de cada pista (tras volumen, pan, mute y solo) que un
    /// sidechain por audio escucha «después» (`tap = "post"`), en el trozo.
    side_post: Box<[[f32; 2 * CHUNK]; MAX_TRACKS]>,
    /// Las pistas que han dado un golpe del secuenciador al principio del
    /// trozo que se mezcla (para el sidechain por patrón).
    hits: [bool; MAX_TRACKS],
    /// Pista cuya salida (tras sus efectos y antes de su volumen) sustituye
    /// a la del master (ver [`Engine::set_tap`]).
    tap: Option<usize>,
    /// Grupos: los que suenan, los que entran en el siguiente compás y los
    /// de un lote abierto; el estado de cada uno y lo que le llega de sus
    /// pistas en cada trozo (en el heap).
    groups: Groups,
    pending_groups: Option<Groups>,
    staged_groups: Option<Groups>,
    group_state: [GroupState; MAX_GROUPS],
    /// Las líneas de retardo de la cadena de cada grupo.
    group_lines: [Lines; MAX_GROUPS],
    group_buf: Box<[[f32; 2 * CHUNK]; MAX_GROUPS]>,
    /// Valor de cada macro, y los de un lote (pendiente o abierto).
    macros: Macros,
    pending_macros: Option<Macros>,
    staged_macros: Option<Macros>,
    /// Lanes de automatización que suenan (`None`: ninguna) y las que
    /// esperan al compás. Durante la mezcla de un trozo, la que suena sale
    /// de aquí (ver `Engine::mix`).
    lanes: Option<Box<crate::lane::Lanes>>,
    pending_lanes: Option<Box<crate::lane::Lanes>>,
    staged_lanes: Option<Box<crate::lane::Lanes>>,
    /// Los mod sets: la tabla que suena y las anteriores que aún usan las
    /// voces, y la que entra en el siguiente compás.
    mods: crate::modulation::ModTables,
    pending_mods: Option<Box<crate::modulation::ModTable>>,
    staged_mods: Option<Box<crate::modulation::ModTable>>,
    /// Golpes con modulación que han nacido (siembra su azar).
    mod_born: u64,
    /// El cursor de cada stepper de cada set (por set, no por voz).
    mod_cursors: [[crate::modulation::StepperCursor; crate::modulation::MAX_STEPPERS];
        crate::modulation::MAX_MOD_SETS],
    /// Se han publicado lanes (para borrarlas al quitarlas).
    lanes_published: bool,
    /// Mandos MIDI: su tabla y su estado (ver [`crate::knob`]).
    knobs: crate::knob::KnobState,
    /// Pausa del pánico: no nace ninguna voz hasta `Resume`.
    hushed: bool,
    /// Voces a la vez entre todas las pistas (ver [`DEFAULT_VOICE_LIMIT`]).
    voice_limit: usize,
    /// Orden de llegada de las notas y voces de sintetizador entre todas
    /// las pistas (para robar la más antigua).
    stamp: u64,
}

/// Silencio para el sidechain de una pista que calla en este trozo.
static SILENCE: [f32; 2 * CHUNK] = [0.0; 2 * CHUNK];

/// Orden en que se mezclan las pistas en un trozo: cada una después de las
/// que escucha por sidechain (`listens[t][k]`: la pista `t` escucha la
/// `k`), y si no, por su número (sin sidechain, 0, 1, 2...). En un círculo
/// (que el script no deja hacer), la de número más bajo primero.
fn mix_order(listens: &[[bool; MAX_TRACKS]; MAX_TRACKS]) -> [usize; MAX_TRACKS] {
    let mut placed = [false; MAX_TRACKS];
    let mut order = [0; MAX_TRACKS];
    for slot in &mut order {
        let ready = (0..MAX_TRACKS).find(|&t| {
            !placed[t] && (0..MAX_TRACKS).all(|k| k == t || !listens[t][k] || placed[k])
        });
        let next = ready
            .or_else(|| (0..MAX_TRACKS).find(|&t| !placed[t]))
            .unwrap_or(0);
        placed[next] = true;
        *slot = next;
    }
    order
}

/// Lo que los efectos de una pista o un grupo pueden escuchar de las
/// demás en el trozo que se mezcla: la salida de cada una antes de su
/// volumen (`side`, si ha sonado: `live`) y después (`post`, `live_post`),
/// quién ha dado un golpe al principio del trozo (`hits`) y quién se oye
/// (sin mute ni fuera del solo: `audible`).
#[derive(Clone, Copy)]
struct Keys<'a> {
    side: &'a [[f32; 2 * CHUNK]; MAX_TRACKS],
    live: &'a [bool; MAX_TRACKS],
    post: &'a [[f32; 2 * CHUNK]; MAX_TRACKS],
    live_post: &'a [bool; MAX_TRACKS],
    hits: &'a [bool; MAX_TRACKS],
    audible: &'a [bool; MAX_TRACKS],
}

/// Ninguna pista (para los grupos, que no llevan sidechain por patrón).
static NO_TRACKS: [bool; MAX_TRACKS] = [false; MAX_TRACKS];

impl Keys<'_> {
    /// Lo que escucha el efecto `state` en los frames `range` del trozo
    /// (silencio si la otra calló) y si le llega un golpe (solo en el
    /// primer bloque, que es donde cae).
    fn of(
        &self,
        state: &FxState,
        own: usize,
        range: std::ops::Range<usize>,
    ) -> (Option<&[f32]>, bool) {
        let Some(k) = state.sidechain().filter(|&k| k != own && k < MAX_TRACKS) else {
            return (None, false);
        };
        let post = state
            .duck()
            .is_some_and(|d| d.params.tap == crate::duck::DuckTap::Post);
        let (buf, live) = if post {
            (self.post, self.live_post)
        } else {
            (self.side, self.live)
        };
        let key = if live[k] {
            &buf[k][range.clone()]
        } else {
            &SILENCE[range.clone()]
        };
        let hit = range.start == 0 && self.hits[k] && (!post || self.audible[k]);
        (Some(key), hit)
    }
}

/// Los efectos de una pista sobre `buf` (los frames `range` del trozo),
/// cada efecto con sidechain con su trozo de la pista que escucha
/// (silencio si no ha sonado en este trozo) y sus golpes.
#[allow(clippy::too_many_arguments)]
fn run_fx(
    fx: &mut [FxState; MAX_FX],
    lines: &mut Lines,
    buf: &mut [f32],
    own: usize,
    keys: &Keys,
    range: std::ops::Range<usize>,
    at: &LfoAt,
) {
    for (slot, state) in fx.iter_mut().enumerate() {
        match state {
            FxState::Off => {}
            // Los de modulación: su reloj y, el flanger y el chorus, su línea.
            FxState::Delay(_) | FxState::Phaser(_) => {
                state.tick(at);
                state.process_side(buf, None, false, lines.slot(slot));
            }
            _ => {
                let (key, hit) = keys.of(state, own, range.clone());
                state.process_side(buf, key, hit, &mut []);
            }
        }
    }
}

/// Dónde está la canción `frames` frames después del principio del trozo
/// de `clock` (para los LFO de los efectos).
fn lfo_at(clock: &Clock, frames: usize) -> LfoAt {
    LfoAt {
        steps: clock.steps + frames as f64 / clock.frames_per_step,
        seconds: clock.seconds + frames as f64 / clock.sample_rate as f64,
        frames_per_step: clock.frames_per_step,
    }
}

/// A los efectos de la cadena les queda cola (ver [`FxState::ringing`]).
fn fx_ringing(fx: &[FxState; MAX_FX]) -> bool {
    fx.iter().any(FxState::ringing)
}

/// Los efectos de una cadena sin memoria, con sus líneas (un NaN o un
/// infinito no se queda en ellas).
fn reset_chain(fx: &mut [FxState; MAX_FX], lines: &mut Lines) {
    for (slot, state) in fx.iter_mut().enumerate() {
        state.reset_line(lines.slot(slot));
    }
}

/// Los efectos de una pista que no suena en este trozo (`frames`): el
/// sidechain sigue su envolvente; los demás se vacían.
fn rest_fx(fx: &mut [FxState; MAX_FX], lines: &mut Lines, frames: usize, own: usize, keys: &Keys) {
    for (slot, state) in fx.iter_mut().enumerate() {
        let (key, hit) = keys.of(state, own, 0..2 * frames);
        state.rest(frames, key, hit, lines.slot(slot));
    }
}

/// Crea el par controlador/motor. `sample_rate` es la frecuencia a la que
/// renderiza el motor (la de los samples cargados para él).
pub fn new_engine(sample_rate: u32) -> (Controller, Engine) {
    // La tabla de la interpolación se calcula aquí, no en el hilo de audio.
    crate::interp::prepare();
    let (cmd_tx, cmd_rx) = RingBuffer::new(COMMAND_CAPACITY);
    let (garbage_tx, garbage_rx) = RingBuffer::new(GARBAGE_CAPACITY);
    let (midi_tx, midi_rx) = RingBuffer::new(MIDI_CAPACITY);
    let (viz_tap, viz_readers) = crate::viz::VizTap::new();
    let (stereo_tap, stereo_reader) = crate::viz::stereo_ring(crate::viz::STEREO_FRAMES);
    let playing = Arc::new(AtomicBool::new(false));
    let status = Arc::new(SharedStatus::new(
        crate::sequencer::DEFAULT_BPM,
        sample_rate,
    ));
    (
        Controller {
            viz: viz_readers,
            stereo: stereo_reader,
            commands: cmd_tx,
            garbage: garbage_rx,
            midi: midi_rx,
            playing: playing.clone(),
            status: status.clone(),
        },
        Engine {
            viz: viz_tap,
            stereo: stereo_tap,
            commands: cmd_rx,
            garbage: garbage_tx,
            playing,
            status,
            sample_rate,
            transport: Transport::new(),
            tracks: (0..MAX_TRACKS)
                .map(|_| Track::new(sample_rate))
                .collect::<Vec<_>>()
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!("son MAX_TRACKS pistas")),
            track_buf: [0.0; 2 * CHUNK],
            voice_buf: [0.0; 2 * CHUNK],
            master: [0.0; 2 * CHUNK],
            batch_open: false,
            staged_bpm: None,
            metronome: Metronome::default(),
            preview: None,
            preview_fading: None,
            rack: Rack::new(sample_rate),
            midi: midi_tx,
            pending_buses: None,
            playlist: None,
            pending_arrangement: None,
            staged_arrangement: None,
            staged_buses: None,
            staged_ramp: None,
            staged_meter: None,
            send_buf: [[0.0; 2 * CHUNK]; BUSES],
            tap: None,
            side_buf: vec![[0.0; 2 * CHUNK]; MAX_TRACKS]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!("son MAX_TRACKS pistas")),
            side_post: vec![[0.0; 2 * CHUNK]; MAX_TRACKS]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!("son MAX_TRACKS pistas")),
            hits: [false; MAX_TRACKS],
            groups: Groups::default(),
            pending_groups: None,
            staged_groups: None,
            group_state: [GroupState::default(); MAX_GROUPS],
            group_lines: std::array::from_fn(|_| Lines::new()),
            group_buf: vec![[0.0; 2 * CHUNK]; MAX_GROUPS]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!("son MAX_GROUPS grupos")),
            macros: [0.0; MAX_MACROS],
            pending_macros: None,
            staged_macros: None,
            lanes: None,
            pending_lanes: None,
            staged_lanes: None,
            mods: crate::modulation::ModTables::default(),
            pending_mods: None,
            staged_mods: None,
            mod_born: 0,
            mod_cursors: Default::default(),
            lanes_published: false,
            knobs: crate::knob::KnobState::default(),
            hushed: false,
            voice_limit: DEFAULT_VOICE_LIMIT,
            stamp: 0,
        },
    )
}

impl Controller {
    /// Reproduce el sample entero desde el principio (en la pista 0).
    pub fn play(&mut self, sample: Arc<Sample>) -> Result<(), SendError> {
        let frames = sample.frames();
        self.play_range(sample, 0..frames)
    }

    /// Reproduce el corte número `index` (empezando en 0) en la pista 0.
    pub fn play_slice(
        &mut self,
        sample: &Arc<Sample>,
        slices: &Slices,
        index: usize,
    ) -> Result<(), SendError> {
        self.play_slice_on(0, sample, slices, index)
    }

    /// Reproduce el corte `index` en la pista `track`, ya (sin esperar al
    /// compás): para tocar en vivo. Suena con el volumen y los efectos de la
    /// pista y corta su voz, como un paso del secuenciador.
    pub fn play_slice_on(
        &mut self,
        track: usize,
        sample: &Arc<Sample>,
        slices: &Slices,
        index: usize,
    ) -> Result<(), SendError> {
        self.play_slice_shaped(track, sample, slices, index, SliceShape::DEFAULT)
    }

    /// Como [`Controller::play_slice_on`], con la forma del corte (la de
    /// su pista: `Pattern::with_shapes`).
    pub fn play_slice_shaped(
        &mut self,
        track: usize,
        sample: &Arc<Sample>,
        slices: &Slices,
        index: usize,
        shape: SliceShape,
    ) -> Result<(), SendError> {
        self.play_slice_with_gain(track, sample, slices, index, shape, 1.0)
    }

    /// Como [`Controller::play_slice_shaped`], con un volumen para el golpe
    /// (de 0 a `MAX_GAIN`; la velocidad de una nota MIDI).
    pub fn play_slice_with_gain(
        &mut self,
        track: usize,
        sample: &Arc<Sample>,
        slices: &Slices,
        index: usize,
        shape: SliceShape,
        gain: f32,
    ) -> Result<(), SendError> {
        if !(0.0..=crate::sequencer::MAX_GAIN).contains(&gain) {
            return Err(SendError::InvalidStep {
                step: index,
                reason: "ganancia fuera de rango (0 a 4)",
            });
        }
        let range = slices.get(index).ok_or(SendError::NoSuchSlice {
            index,
            count: slices.len(),
        })?;
        shape.validate().map_err(|reason| SendError::InvalidStep {
            step: index,
            reason,
        })?;
        self.play_range_shaped(
            track,
            sample.clone(),
            shape.range(range),
            shape,
            gain,
            Some(index),
        )
    }

    /// Toca ya una nota de un instrumento en la pista `track` (un pad o una
    /// nota MIDI de entrada): `semitones` sobre la raíz, con su volumen. Sin
    /// cortar las que suenan (como las del secuenciador); suena hasta
    /// [`Controller::note_off`] con la misma `key`, que dispara su release.
    #[allow(clippy::too_many_arguments)]
    pub fn note_on(
        &mut self,
        track: usize,
        sample: &Arc<Sample>,
        range: Range<usize>,
        instrument: crate::instrument::Instrument,
        semitones: f32,
        gain: f32,
        key: u8,
    ) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        let invalid = |reason| SendError::InvalidStep { step: 0, reason };
        if !(0.0..=crate::sequencer::MAX_GAIN).contains(&gain) {
            return Err(invalid("ganancia fuera de rango (0 a 4)"));
        }
        if !(-crate::sequencer::MAX_SEMITONES..=crate::sequencer::MAX_SEMITONES)
            .contains(&semitones)
        {
            return Err(invalid("nota fuera de rango (-36 a 36 semitonos)"));
        }
        instrument
            .validate(sample.frames())
            .map_err(SendError::InvalidInstrument)?;
        let end = range.end.min(sample.frames());
        let start = range.start.min(end);
        let cmd = Command::NoteOn {
            track,
            sample: sample.clone(),
            instrument,
            start,
            end,
            rate: 2f64.powf(semitones as f64 / 12.0),
            gain,
            key,
        };
        self.send(cmd, Some(start < end))
    }

    /// Toca ya una nota de un sintetizador en la pista `track` (un pad o
    /// una nota MIDI de entrada): `semitones` sobre la raíz de `patch`, con
    /// su volumen, hasta [`Controller::note_off`] con la misma `key`.
    pub fn synth_note_on(
        &mut self,
        track: usize,
        patch: Patch,
        semitones: f32,
        gain: f32,
        key: u8,
    ) -> Result<(), SendError> {
        self.send_synth_on(track, patch, semitones, gain, key, None)
    }

    /// Como [`Controller::synth_note_on`], con la expresión con la que
    /// empieza la nota (los ejes de [`synth::AXES`]; en MPE, lo que el
    /// canal de la nota ya traía: el bend antes de pulsar, por ejemplo).
    pub fn synth_note_on_expr(
        &mut self,
        track: usize,
        patch: Patch,
        semitones: f32,
        gain: f32,
        key: u8,
        expr: [f32; synth::AXES],
    ) -> Result<(), SendError> {
        self.send_synth_on(track, patch, semitones, gain, key, Some(expr))
    }

    fn send_synth_on(
        &mut self,
        track: usize,
        patch: Patch,
        semitones: f32,
        gain: f32,
        key: u8,
        expr: Option<[f32; synth::AXES]>,
    ) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        let invalid = |reason| SendError::InvalidStep { step: 0, reason };
        if !(0.0..=crate::sequencer::MAX_GAIN).contains(&gain) {
            return Err(invalid("ganancia fuera de rango (0 a 4)"));
        }
        if !(-crate::sequencer::MAX_SEMITONES..=crate::sequencer::MAX_SEMITONES)
            .contains(&semitones)
        {
            return Err(invalid("nota fuera de rango (-36 a 36 semitonos)"));
        }
        patch.validate().map_err(SendError::InvalidSynth)?;
        for (axis, &value) in expr.iter().flatten().enumerate() {
            valid_axis(axis, value)?;
        }
        let cmd = Command::SynthOn {
            track,
            patch,
            semitones,
            gain,
            key,
            expr,
        };
        self.send(cmd, Some(true))
    }

    /// Expresión por nota: el eje `axis` ([`synth::BEND`] en semitonos,
    /// [`synth::PRESSURE`] y [`synth::SLIDE`] de 0 a 1) de la nota en vivo
    /// de la tecla `key` va a `value`, suavizado. Mueve lo que el patch de
    /// la pista asigna a ese eje ([`synth::Patch::expr`]); sin la nota
    /// sonando, nada. Inmediato.
    pub fn note_mod(
        &mut self,
        track: usize,
        key: u8,
        axis: usize,
        value: f32,
    ) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        valid_axis(axis, value)?;
        let cmd = Command::NoteMod {
            track,
            key,
            axis: axis as u8,
            value,
        };
        self.send(cmd, None)
    }

    /// Toca ya una nube de granos en la pista `track` (un pad o una nota
    /// MIDI de entrada): los granos nacen del rango `range` del sample, con
    /// los parámetros de la nube de la pista (`:grains()`, `:freeze()`) y
    /// `semitones` más de pitch, hasta [`Controller::grain_off`] con la
    /// misma `key`. Una nube por pista: la última tecla manda. Si el patrón
    /// de la pista no tiene granos (todavía), toca el rango tal cual.
    pub fn grain_on(
        &mut self,
        track: usize,
        sample: &Arc<Sample>,
        range: Range<usize>,
        semitones: f32,
        gain: f32,
        key: u8,
    ) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        let invalid = |reason| SendError::InvalidStep { step: 0, reason };
        if !(0.0..=crate::sequencer::MAX_GAIN).contains(&gain) {
            return Err(invalid("ganancia fuera de rango (0 a 4)"));
        }
        if !(-crate::sequencer::MAX_SEMITONES..=crate::sequencer::MAX_SEMITONES)
            .contains(&semitones)
        {
            return Err(invalid("pitch fuera de rango (-36 a 36 semitonos)"));
        }
        let end = range.end.min(sample.frames());
        let start = range.start.min(end);
        let cmd = Command::GrainOn {
            track,
            sample: sample.clone(),
            start,
            end,
            rate: 2f64.powf(semitones as f64 / 12.0),
            gain,
            key,
        };
        self.send(cmd, Some(start < end))
    }

    /// Suelta la nube en vivo de la tecla `key` en la pista `track`: no
    /// nacen más granos y los que suenan acaban su ventana. Una tecla sin
    /// nube no hace nada.
    pub fn grain_off(&mut self, track: usize, key: u8) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        self.send(Command::GrainOff { track, key }, None)
    }

    /// Suelta la nota en vivo de la tecla `key` en la pista `track`: empieza
    /// su release. Una tecla sin nota no hace nada.
    pub fn note_off(&mut self, track: usize, key: u8) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        self.send(Command::NoteOff { track, key }, None)
    }

    /// Reproduce los frames `range` del sample (se recorta a su longitud) en
    /// la pista 0.
    pub fn play_range(
        &mut self,
        sample: Arc<Sample>,
        range: Range<usize>,
    ) -> Result<(), SendError> {
        self.play_range_on(0, sample, range)
    }

    /// Reproduce los frames `range` del sample en la pista `track`, ya.
    pub fn play_range_on(
        &mut self,
        track: usize,
        sample: Arc<Sample>,
        range: Range<usize>,
    ) -> Result<(), SendError> {
        self.play_range_shaped(track, sample, range, SliceShape::DEFAULT, 1.0, None)
    }

    fn play_range_shaped(
        &mut self,
        track: usize,
        sample: Arc<Sample>,
        range: Range<usize>,
        shape: SliceShape,
        gain: f32,
        slice: Option<usize>,
    ) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        let end = range.end.min(sample.frames());
        let start = range.start.min(end);
        let playback = Playback {
            shape,
            gain,
            ..Playback::NORMAL
        };
        let cmd = Command::Play {
            track,
            sample,
            start,
            end,
            playback,
            slice,
        };
        self.send(cmd, Some(start < end))
    }

    /// Cambia el patrón de la pista 0. Entra al empezar el siguiente compás
    /// (o al arrancar).
    pub fn set_pattern(&mut self, pattern: Pattern) -> Result<(), SendError> {
        self.set_track_pattern(0, Some(pattern))
    }

    /// Cambia el patrón de una pista (`None` la silencia). Entra al empezar
    /// el siguiente compás (o al arrancar).
    pub fn set_track_pattern(
        &mut self,
        track: usize,
        pattern: Option<Pattern>,
    ) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        self.send(Command::SetPattern { track, pattern }, None)
    }

    /// Cambia el tempo. Entra al empezar el siguiente compás (o al arrancar).
    pub fn set_bpm(&mut self, bpm: f64) -> Result<(), SendError> {
        if !valid_bpm(bpm) {
            return Err(SendError::InvalidBpm(bpm));
        }
        self.send(Command::SetBpm(bpm), None)
    }

    /// Envía un lote de cambios que entran juntos en el mismo compás. Se
    /// valida entero y se comprueba que cabe en la cola antes de enviar nada:
    /// o entra todo o no entra nada.
    pub fn apply(&mut self, batch: Batch) -> Result<(), SendError> {
        if let Some(bpm) = batch.bpm
            && !valid_bpm(bpm)
        {
            return Err(SendError::InvalidBpm(bpm));
        }
        if let Some(&(track, _)) = batch.patterns.iter().find(|(t, _)| *t >= MAX_TRACKS) {
            return Err(SendError::NoSuchTrack(track));
        }
        if let Some(buses) = &batch.buses {
            buses.validate().map_err(SendError::InvalidBus)?;
        }
        if let Some(groups) = &batch.groups {
            groups.validate().map_err(SendError::InvalidGroup)?;
        }
        if let Some(knobs) = &batch.knobs {
            check_knobs(knobs)?;
        }
        if let Some(macros) = &batch.macros {
            check_macros(macros)?;
        }
        if let Some(Some(arrangement)) = &batch.arrangement {
            arrangement.validate()?;
        }
        if let Some(ramp) = &batch.ramp
            && !(valid_bpm(ramp.from) && valid_bpm(ramp.to))
        {
            return Err(SendError::InvalidBpm(ramp.from.max(ramp.to)));
        }
        self.collect_garbage();
        let needed = 2
            + batch.patterns.len()
            + usize::from(batch.bpm.is_some())
            + usize::from(batch.ramp.is_some())
            + usize::from(batch.meter.is_some())
            + usize::from(batch.buses.is_some())
            + usize::from(batch.groups.is_some())
            + usize::from(batch.macros.is_some())
            + usize::from(batch.knobs.is_some())
            + usize::from(batch.release_gestures != 0)
            + usize::from(batch.lanes.is_some())
            + usize::from(batch.mod_sets.is_some())
            + usize::from(batch.viz.is_some())
            + usize::from(batch.arrangement.is_some());
        if self.commands.slots() < needed {
            return Err(SendError::QueueFull);
        }
        let mut push = |cmd| {
            // No falla: se ha comprobado el espacio y solo este hilo escribe.
            let _ = self.commands.push(cmd);
        };
        push(Command::BeginBatch);
        if let Some(bpm) = batch.bpm {
            push(Command::SetBpm(bpm));
        }
        if let Some(ramp) = batch.ramp {
            push(Command::SetTempoRamp(ramp));
        }
        if let Some(meter) = batch.meter {
            push(Command::SetMeter(meter));
        }
        if let Some(buses) = batch.buses {
            push(Command::SetBuses(buses));
        }
        if let Some(groups) = batch.groups {
            push(Command::SetGroups(groups));
        }
        if let Some(macros) = batch.macros {
            push(Command::SetMacros(macros));
        }
        if let Some(knobs) = batch.knobs {
            push(Command::SetKnobs(knobs));
        }
        if batch.release_gestures != 0 {
            push(Command::ReleaseGesture(batch.release_gestures));
        }
        if let Some(lanes) = batch.lanes {
            push(Command::SetLanes(lanes));
        }
        if let Some(table) = batch.mod_sets {
            push(Command::SetModSets(table));
        }
        if let Some(viz) = batch.viz {
            push(Command::SetViz(viz));
        }
        if let Some(arrangement) = batch.arrangement {
            push(Command::SetArrangement(arrangement));
        }
        for (track, pattern) in batch.patterns {
            push(Command::SetPattern { track, pattern });
        }
        push(Command::CommitBatch);
        Ok(())
    }

    /// Cambia los parámetros de los buses de envío. Entran al empezar el
    /// siguiente compás (o al arrancar).
    pub fn set_buses(&mut self, buses: Buses) -> Result<(), SendError> {
        buses.validate().map_err(SendError::InvalidBus)?;
        self.send(Command::SetBuses(buses), None)
    }

    /// Mueve la macro `index` a `value` (de 0 a 1) ya, sin esperar al
    /// compás: los parámetros que la siguen van hacia su valor nuevo con su
    /// suavizado de siempre (~5 ms).
    pub fn set_macro(&mut self, index: usize, value: f32) -> Result<(), SendError> {
        if index >= MAX_MACROS {
            return Err(SendError::InvalidMacro("no existe (hay 8)"));
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(SendError::InvalidMacro("el valor va de 0 a 1"));
        }
        self.send(Command::SetMacro { index, value }, None)
    }

    /// Mueve el mando `index` a `value` (de 0 a 1) ya: su parámetro lo
    /// sigue suavizado (ver [`crate::knob`]).
    pub fn move_knob(&mut self, index: usize, value: f32) -> Result<(), SendError> {
        if index >= crate::knob::MAX_KNOBS {
            return Err(SendError::InvalidMacro("ese mando no existe (hay 16)"));
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(SendError::InvalidMacro("el valor va de 0 a 1"));
        }
        self.send(Command::MoveKnob { index, value }, None)
    }

    /// Una ranura del gesto de ajustar un número con el ratón (ver
    /// [`crate::knob`]): `map` es su destino, ya (no al compás), y `value`
    /// (de 0 a 1) dónde está en su rango; el parámetro lo sigue suavizado.
    /// `None` la quita ya, con un fundido (cancelado, o la carga falló).
    pub fn gesture(
        &mut self,
        slot: usize,
        map: Option<crate::knob::KnobMap>,
        value: f32,
    ) -> Result<(), SendError> {
        if slot >= crate::knob::GESTURES {
            return Err(SendError::InvalidMacro("esa ranura del gesto no existe"));
        }
        if let Some(map) = map {
            let mut table = [None; crate::knob::MAX_KNOBS];
            table[0] = Some(map);
            check_knobs(&table)?;
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(SendError::InvalidMacro("el valor va de 0 a 1"));
        }
        self.send(Command::Gesture { slot, map, value }, None)
    }

    /// La tabla de lanes ya, sin esperar al compás. Es para ajustar los
    /// valores de sus puntos mientras suena: quien llama se asegura de que
    /// solo cambian valores (las mismas lanes, con los mismos puntos, modos
    /// y longitudes); el parámetro que la sigue la alcanza con su suavizado
    /// (~5 ms). La carga que trae el texto la vuelve a mandar al compás.
    pub fn set_lanes_now(&mut self, lanes: Box<crate::lane::Lanes>) -> Result<(), SendError> {
        self.collect_garbage();
        self.send(Command::SetLanesNow(lanes), None)
    }

    /// El patrón de la pista `track` ya, sin esperar al compás: el golpe
    /// siguiente lo lee. Es para ajustar valores que cada golpe lee al nacer
    /// (pitch, forma del corte, valores por paso) mientras suena: quien
    /// llama se asegura de que es el mismo patrón con otros valores (los
    /// mismos pasos, cortes, longitud y efectos). Los efectos conservan su
    /// estado y un retrigger a medias sigue.
    pub fn set_pattern_now(&mut self, track: usize, pattern: Pattern) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        self.collect_garbage();
        self.send(Command::SetPatternNow { track, pattern }, None)
    }

    /// Con un arreglo: salta a la entrada `entry` de la línea de tiempo al
    /// empezar el compás siguiente (y sigue desde ahí).
    pub fn jump_to(&mut self, entry: usize) -> Result<(), SendError> {
        self.send(Command::JumpTo(entry), None)
    }

    /// Con un arreglo: repite la entrada que suena (`true`) o vuelve a
    /// seguir la línea de tiempo (`false`).
    pub fn loop_section(&mut self, on: bool) -> Result<(), SendError> {
        self.send(Command::LoopSection(on), None)
    }

    /// Rampa de tempo: entra al empezar el siguiente compás.
    pub fn set_tempo_ramp(&mut self, ramp: TempoRamp) -> Result<(), SendError> {
        if !(valid_bpm(ramp.from) && valid_bpm(ramp.to)) {
            return Err(SendError::InvalidBpm(ramp.from.max(ramp.to)));
        }
        self.send(Command::SetTempoRamp(ramp), None)
    }

    /// Compás: entra al empezar el siguiente compás.
    pub fn set_meter(&mut self, meter: Meter) -> Result<(), SendError> {
        self.send(Command::SetMeter(meter), None)
    }

    /// Arranca el secuenciador en el paso 0, aplicando lo pendiente.
    pub fn start(&mut self) -> Result<(), SendError> {
        self.send(Command::Start, Some(true))
    }

    /// Arranca el secuenciador en el compás `bar` de la canción (contando
    /// desde 0), aplicando lo pendiente, como si hubiera llegado hasta él:
    /// las vueltas de los patrones (`every`, ciclos de compases), las
    /// rampas y los LFO siguen por donde irían. Con línea de tiempo, en la
    /// entrada y el compás donde cae `bar` (da la vuelta al acabar).
    pub fn start_at(&mut self, bar: u64) -> Result<(), SendError> {
        if bar > MAX_START_BAR {
            return Err(SendError::InvalidStartBar(bar));
        }
        self.send(Command::StartAt(bar), Some(true))
    }

    /// Silencia (o vuelve a dejar sonar) una pista ya, sin esperar al
    /// compás. Se suma al `:mute()` del script.
    pub fn set_mute(&mut self, track: usize, on: bool) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        self.send(Command::SetMute { track, on }, None)
    }

    /// Pone (o quita) una pista en solo ya: si alguna lo está, solo suenan
    /// esas. Se suma al `:solo()` del script.
    pub fn set_solo(&mut self, track: usize, on: bool) -> Result<(), SendError> {
        if track >= MAX_TRACKS {
            return Err(SendError::NoSuchTrack(track));
        }
        self.send(Command::SetSolo { track, on }, None)
    }

    /// Preescucha el corte `index` en una voz aparte: no corta ni pasa por
    /// ninguna pista (ni su volumen, ni sus efectos, ni su mute), y suena
    /// también con el secuenciador parado. Inmediato.
    pub fn preview_slice(
        &mut self,
        sample: &Arc<Sample>,
        slices: &Slices,
        index: usize,
    ) -> Result<(), SendError> {
        let range = slices.get(index).ok_or(SendError::NoSuchSlice {
            index,
            count: slices.len(),
        })?;
        let end = range.end.min(sample.frames());
        let start = range.start.min(end);
        let cmd = Command::Preview {
            sample: sample.clone(),
            start,
            end,
        };
        self.send(cmd, Some(start < end))
    }

    /// Corta la preescucha (con fundido).
    pub fn stop_preview(&mut self) -> Result<(), SendError> {
        self.send(Command::StopPreview, None)
    }

    /// Pánico (inmediato, sin esperar al compás): corta con el fundido
    /// mínimo todas las voces que suenan (cortes, pads, notas de
    /// instrumento, sintetizadores, granos, preescucha y las colas de los
    /// efectos de corte) y apaga sus notas MIDI. El secuenciador y el
    /// compás siguen; los envíos (delay, reverb) acaban su cola. Con
    /// `hold` (pausa), no nace ninguna voz nueva hasta [`Controller::resume`];
    /// sin él, lo siguiente entra como siempre (y una pausa puesta sigue).
    pub fn panic(&mut self, hold: bool) -> Result<(), SendError> {
        self.send(Command::Panic { hold }, None)
    }

    /// Termina la pausa de un pánico: vuelven a nacer voces.
    pub fn resume(&mut self) -> Result<(), SendError> {
        self.send(Command::Resume, None)
    }

    /// Voces a la vez entre todas las pistas (de 1 a [`MAX_VOICE_LIMIT`]);
    /// al llegar, una nota nueva roba la más antigua. Inmediato.
    pub fn set_voice_limit(&mut self, voices: usize) -> Result<(), SendError> {
        if !(1..=MAX_VOICE_LIMIT).contains(&voices) {
            return Err(SendError::InvalidVoiceLimit(voices));
        }
        self.send(Command::SetVoiceLimit(voices), None)
    }

    /// Enciende o apaga el metrónomo: un clic en cada pulso, con acento en
    /// el primero del compás. Inmediato.
    pub fn set_metronome(&mut self, on: bool) -> Result<(), SendError> {
        self.send(Command::SetMetronome(on), None)
    }

    /// Para el secuenciador y las voces que suenan (con fundido).
    pub fn stop(&mut self) -> Result<(), SendError> {
        self.send(Command::Stop, Some(false))
    }

    /// Las muestras (mono) que la fuente `source` ha copiado desde la
    /// última vez, al final de `out` (ver [`crate::viz`]).
    pub fn viz_samples(&mut self, source: usize, out: &mut Vec<f32>) {
        if let Some(reader) = self.viz.get_mut(source) {
            reader.drain_into(out);
        }
    }

    /// Enciende o apaga la cola estéreo del master (al momento, sin
    /// esperar al compás; no cambia el audio). Apagada, el motor no
    /// escribe nada en ella. Ver [`crate::viz::StereoReader`].
    pub fn set_stereo_viz(&mut self, on: bool) {
        self.stereo.set_on(on);
    }

    /// Si la cola estéreo del master está encendida.
    pub fn stereo_viz_on(&self) -> bool {
        self.stereo.is_on()
    }

    /// Los frames del master estéreo copiados desde la última vez, L y R
    /// por separado (al final de cada uno).
    pub fn stereo_samples(&mut self, left: &mut Vec<f32>, right: &mut Vec<f32>) {
        self.stereo.drain_into(left, right);
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    /// Estado del motor para la interfaz (tempo, compás, paso, picos...).
    /// Los picos de las pistas se ponen a cero al leerlos.
    pub fn status(&self) -> Status {
        self.status.snapshot()
    }

    /// Dónde va la canción, en pasos con decimales desde que arrancó (la
    /// semicorchea global y la fracción del paso), al acabar el último
    /// bloque de audio; `None` con el secuenciador parado. Para cuantizar
    /// lo que se toca en vivo (grabar). No vacía los picos de `status`.
    pub fn position(&self) -> Option<f64> {
        self.status.position()
    }

    /// Con un arreglo, dónde va la canción en la línea de tiempo (sin
    /// vaciar nada de `status`).
    pub fn section(&self) -> Option<crate::SectionStatus> {
        self.status.section()
    }

    /// Las notas MIDI que han salido de las pistas desde la última vez (en
    /// orden, con su frame), para mandarlas a un puerto.
    pub fn midi_events(&mut self) -> impl Iterator<Item = MidiNote> + '_ {
        std::iter::from_fn(|| self.midi.pop().ok())
    }

    /// Libera aquí (fuera del hilo de audio) los samples que el motor ya no usa.
    pub fn collect_garbage(&mut self) {
        while self.garbage.pop().is_ok() {}
    }

    fn send(&mut self, cmd: Command, playing: Option<bool>) -> Result<(), SendError> {
        self.collect_garbage();
        self.commands.push(cmd).map_err(|_| SendError::QueueFull)?;
        // Estado previsto hasta que el motor procese el comando y lo actualice.
        if let Some(playing) = playing {
            self.playing.store(playing, Ordering::Relaxed);
        }
        Ok(())
    }
}

impl Engine {
    /// El estado de los mandos y el gesto (para los tests).
    #[cfg(test)]
    pub(crate) fn knobs_for_test(&self) -> &crate::knob::KnobState {
        &self.knobs
    }

    /// Cambia la frecuencia del motor (en el hilo de control, antes de
    /// arrancar la salida): los buffers de los buses se vuelven a reservar.
    pub(crate) fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate;
        self.status.set_sample_rate(sample_rate);
        let params = self.rack.params;
        self.rack = Rack::new(sample_rate);
        self.rack.params = params;
    }

    /// La frecuencia del motor.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Frames que tarda en oírse el final del bloque que se acaba de
    /// calcular (la latencia de la salida más el bloque): para que la
    /// interfaz siga lo que se oye ([`crate::Status::heard`]). Solo un
    /// atómico: se puede llamar desde el callback de audio.
    pub fn set_output_delay(&self, frames: u64) {
        self.status.set_output_delay(frames);
    }

    /// Para render offline (congelar una pista): la salida pasa a ser la de
    /// la pista `track` del motor tras sus efectos y antes de su volumen,
    /// pan, envíos y mute (lo que oye un sidechain), sin limitador; las
    /// demás pistas siguen sonando dentro (para los sidechains) pero no
    /// salen. `None` vuelve al master. No es para el motor en vivo.
    pub fn set_tap(&mut self, track: Option<usize>) {
        self.tap = track;
    }

    /// Rellena `out` (entrelazado, `channels` canales) con el siguiente bloque.
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        while let Ok(cmd) = self.commands.pop() {
            self.handle(cmd);
        }

        let frames = out.len() / channels;
        let mut offset = 0;
        while offset < frames {
            let mut n = (frames - offset).min(CHUNK);
            if self.transport.running {
                let now = self.transport.frame;
                let next = self.transport.next_step_frame(self.sample_rate);
                if next <= now {
                    self.step();
                    continue;
                }
                if let Some(t) = (0..MAX_TRACKS)
                    .find(|&t| self.tracks[t].retrig.is_some_and(|r| r.next_frame() <= now))
                {
                    self.fire_retrig(t);
                    continue;
                }
                // Partir el bloque en el siguiente paso o subdisparo: disparo
                // exacto al frame.
                let next_retrig = self
                    .tracks
                    .iter()
                    .filter_map(|t| t.retrig.map(|r| r.next_frame()))
                    .min()
                    .unwrap_or(u64::MAX);
                n = n.min((next.min(next_retrig) - now) as usize);
            }
            self.mix(n);
            self.hits = [false; MAX_TRACKS];
            self.midi_due(self.transport.frame + n as u64);
            write_out(
                &self.master[..2 * n],
                &mut out[offset * channels..(offset + n) * channels],
                channels,
            );
            offset += n;
            if self.transport.running {
                self.transport.frame += n as u64;
            }
        }

        // Las voces terminadas se quedan en su pista hasta que otro comando o
        // paso las reemplace.
        let playing = self.transport.running
            || self.tracks.iter().any(|t| {
                t.voice.as_ref().is_some_and(Voice::is_active)
                    || t.fading.is_some()
                    || t.has_notes()
                    || t.cloud.is_active()
            })
            || self.preview.as_ref().is_some_and(Voice::is_active)
            || self.preview_fading.is_some();
        self.playing.store(playing, Ordering::Relaxed);
        self.status
            .set_transport(self.transport.running, self.transport.bpm());
        self.status.set_position(
            self.transport
                .running
                .then(|| self.transport.position_steps(self.sample_rate)),
        );
    }

    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Play { sample, .. }
            | Command::NoteOn { sample, .. }
            | Command::GrainOn { sample, .. }
            | Command::Preview { sample, .. }
                if self.hushed =>
            {
                self.discard(sample);
            }
            Command::SynthOn { .. } if self.hushed => {}
            Command::Panic { hold } => {
                self.panic();
                // Uno puntual en plena pausa no la quita.
                if hold {
                    self.hushed = true;
                    self.status.set_hushed(true);
                }
            }
            Command::Resume => {
                self.hushed = false;
                self.status.set_hushed(false);
            }
            Command::SetVoiceLimit(voices) => {
                self.voice_limit = voices;
                // Lo que ya sobra se roba ya.
                while self.counted_voices() > self.voice_limit {
                    self.steal_oldest();
                }
            }
            Command::Play {
                track,
                sample,
                start,
                end,
                playback,
                slice,
            } => {
                self.status.set_hit(track, start);
                let origin = self.song_position().0;
                // Un pad de un corte precalculado (`warp`, `smear`) de la
                // pista: su buffer (sin reservas: un `Arc` más).
                let rendered = self.tracks[track]
                    .pattern
                    .as_ref()
                    .filter(|p| Arc::ptr_eq(&p.sample, &sample))
                    .and_then(|p| slice.and_then(|i| p.slice_rendered(i)))
                    .cloned();
                let (sample, start, end) = match rendered {
                    Some(rendered) => {
                        // El original vuelve por la cola de basura.
                        self.discard(sample);
                        let range = playback.shape.range(0..rendered.frames());
                        (rendered, range.start, range.end)
                    }
                    None => (sample, start, end),
                };
                // Un pad del sample de la pista: con los efectos de su corte.
                let fx = self.tracks[track]
                    .pattern
                    .as_ref()
                    .filter(|p| Arc::ptr_eq(&p.sample, &sample) && p.instrument.is_none())
                    .and_then(|p| slice.and_then(|i| p.slice_fx(i)))
                    .map(|chain| VoiceFx::new(chain, self.sample_rate, origin));
                let dur = self.dur_frames(&playback.shape);
                // Y con su modulación por golpe (sin note-off: el sustain
                // hasta que acaba el corte, o su `dur`).
                let slot = self.tracks[track]
                    .pattern
                    .as_ref()
                    .filter(|p| Arc::ptr_eq(&p.sample, &sample) && p.instrument.is_none())
                    .and_then(|p| slice.and_then(|i| p.slice_mod(i)));
                let key = 60.0 + 12.0 * playback.rate.log2() as f32;
                let off = dur.map(|d| d.min(u32::MAX as usize) as u32);
                let steps = self.mod_steps(slot);
                let modu = self.mod_voice(slot, playback.gain, key, off, steps);
                let mut voice = Voice::lasting(sample, start, end, playback, dur).with_fx(fx);
                if let Some(m) = modu {
                    voice = voice.with_mod(m);
                }
                self.trigger(track, Some(voice));
                self.choke(track);
            }
            Command::SetPattern { track, pattern } => {
                let track = &mut self.tracks[track];
                let slot = if self.batch_open {
                    &mut track.staged
                } else {
                    &mut track.pending
                };
                if let Some(Some(old)) = slot.replace(pattern) {
                    self.discard_pattern(old);
                }
            }
            Command::SetBpm(bpm) => {
                if self.batch_open {
                    self.staged_bpm = Some(bpm);
                } else {
                    self.transport.pending_bpm = Some(bpm);
                }
            }
            Command::SetTempoRamp(ramp) => {
                if self.batch_open {
                    self.staged_ramp = Some(ramp);
                } else {
                    self.transport.pending_ramp = Some(ramp);
                }
            }
            Command::SetMeter(meter) => {
                if self.batch_open {
                    self.staged_meter = Some(meter);
                } else {
                    self.transport.pending_meter = Some(meter);
                }
            }
            Command::SetBuses(buses) => {
                if self.batch_open {
                    self.staged_buses = Some(buses);
                } else {
                    self.pending_buses = Some(buses);
                }
            }
            Command::SetGroups(groups) => {
                if self.batch_open {
                    self.staged_groups = Some(groups);
                } else {
                    self.pending_groups = Some(groups);
                }
            }
            Command::SetMacros(macros) => {
                if self.batch_open {
                    self.staged_macros = Some(macros);
                } else {
                    self.pending_macros = Some(macros);
                }
            }
            Command::SetKnobs(knobs) => {
                if self.batch_open {
                    self.knobs.staged = Some(knobs);
                } else {
                    self.knobs.pending = Some(knobs);
                }
            }
            Command::SetModSets(table) => {
                let slot = if self.batch_open {
                    &mut self.staged_mods
                } else {
                    &mut self.pending_mods
                };
                if let Some(old) = slot.replace(table) {
                    self.discard_mods(old);
                }
            }
            Command::SetLanes(lanes) => {
                let slot = if self.batch_open {
                    &mut self.staged_lanes
                } else {
                    &mut self.pending_lanes
                };
                if let Some(old) = slot.replace(lanes) {
                    self.discard_lanes(old);
                }
            }
            Command::SetViz(on) => {
                if self.batch_open {
                    self.viz.staged = Some(on);
                } else {
                    self.viz.pending = Some(on);
                }
            }
            Command::MoveKnob { index, value } => self.knobs.moved(index, value),
            Command::Gesture { slot, map, value } => self.knobs.set_gesture(slot, map, value),
            Command::ReleaseGesture(mask) => {
                if self.batch_open {
                    self.knobs.release_staged |= mask;
                } else {
                    self.knobs.release_pending |= mask;
                }
            }
            Command::SetLanesNow(lanes) => {
                // (Una tabla vacía vuelve por la cola de basura.)
                let lanes = if lanes.is_empty() {
                    self.discard_lanes(lanes);
                    None
                } else {
                    Some(lanes)
                };
                if let Some(old) = std::mem::replace(&mut self.lanes, lanes) {
                    self.discard_lanes(old);
                }
            }
            Command::SetPatternNow { track, pattern } => {
                let sample_rate = self.sample_rate;
                let t = &mut self.tracks[track];
                let old = t.pattern.replace(pattern);
                // Los mismos efectos: su estado sigue (solo cambian valores).
                for (i, state) in t.fx.iter_mut().enumerate() {
                    let fx = t.pattern.as_ref().and_then(|p| p.fx[i]);
                    *state = state.update(fx, sample_rate);
                }
                if let Some(old) = old {
                    self.discard_pattern(old);
                }
            }
            Command::SetMacro { index, value } => {
                // También en los que esperan: un lote no deshace lo que se
                // ha movido después de mandarlo.
                for macros in [
                    Some(&mut self.macros),
                    self.pending_macros.as_mut(),
                    self.staged_macros.as_mut(),
                ]
                .into_iter()
                .flatten()
                {
                    macros[index] = value;
                }
            }
            Command::SetArrangement(arrangement) => {
                let slot = if self.batch_open {
                    &mut self.staged_arrangement
                } else {
                    &mut self.pending_arrangement
                };
                if let Some(Some(old)) = slot.replace(arrangement) {
                    self.discard_arrangement(old);
                }
            }
            Command::JumpTo(entry) => {
                if let Some(playlist) = &mut self.playlist
                    && entry < playlist.arrangement.len()
                {
                    playlist.jump = Some(entry);
                }
            }
            Command::LoopSection(on) => {
                if let Some(playlist) = &mut self.playlist {
                    playlist.looping = on;
                    let place = playlist.place;
                    self.status.set_section(Some((place.entry, place.bar, on)));
                }
            }
            Command::BeginBatch => self.batch_open = true,
            Command::CommitBatch => {
                self.batch_open = false;
                if let Some(bpm) = self.staged_bpm.take() {
                    self.transport.pending_bpm = Some(bpm);
                }
                if let Some(buses) = self.staged_buses.take() {
                    self.pending_buses = Some(buses);
                }
                if let Some(groups) = self.staged_groups.take() {
                    self.pending_groups = Some(groups);
                }
                if let Some(macros) = self.staged_macros.take() {
                    self.pending_macros = Some(macros);
                }
                if let Some(knobs) = self.knobs.staged.take() {
                    self.knobs.pending = Some(knobs);
                }
                self.knobs.release_pending |= std::mem::take(&mut self.knobs.release_staged);
                if let Some(on) = self.viz.staged.take() {
                    self.viz.pending = Some(on);
                }
                if let Some(lanes) = self.staged_lanes.take()
                    && let Some(old) = self.pending_lanes.replace(lanes)
                {
                    self.discard_lanes(old);
                }
                if let Some(table) = self.staged_mods.take()
                    && let Some(old) = self.pending_mods.replace(table)
                {
                    self.discard_mods(old);
                }
                if let Some(ramp) = self.staged_ramp.take() {
                    self.transport.pending_ramp = Some(ramp);
                }
                if let Some(meter) = self.staged_meter.take() {
                    self.transport.pending_meter = Some(meter);
                }
                if let Some(change) = self.staged_arrangement.take()
                    && let Some(Some(old)) = self.pending_arrangement.replace(change)
                {
                    self.discard_arrangement(old);
                }
                for t in 0..MAX_TRACKS {
                    if let Some(change) = self.tracks[t].staged.take()
                        && let Some(Some(old)) = self.tracks[t].pending.replace(change)
                    {
                        self.discard_pattern(old);
                    }
                }
            }
            Command::Start => self.start_at(0),
            Command::StartAt(bar) => self.start_at(bar),
            Command::Stop => {
                self.transport.running = false;
                self.metronome.stop();
                let now = self.transport.frame;
                for t in 0..MAX_TRACKS {
                    self.tracks[t].retrig = None;
                    self.trigger(t, None);
                    self.kill_notes(t);
                    self.midi_note_off(t, now);
                }
            }
            Command::NoteOn {
                track,
                sample,
                instrument,
                start,
                end,
                rate,
                gain,
                key,
            } => {
                // La misma tecla otra vez: la nota anterior se suelta.
                self.note_off(track, key);
                if !self.tracks[track].sounding() {
                    self.tracks[track].fresh = true;
                }
                self.status.set_hit(track, start);
                let on = NoteOn {
                    start,
                    end,
                    rate,
                    keep: false,
                    formant: None,
                    reverse: false,
                    gain,
                    pan: 0.0,
                    gate: crate::instrument::HELD,
                    born: 0,
                    key: Some(key),
                };
                self.open_note(track, &sample, &instrument, on);
                self.choke(track);
                self.discard(sample);
            }
            Command::SynthOn {
                track,
                patch,
                semitones,
                gain,
                key,
                expr,
            } => {
                self.note_off(track, key);
                let t = &mut self.tracks[track];
                if !t.sounding() {
                    t.fresh = true;
                }
                t.synth_patch = Some(patch);
                self.make_room_for_synth(track, &patch);
                // La modulación de la pista (sin note-off: el de la tecla).
                let slot = self.tracks[track]
                    .pattern
                    .as_ref()
                    .and_then(|p| p.slice_mod(usize::MAX));
                let steps = self.mod_steps(slot);
                let modu = self
                    .mod_voice(slot, gain, patch.root + semitones, None, steps)
                    .map(|(m, _)| m);
                let t = &mut self.tracks[track];
                let ev = NoteEvent {
                    pitch: patch.root + semitones,
                    gain,
                    accent: false,
                    slide: false,
                    gate: crate::synth::HELD,
                    key: Some(key),
                    sub: Default::default(),
                    modu,
                    kick: Default::default(),
                    drum: Default::default(),
                };
                let born = t.synth.note_on(&patch, ev);
                if let Some(expr) = expr
                    && patch.expr.iter().any(Option::is_some)
                {
                    t.synth.set_expr(born, expr);
                }
                self.status.set_hit(track, 0);
                self.choke(track);
            }
            Command::NoteOff { track, key } => self.note_off(track, key),
            Command::NoteMod {
                track,
                key,
                axis,
                value,
            } => self.tracks[track].synth.note_mod(key, axis as usize, value),
            Command::GrainOn {
                track,
                sample,
                start,
                end,
                rate,
                gain,
                key,
            } => {
                if start >= end {
                    self.discard(sample);
                    return;
                }
                self.status.set_hit(track, start);
                // Los parámetros: los del patrón; si aún no tiene granos (o no
                // ha entrado, antes de la primera marcha), los del que espera.
                let t = &mut self.tracks[track];
                let current = t.pattern.as_ref().and_then(|p| p.granular);
                let waiting = t
                    .pending
                    .as_ref()
                    .and_then(|p| p.as_ref())
                    .and_then(|p| p.granular);
                if current.or(waiting).is_some() {
                    t.cloud.standby = current.is_none().then_some(waiting).flatten();
                    if !t.sounding() {
                        t.fresh = true;
                    }
                    if let Some(old) = t.cloud.open_live(sample, (start, end), rate, gain, key) {
                        self.discard(old.sample);
                    }
                } else {
                    // Aún sin granos (el patrón entra al compás): el corte.
                    let playback = Playback {
                        gain,
                        rate,
                        ..Playback::NORMAL
                    };
                    self.trigger(track, Some(Voice::new(sample, start, end, playback)));
                }
                self.choke(track);
            }
            Command::GrainOff { track, key } => {
                if let Some(old) = self.tracks[track].cloud.release_live(key) {
                    self.discard(old.sample);
                }
            }
            Command::SetMute { track, on } => self.tracks[track].live_mute = on,
            Command::SetSolo { track, on } => self.tracks[track].live_solo = on,
            Command::Preview { sample, start, end } => {
                let voice = Voice::new(sample, start, end, Playback::NORMAL);
                if let Some(old) = self.preview.replace(voice) {
                    self.fade_preview(old);
                }
            }
            Command::StopPreview => {
                if let Some(old) = self.preview.take() {
                    self.fade_preview(old);
                }
            }
            Command::SetMetronome(on) => {
                self.metronome.enabled = on;
                if !on {
                    self.metronome.stop();
                }
            }
        }
    }

    /// Arranca el transporte en el compás `bar` (0: desde el principio).
    fn start_at(&mut self, bar: u64) {
        self.transport.start_at(bar, self.sample_rate);
        if let Some(playlist) = &mut self.playlist {
            playlist.restart = true;
        }
        self.status.clear_step();
        for track in self.tracks.iter_mut() {
            track.retrig = None;
        }
    }

    /// Dispara el paso actual del secuenciador en todas las pistas y avanza.
    /// Al empezar un compás, antes aplica los patrones pendientes.
    fn step(&mut self) {
        let now = self.transport.frame;
        let (step, bar, global) = self.transport.advance(self.sample_rate);
        let meter = self.transport.meter();
        self.status.set_step(bar, step, global, meter.steps);
        self.metronome.on_step(step, meter.beat, self.sample_rate);
        let next = self.transport.next_step_frame(self.sample_rate);
        if step == 0
            && let Some(buses) = self.pending_buses.take()
        {
            self.rack.params = buses;
        }
        if step == 0
            && let Some(groups) = self.pending_groups.take()
        {
            for (g, state) in self.group_state.iter_mut().enumerate() {
                let (old, new) = (self.groups.groups[g], groups.groups[g]);
                state.update(old.as_ref(), new.as_ref(), self.sample_rate);
            }
            self.groups = groups;
        }
        if step == 0
            && let Some(macros) = self.pending_macros.take()
        {
            self.macros = macros;
        }
        if step == 0
            && let Some(knobs) = self.knobs.pending.take()
        {
            self.knobs.set_map(knobs);
        }
        if step == 0 {
            self.knobs.release_due();
        }
        if step == 0
            && let Some(on) = self.viz.pending.take()
        {
            self.viz.on = on;
        }
        // Las lanes entran con los patrones: una tabla vacía es ninguna.
        if step == 0
            && let Some(lanes) = self.pending_lanes.take()
        {
            // (Una tabla vacía vuelve por la cola de basura: soltarla aquí
            // liberaría memoria en el callback.)
            let lanes = if lanes.is_empty() {
                self.discard_lanes(lanes);
                None
            } else {
                Some(lanes)
            };
            if let Some(old) = std::mem::replace(&mut self.lanes, lanes) {
                self.discard_lanes(old);
            }
        }
        // Los mod sets, igual: los golpes que suenan siguen con la suya.
        if step == 0
            && let Some(table) = self.pending_mods.take()
        {
            // Los steppers de un set que cambia vuelven a empezar.
            let (_, current) = self.mods.current();
            for (i, cursors) in self.mod_cursors.iter_mut().enumerate() {
                if current.and_then(|t| t.get(i)) != table.get(i) {
                    *cursors = Default::default();
                }
            }
            let table = if table.is_empty() {
                self.discard_mods(table);
                None
            } else {
                Some(table)
            };
            if let Some(evicted) = self.mods.install(table) {
                self.discard_mods(evicted);
            }
        }
        if step == 0 {
            self.advance_playlist(bar, global, now);
        }
        // Las vueltas de los patrones cuentan desde el inicio de la sección.
        let origin = self.playlist.as_ref().map_or(0, |p| p.origin_step);
        for t in 0..MAX_TRACKS {
            if step == 0
                && let Some(change) = self.tracks[t].pending.take()
            {
                let old = put_pattern(&mut self.tracks[t], change, self.sample_rate);
                if let Some(old) = old {
                    self.discard_pattern(old);
                }
            }
            // El paso que pasa por la pista, aunque sea un silencio (para
            // resaltar lo que suena en el código).
            let cursor = self.tracks[t]
                .pattern
                .as_ref()
                .map(|p| (p.tag, p.index(global - origin)));
            self.status.set_cursor(t, cursor, global);
            let hit = self.tracks[t]
                .pattern
                .as_ref()
                .and_then(|p| p.hit(global - origin));
            let Some(mut hit) = hit else {
                // Un paso vacío no corta los subdisparos pendientes de un
                // golpe retrasado del paso anterior.
                continue;
            };
            // Donde empiezan las rampas de golpe de sus efectos de paso (y
            // de sus subdisparos): en su paso.
            hit.origin = (global - origin) as f64;
            let length = next - now;
            let delay = (hit.delay as f64 * length as f64).round() as u64;
            if delay == 0 {
                // Los subdisparos de un retrigger caben dentro de su paso.
                let retrig = Retrig {
                    hit,
                    count: hit.retrig,
                    done: 1,
                    start: now,
                    length,
                };
                self.tracks[t].retrig = (hit.retrig > 1).then_some(retrig);
                let first = self.sub_hit(t, hit, 0);
                self.play_hit(t, first, retrig.gate());
            } else {
                // Retrasado: se dispara (con sus subdisparos) al llegar a su frame.
                self.tracks[t].retrig = Some(Retrig {
                    hit,
                    count: hit.retrig,
                    done: 0,
                    start: now + delay,
                    length,
                });
            }
        }
    }

    /// Siguiente subdisparo del retrigger de la pista `t`.
    fn fire_retrig(&mut self, t: usize) {
        let Some(mut retrig) = self.tracks[t].retrig else {
            return;
        };
        retrig.done += 1;
        self.tracks[t].retrig = (retrig.done < retrig.count).then_some(retrig);
        let hit = self.sub_hit(t, retrig.hit, retrig.done - 1);
        self.play_hit(t, hit, retrig.gate());
    }

    /// El golpe número `index` del redoble de la pista `t`, con su parte de
    /// la rampa si la tiene.
    fn sub_hit(&self, t: usize, hit: Trigger, index: u8) -> Trigger {
        match &self.tracks[t].pattern {
            Some(p) if hit.ratchet.is_some() => p.ratchet_hit(hit, index),
            _ => hit,
        }
    }

    /// Dispara `hit` con el sample del patrón actual de la pista. En el
    /// modo gate, la voz empieza su cola tras `gate` frames (lo que dura su
    /// paso o su parte del retrigger). Corta las pistas de su grupo de
    /// choke.
    fn play_hit(&mut self, t: usize, hit: Trigger, gate: usize) {
        // En la pausa del pánico, el secuenciador sigue sin sonar.
        if self.hushed {
            return;
        }
        // Para los sidechain por patrón que escuchan esta pista: el golpe
        // cae al principio del trozo que se mezcla ahora.
        if self.tracks[t].pattern.is_some() {
            self.hits[t] = true;
        }
        let hit = self.per_hit(t, hit);
        let Some(pattern) = &self.tracks[t].pattern else {
            return;
        };
        if let Some(patch) = pattern.synth {
            self.play_synth(t, hit, gate, patch);
            return;
        }
        if let Some(instrument) = pattern.instrument {
            let sample = pattern.sample.clone();
            let midi = pattern.midi;
            self.status.set_hit(t, pattern.hit_position(&hit));
            self.tracks[t].lock = hit.lock;
            self.play_notes(t, sample, hit, gate, instrument, midi);
            self.choke(t);
            return;
        }
        if pattern.granular.is_some() {
            let sample = pattern.hit_sample(&hit).clone();
            let midi = pattern.midi;
            self.status.set_hit(t, pattern.hit_position(&hit));
            let track = &mut self.tracks[t];
            track.lock = hit.lock;
            if !track.sounding() {
                track.fresh = true;
            }
            let p = hit.playback;
            let old = track.cloud.open(
                sample,
                hit.start,
                hit.end,
                p.rate,
                p.reverse,
                p.gain,
                gate as u64,
            );
            if let Some(old) = old {
                self.discard(old.sample);
            }
            self.choke(t);
            if let Some((channel, base)) = midi {
                self.midi_note_on(t, channel, base, hit, gate);
            }
            return;
        }
        let playback = Playback {
            formant: hit.playback.formant.or(pattern.formant),
            ..hit.playback
        };
        // Los efectos del corte y los del paso (manda el paso).
        let fx = pattern
            .hit_fx(&hit)
            .map(|chain| VoiceFx::new(chain, self.sample_rate, hit.origin));
        let dur = self.dur_frames(&playback.shape);
        let sample = pattern.hit_sample(&hit).clone();
        let slot = pattern.hit_mod(&hit);
        let mut voice = Voice::lasting(sample, hit.start, hit.end, playback, dur).with_fx(fx);
        // La modulación del golpe: el note-off al acabar su paso (y sus
        // `_`), o su `dur`.
        let key = 60.0 + 12.0 * playback.rate.log2() as f32;
        let off = dur.unwrap_or(gate).min(u32::MAX as usize) as u32;
        let steps = self.mod_steps(slot);
        if let Some(m) = self.mod_voice(slot, playback.gain, key, Some(off), steps) {
            voice = voice.with_mod(m);
        }
        let Some(pattern) = &self.tracks[t].pattern else {
            return;
        };
        if pattern.gate {
            voice = voice.with_gate(gate);
        }
        if pattern.raw {
            voice = voice.raw();
        }
        let midi = pattern.midi;
        self.status.set_hit(t, pattern.hit_position(&hit));
        self.tracks[t].lock = hit.lock;
        self.trigger(t, Some(voice));
        self.choke(t);
        if let Some((channel, base)) = midi {
            self.midi_note_on(t, channel, base, hit, gate);
        }
    }

    /// La duración de un golpe con esa forma (`dur`), en frames, con el
    /// tempo y el compás que suenan ahora.
    fn dur_frames(&self, shape: &SliceShape) -> Option<usize> {
        let steps = self.transport.meter().steps;
        shape
            .dur
            .map(|d| d.frames(self.transport.bpm(), steps, self.sample_rate))
    }

    /// Posición de la canción ahora (pasos y segundos, desde el inicio de
    /// la sección), la que siguen las curvas.
    /// La modulación de un golpe que nace ahora con el mod set `slot` de
    /// la tabla que suena (con su volumen como velocidad, su nota y el
    /// note-off a los `off` frames), y qué dominios lleva su set. Sin set
    /// (o si la tabla no lo tiene), ninguna.
    /// Los valores de los steppers del set `slot` para un golpe que nace
    /// ahora (avanzan sus cursores: una vez por golpe, también con
    /// acordes).
    fn mod_steps(&mut self, slot: Option<u8>) -> [f32; crate::modulation::MAX_STEPPERS] {
        let Some(slot) = slot else {
            return [0.0; crate::modulation::MAX_STEPPERS];
        };
        let bar = (self.song_position().0.max(0.0) / crate::sequencer::STEPS as f64) as u64;
        let (_, table) = self.mods.current();
        let Some(set) = table.and_then(|t| t.get(slot as usize)) else {
            return [0.0; crate::modulation::MAX_STEPPERS];
        };
        set.take_steps(&mut self.mod_cursors[slot as usize], bar)
    }

    fn mod_voice(
        &mut self,
        slot: Option<u8>,
        velocity: f32,
        key: f32,
        off: Option<u32>,
        stepper: [f32; crate::modulation::MAX_STEPPERS],
    ) -> Option<(crate::modulation::ModVoice, [bool; 4])> {
        let slot = slot?;
        let (generation, table) = self.mods.current();
        let set = table?.get(slot as usize)?;
        self.mod_born += 1;
        let (steps, seconds) = self.song_position();
        let env = CurveEnv {
            macros: &self.macros,
            lanes: self.lanes.as_deref().unwrap_or(&crate::lane::NO_LANES),
        };
        let at = crate::modulation::ModAt {
            steps,
            seconds,
            frames_per_step: crate::sequencer::frames_per_step(
                self.transport.bpm(),
                self.sample_rate,
            ),
            env: &env,
        };
        let hit = crate::modulation::HitInfo {
            velocity: if velocity.is_finite() {
                velocity.clamp(0.0, 1.0)
            } else {
                1.0
            },
            key,
            born: self.mod_born,
            steps: stepper,
        };
        let m = crate::modulation::ModVoice::new(
            set,
            slot,
            generation,
            hit,
            off,
            &at,
            self.sample_rate,
        );
        Some((m, std::array::from_fn(|d| set.has(d))))
    }

    fn song_position(&self) -> (f64, f64) {
        let rate = self.sample_rate;
        let (origin_step, origin_frame) = self
            .playlist
            .as_ref()
            .map_or((0, 0), |p| (p.origin_step, p.origin_frame));
        (
            self.transport.position_steps(rate) - origin_step as f64,
            self.transport.frame.saturating_sub(origin_frame) as f64 / rate as f64,
        )
    }

    /// El golpe con lo que toma de las curvas por golpe de su pista en el
    /// momento en que suena: el pitch de la pista (sumado al suyo, como
    /// mucho ±36 semitonos en total), el formante y la forma de su corte.
    /// Sin curvas, tal cual.
    fn per_hit(&self, t: usize, mut hit: Trigger) -> Trigger {
        let Some(pattern) = &self.tracks[t].pattern else {
            return hit;
        };
        let shaped = hit.playback.shape.moving();
        if pattern.pitch_curve.is_none() && pattern.formant_curve.is_none() && !shaped {
            return hit;
        }
        let (steps, seconds) = self.song_position();
        let env = CurveEnv {
            macros: &self.macros,
            lanes: self.lanes.as_deref().unwrap_or(&crate::lane::NO_LANES),
        };
        if let Some(curve) = pattern.pitch_curve {
            let semitones = curve.value_in(steps, seconds, 0.0, &env, false) as f64;
            let factor = 2f64.powf(semitones / 12.0);
            let limit = 2f64.powf(crate::sequencer::MAX_SEMITONES as f64 / 12.0);
            let rate = hit.playback.rate;
            hit.playback.rate = (rate * factor).clamp(1.0 / limit, limit);
            hit.chord = hit
                .chord
                .map(|r| r.map(|r| (r * factor).clamp(1.0 / limit, limit)));
        }
        if let Some(curve) = pattern.formant_curve {
            hit.playback.formant = Some(curve.value_in(steps, seconds, 0.0, &env, false));
        }
        if shaped {
            let shape = hit.playback.shape.at(steps, seconds, &env);
            hit.end = shape.range(hit.start..hit.full_end).end;
            hit.playback.shape = shape;
        }
        hit
    }

    /// Un golpe de una pista con instrumento: una nota por cada nota del
    /// acorde, cada una en una voz. Si no quedan voces, se roban las más
    /// antiguas (hacen el fundido mínimo aparte y dejan de contar).
    fn play_notes(
        &mut self,
        t: usize,
        sample: Arc<Sample>,
        hit: Trigger,
        gate: usize,
        instrument: crate::instrument::Instrument,
        midi: Option<(u8, u8)>,
    ) {
        if !self.tracks[t].sounding() {
            self.tracks[t].fresh = true;
        }
        let formant = self.tracks[t].pattern.as_ref().and_then(|p| p.formant);
        let rates = std::iter::once(hit.playback.rate).chain(hit.chord.iter().flatten().copied());
        for rate in rates {
            let on = NoteOn {
                start: hit.start,
                end: hit.end,
                rate,
                keep: hit.playback.keep,
                formant,
                reverse: hit.playback.reverse,
                gain: hit.playback.gain,
                pan: hit.playback.shape.pan,
                gate: gate.max(1) as u64,
                born: 0,
                key: None,
            };
            self.open_note(t, &sample, &instrument, on);
            if let Some((channel, root)) = midi {
                // La nota real: la raíz más los semitonos de esta nota.
                let semitones = (12.0 * rate.log2()).round() as i32;
                let born = self.tracks[t].born;
                let gain = hit.playback.gain;
                self.instrument_midi_on(t, channel, root as i32 + semitones, gain, gate, born);
            }
        }
        self.discard(sample);
    }

    /// Un golpe de una pista con sintetizador: una nota por cada nota del
    /// acorde (en un mono, solo hay una), con el accent y el slide del
    /// paso; sus notas MIDI, como las de un instrumento.
    fn play_synth(&mut self, t: usize, hit: Trigger, gate: usize, patch: Patch) {
        let midi = self.tracks[t].pattern.as_ref().and_then(|p| p.midi);
        let track = &mut self.tracks[t];
        if !track.sounding() {
            track.fresh = true;
        }
        track.synth_patch = Some(patch);
        track.lock = hit.lock;
        self.status.set_hit(t, hit.start);
        let slot = self.tracks[t]
            .pattern
            .as_ref()
            .and_then(|p| p.hit_mod(&hit));
        let steps = self.mod_steps(slot);
        let rates = std::iter::once(hit.playback.rate).chain(hit.chord.iter().flatten().copied());
        for rate in rates {
            let semitones = 12.0 * rate.log2();
            let pitch = patch.root + semitones as f32;
            // Accent: velocidad 1. El note-off lo da la voz (su gate).
            let velocity = if hit.accent { 1.0 } else { hit.playback.gain };
            let modu = self
                .mod_voice(slot, velocity, pitch, None, steps)
                .map(|(m, _)| m);
            let ev = NoteEvent {
                pitch,
                gain: hit.playback.gain,
                accent: hit.accent,
                slide: hit.slide,
                gate: gate.max(1) as u64,
                key: None,
                sub: hit.sub.unwrap_or_default(),
                modu,
                kick: hit.kick.unwrap_or_default(),
                drum: hit.drum.unwrap_or_default(),
            };
            self.make_room_for_synth(t, &patch);
            let born = self.tracks[t].synth.note_on(&patch, ev);
            if let Some((channel, root)) = midi {
                let note = root as i32 + semitones.round() as i32;
                self.instrument_midi_on(t, channel, note, hit.playback.gain, gate, born);
            }
        }
        self.choke(t);
    }

    /// Note on de una nota de un instrumento (en el frame del golpe) y su
    /// note off para dentro de `gate` frames. Si la pista no se oye, nada.
    fn instrument_midi_on(
        &mut self,
        t: usize,
        channel: u8,
        note: i32,
        gain: f32,
        gate: usize,
        born: u64,
    ) {
        let now = self.transport.frame;
        let any_solo = self.tracks.iter().any(Track::soloed);
        let track = &self.tracks[t];
        if track.muted() || (any_solo && !track.soloed()) {
            return;
        }
        let Ok(note) = u8::try_from(note) else {
            return;
        };
        if note > 127 {
            return;
        }
        // La misma nota aún encendida (o sin sitio): se apaga antes.
        let same = |m: &Option<MidiHeld>| m.is_some_and(|m| m.channel == channel && m.note == note);
        if let Some(i) = self.tracks[t].midi_notes.iter().position(same) {
            self.instrument_midi_off(t, i, now);
        }
        let track = &self.tracks[t];
        let slot = track
            .midi_notes
            .iter()
            .position(Option::is_none)
            .unwrap_or_else(|| {
                (0..MIDI_HELD)
                    .min_by_key(|&i| track.midi_notes[i].map_or(0, |m| m.at))
                    .expect("MIDI_HELD > 0")
            });
        if self.tracks[t].midi_notes[slot].is_some() {
            self.instrument_midi_off(t, slot, now);
        }
        let velocity = (gain * 100.0).round().clamp(1.0, 127.0) as u8;
        let _ = self.midi.push(MidiNote {
            frame: now,
            channel,
            note,
            velocity,
        });
        self.tracks[t].midi_notes[slot] = Some(MidiHeld {
            channel,
            note,
            at: now + gate.max(1) as u64,
            born,
        });
    }

    /// Note off de la nota MIDI de instrumento `i` de la pista, en `frame`.
    fn instrument_midi_off(&mut self, t: usize, i: usize, frame: u64) {
        if let Some(m) = self.tracks[t].midi_notes[i].take() {
            let _ = self.midi.push(MidiNote {
                frame,
                channel: m.channel,
                note: m.note,
                velocity: 0,
            });
        }
    }

    /// Apaga ya la nota MIDI de la nota del motor `born` (robada o cortada).
    fn midi_off_born(&mut self, t: usize, born: u64) {
        let now = self.transport.frame;
        if let Some(i) = self.tracks[t]
            .midi_notes
            .iter()
            .position(|m| m.is_some_and(|m| m.born == born))
        {
            self.instrument_midi_off(t, i, now);
        }
    }

    /// Abre una nota en una voz de la pista. Si no queda ninguna libre,
    /// roba las más antiguas (hacen el fundido mínimo aparte y dejan de
    /// contar).
    fn open_note(
        &mut self,
        t: usize,
        sample: &Arc<Sample>,
        instrument: &crate::instrument::Instrument,
        mut on: NoteOn,
    ) {
        let fade = ((FADE_SECONDS * self.sample_rate as f32) as u64).max(1);
        let voices = instrument.voices as usize;
        let is_voice = |n: &Option<Note>| n.as_ref().is_some_and(Note::is_voice);
        // El límite entre todas las pistas (si la pista está llena, roba
        // abajo la suya).
        let full = self.tracks[t].notes.iter().filter(|n| is_voice(n)).count() >= voices;
        while !full && self.counted_voices() >= self.voice_limit {
            self.steal_oldest();
        }
        loop {
            let track = &mut self.tracks[t];
            if track.notes.iter().filter(|n| is_voice(n)).count() < voices {
                break;
            }
            let oldest = (0..MAX_VOICES)
                .filter(|&v| is_voice(&track.notes[v]))
                .min_by_key(|&v| track.notes[v].as_ref().map_or(u64::MAX, |n| n.born))
                .expect("hay voces sonando");
            let mut stolen = track.notes[oldest].take().expect("es una voz");
            stolen.kill();
            let born = stolen.born;
            self.park_tail(t, stolen);
            self.midi_off_born(t, born);
        }
        // El orden entre todas las pistas sirve también dentro de la pista.
        self.stamp += 1;
        let track = &mut self.tracks[t];
        track.born = self.stamp;
        on.born = self.stamp;
        // La desafinación del sample, corregida (sin ella, la velocidad tal
        // cual).
        if instrument.tune != 0.0 {
            on.rate *= 2f64.powf(-instrument.tune as f64 / 12.0);
        }
        let note = Note::new(sample.clone(), instrument, on, fade);
        let free = (0..MAX_VOICES)
            .find(|&v| !is_voice(&track.notes[v]))
            .expect("se acaba de liberar una voz");
        if let Some(old) = track.notes[free].replace(note) {
            // Una nota cortada (choke, paro) que aún hacía su fundido.
            if old.is_active() {
                self.park_tail(t, old);
            } else {
                self.discard(old.sample);
            }
        }
    }

    /// Notas de instrumento y voces de sintetizador que cuentan, entre
    /// todas las pistas.
    fn counted_voices(&self) -> usize {
        self.tracks
            .iter()
            .map(|t| t.notes.iter().flatten().filter(|n| n.is_voice()).count() + t.synth.voices())
            .sum()
    }

    /// Roba (fundido mínimo) la nota o voz de sintetizador más antigua de
    /// todas las pistas.
    fn steal_oldest(&mut self) {
        let mut oldest: Option<(u64, usize, Option<usize>)> = None;
        for (t, track) in self.tracks.iter().enumerate() {
            for (v, note) in track.notes.iter().enumerate() {
                if let Some(n) = note.as_ref().filter(|n| n.is_voice())
                    && oldest.is_none_or(|(at, _, _)| n.born < at)
                {
                    oldest = Some((n.born, t, Some(v)));
                }
            }
            if let Some(at) = track.synth.oldest()
                && oldest.is_none_or(|(o, _, _)| at < o)
            {
                oldest = Some((at, t, None));
            }
        }
        match oldest {
            Some((_, t, Some(v))) => {
                let mut stolen = self.tracks[t].notes[v].take().expect("es una voz");
                stolen.kill();
                let born = stolen.born;
                self.park_tail(t, stolen);
                self.midi_off_born(t, born);
            }
            Some((_, t, None)) => self.tracks[t].synth.steal_oldest(),
            None => {}
        }
    }

    /// Antes de una nota del sintetizador de la pista `t`: si ocupa una
    /// voz más y no caben, roba la más antigua de todas las pistas (si su
    /// pista está llena, el sintetizador roba la suya).
    fn make_room_for_synth(&mut self, t: usize, patch: &Patch) {
        self.stamp += 1;
        self.tracks[t].synth.stamp = self.stamp;
        let synth = &self.tracks[t].synth;
        if !synth.needs_voice(patch) || synth.voices() >= patch.voices as usize {
            return;
        }
        while self.counted_voices() >= self.voice_limit {
            self.steal_oldest();
        }
    }

    /// El pánico: todas las voces que suenan se cortan con el fundido
    /// mínimo (las colas de los efectos de corte, también); el
    /// secuenciador sigue.
    fn panic(&mut self) {
        for t in 0..MAX_TRACKS {
            self.hush_track(t);
            // La cola de los efectos (flanger, chorus, phaser), en unos ms.
            for state in &mut self.tracks[t].fx {
                state.hush();
            }
        }
        for state in self.group_state.iter_mut().flat_map(|g| &mut g.fx) {
            state.hush();
        }
        if let Some(old) = self.preview.take() {
            self.fade_preview(old);
        }
        if let Some(fading) = &mut self.preview_fading {
            fading.hush();
        }
    }

    /// Voces que suenan (o hacen su fundido o su cola) en todo el motor:
    /// la de cada pista y la que se apaga, notas, voces de sintetizador,
    /// nubes de granos y la preescucha. Para los tests.
    pub fn sounding_voices(&self) -> usize {
        let tracks: usize = self
            .tracks
            .iter()
            .map(|t| {
                usize::from(
                    t.voice
                        .as_ref()
                        .is_some_and(|v| v.is_active() || v.ringing()),
                ) + usize::from(t.fading.is_some())
                    + t.notes
                        .iter()
                        .chain(&t.tails)
                        .flatten()
                        .filter(|n| n.is_active())
                        .count()
                    + usize::from(t.synth.is_active())
                    + usize::from(t.cloud.is_active())
            })
            .sum();
        let preview = usize::from(self.preview.as_ref().is_some_and(Voice::is_active))
            + usize::from(self.preview_fading.is_some());
        tracks + preview
    }

    /// Si el pánico tiene en pausa las voces.
    pub fn is_hushed(&self) -> bool {
        self.hushed
    }

    /// Guarda una nota cortada en las colas de la pista (si están llenas,
    /// sale la más antigua).
    fn park_tail(&mut self, t: usize, note: Note) {
        let track = &mut self.tracks[t];
        let tail = (0..MAX_VOICES)
            .find(|&v| track.tails[v].is_none())
            .unwrap_or_else(|| {
                (0..MAX_VOICES)
                    .min_by_key(|&v| track.tails[v].as_ref().map_or(0, |n| n.born))
                    .expect("MAX_VOICES > 0")
            });
        if let Some(old) = track.tails[tail].replace(note) {
            self.discard(old.sample);
        }
    }

    /// Suelta las notas en vivo de la tecla `key`: empiezan su release.
    fn note_off(&mut self, t: usize, key: u8) {
        for note in self.tracks[t].notes.iter_mut().flatten() {
            if note.key == Some(key) {
                note.release_now();
            }
        }
        let track = &mut self.tracks[t];
        if let Some(patch) = track.patch().copied() {
            track.synth.note_off(&patch, key);
        }
    }

    /// Corta (con el fundido mínimo) las notas y los granos de una pista.
    fn kill_notes(&mut self, t: usize) {
        for note in self.tracks[t].notes.iter_mut().flatten() {
            note.kill();
        }
        self.tracks[t].synth.kill();
        let fade = ((FADE_SECONDS * self.sample_rate as f32) as u32).max(1);
        if let Some(emission) = self.tracks[t].cloud.kill(fade) {
            self.discard(emission.sample);
        }
        // Sus notas MIDI se apagan ya.
        let now = self.transport.frame;
        for i in 0..MIDI_HELD {
            self.instrument_midi_off(t, i, now);
        }
    }

    /// La nota MIDI de un golpe de una pista con `with_midi`: la anterior
    /// se apaga, y esta suena lo que su paso (o su parte del retrigger). Si
    /// la pista no se oye (mute, o solo de otra), no sale nada.
    fn midi_note_on(&mut self, t: usize, channel: u8, base: u8, hit: Trigger, gate: usize) {
        let now = self.transport.frame;
        self.midi_note_off(t, now);
        let any_solo = self.tracks.iter().any(Track::soloed);
        let track = &self.tracks[t];
        if track.muted() || (any_solo && !track.soloed()) {
            return;
        }
        let Some(note) = u8::try_from(base as usize + hit.slice)
            .ok()
            .filter(|n| *n <= 127)
        else {
            return;
        };
        let velocity = (hit.playback.gain * 100.0).round().clamp(1.0, 127.0) as u8;
        let _ = self.midi.push(MidiNote {
            frame: now,
            channel,
            note,
            velocity,
        });
        self.tracks[t].midi_off = Some((channel, note, now + gate.max(1) as u64));
    }

    /// Apaga ya (en `frame`) la nota MIDI que suena en la pista, si hay.
    fn midi_note_off(&mut self, t: usize, frame: u64) {
        if let Some((channel, note, _)) = self.tracks[t].midi_off.take() {
            let _ = self.midi.push(MidiNote {
                frame,
                channel,
                note,
                velocity: 0,
            });
        }
    }

    /// Apaga las notas MIDI cuyo paso ha acabado (con el frame exacto en
    /// que tocaba).
    fn midi_due(&mut self, upto: u64) {
        for t in 0..MAX_TRACKS {
            if let Some((_, _, at)) = self.tracks[t].midi_off
                && at <= upto
            {
                self.midi_note_off(t, at);
            }
            // Las de los instrumentos, en orden de su frame.
            while let Some((i, at)) = self.tracks[t]
                .midi_notes
                .iter()
                .enumerate()
                .filter_map(|(i, m)| m.map(|m| (i, m.at)))
                .filter(|&(_, at)| at <= upto)
                .min_by_key(|&(_, at)| at)
            {
                self.instrument_midi_off(t, i, at);
            }
        }
    }

    /// Corta (con el fundido mínimo) las voces de las demás pistas del
    /// grupo de choke de la pista `t`, como el charles abierto que calla
    /// al cerrado.
    fn choke(&mut self, t: usize) {
        let group = |track: &Track| track.pattern.as_ref().and_then(|p| p.choke);
        let Some(g) = group(&self.tracks[t]) else {
            return;
        };
        for u in 0..MAX_TRACKS {
            if u != t && group(&self.tracks[u]) == Some(g) {
                if self.tracks[u].voice.is_some() {
                    self.trigger(u, None);
                }
                self.kill_notes(u);
            }
        }
    }

    /// Sustituye la voz principal de una pista; la anterior hace su fundido
    /// de salida.
    fn trigger(&mut self, track: usize, voice: Option<Voice>) {
        let t = &mut self.tracks[track];
        // Una voz sin fundidos que sigue a otra que acaba justo aquí (la de
        // una pista congelada, vuelta tras vuelta) continúa: no empieza
        // desde el silencio.
        let continuing = voice.as_ref().is_some_and(|v| v.raw) && t.voice.is_some();
        if voice.is_some()
            && !continuing
            && !t.voice.as_ref().is_some_and(Voice::is_active)
            && t.fading.is_none()
        {
            t.fresh = true;
        }
        if let Some(old) = std::mem::replace(&mut self.tracks[track].voice, voice) {
            self.fade_out(track, old);
        }
    }

    /// Mezcla `n` frames en `self.master`: cada pista en su buffer, con su
    /// volumen, y al final el limitador.
    fn mix(&mut self, n: usize) {
        // La tabla de lanes sale de `self` mientras se mezcla (las curvas la
        // leen desde los relojes) y vuelve al acabar: solo se mueve un
        // puntero.
        let lanes = self.lanes.take();
        // Los mod sets, igual (solo se mueven punteros).
        let mods = std::mem::take(&mut self.mods);
        self.mix_with(n, lanes.as_deref().unwrap_or(&crate::lane::NO_LANES), &mods);
        self.lanes = lanes;
        self.mods = mods;
        self.retire_mods();
    }

    fn mix_with(
        &mut self,
        n: usize,
        lanes: &crate::lane::Lanes,
        mods: &crate::modulation::ModTables,
    ) {
        self.master[..2 * n].fill(0.0);
        self.publish_lanes(lanes);
        let smoothing = 1.0 - (-1.0 / (GAIN_SMOOTHING_SECONDS * self.sample_rate as f32)).exp();
        // Con alguna pista en solo, solo suenan las que lo están.
        let any_solo = self.tracks.iter().any(Track::soloed);
        for buf in &mut self.send_buf {
            buf[..2 * n].fill(0.0);
        }
        let mut fed = [false; BUSES];
        // Lo que les llega a los grupos de sus pistas.
        let mut group_fed = [false; MAX_GROUPS];
        for (g, buf) in self.group_buf.iter_mut().enumerate() {
            if self.groups.groups[g].is_some() {
                buf[..2 * n].fill(0.0);
            }
        }
        // Posición de la canción al empezar el trozo (para las curvas).
        let rate = self.sample_rate;
        // Las curvas cuentan desde el inicio de la sección (sin arreglo,
        // desde el arranque).
        let (origin_step, origin_frame) = self
            .playlist
            .as_ref()
            .map_or((0, 0), |p| (p.origin_step, p.origin_frame));
        // Lo que miran las curvas en este trozo: copias locales (los
        // relojes las prestan sin tocar `self`).
        let macros = self.macros;
        let clock = Clock {
            steps: self.transport.position_steps(rate) - origin_step as f64,
            seconds: (self.transport.frame - origin_frame) as f64 / rate as f64,
            frames_per_step: crate::sequencer::frames_per_step(self.transport.bpm(), rate),
            sample_rate: rate,
            env: CurveEnv {
                macros: &macros,
                lanes,
            },
            knobs: self.knobs.advance(n, rate),
            mods,
        };
        // Quién escucha a quién por sidechain: las que se escuchan se mezclan
        // antes y guardan su salida en `side_buf`.
        let mut listens = [[false; MAX_TRACKS]; MAX_TRACKS];
        let mut heard = [false; MAX_TRACKS];
        // Las que un sidechain por audio escucha después de su volumen.
        let mut heard_post = [false; MAX_TRACKS];
        for (t, track) in self.tracks.iter().enumerate() {
            let chain = track.pattern.as_ref().map_or(&[None; MAX_FX], |p| &p.fx);
            for fx in chain.iter().flatten() {
                let Some(k) = fx.sidechain().filter(|&k| k != t && k < MAX_TRACKS) else {
                    continue;
                };
                listens[t][k] = true;
                match fx {
                    // Por patrón solo cuentan sus golpes (y, después del
                    // volumen, si se oye): nada que copiar.
                    Fx::Duck(d) if d.mode == crate::duck::DuckMode::Pattern => {}
                    Fx::Duck(d) if d.tap == crate::duck::DuckTap::Post => heard_post[k] = true,
                    _ => heard[k] = true,
                }
            }
        }
        // Quién se oye (sin mute ni fuera del solo), para lo que escucha
        // «después» del volumen.
        let soloing = self.tracks.iter().any(Track::soloed);
        let audible_now: [bool; MAX_TRACKS] = std::array::from_fn(|t| {
            let track = &self.tracks[t];
            !(track.muted() || (soloing && !track.soloed()))
        });
        let mut live_post = [false; MAX_TRACKS];
        // La pista que se toma (para congelarla) guarda su salida como las
        // que se escuchan.
        if let Some(t) = self.tap.filter(|&t| t < MAX_TRACKS) {
            heard[t] = true;
        }
        // Los grupos se mezclan después de todas las pistas: las que
        // escuchan ya están.
        for group in self.groups.groups.iter().flatten() {
            for k in group.fx.iter().flatten().filter_map(Fx::sidechain) {
                if k < MAX_TRACKS {
                    heard[k] = true;
                }
            }
        }
        let mut live = [false; MAX_TRACKS];
        let mut poisoned = [false; MAX_TRACKS];
        let mut non_finite = 0u64;
        for t in mix_order(&listens) {
            let track = &mut self.tracks[t];
            let base = (
                track.pattern.as_ref().map_or(1.0, |p| p.gain),
                track.pattern.as_ref().map_or(0.0, |p| p.pan),
                track.pattern.as_ref().map_or([0.0; BUSES], |p| p.sends),
            );
            // Volumen, pan y envíos con curva: el destino de cada bloque de
            // MOD_BLOCK frames (`k`, desde el inicio del trozo).
            let curves = track
                .pattern
                .as_ref()
                .map_or([None; MIX_PARAMS], |p| p.mix_curves);
            let curved = curves.iter().any(Option::is_some) || clock.knobs.on_mix(t);
            let (mut target, mut target_pan, mut target_sends) =
                mix_target(base, &curves, &clock, 0, t);
            let audible = if track.muted() || (any_solo && !track.soloed()) {
                0.0
            } else {
                1.0
            };
            if track.voice.is_none()
                && track.fading.is_none()
                && !track.has_notes()
                && !track.cloud.is_active()
                && !fx_ringing(&track.fx)
            {
                track.audible = audible;
                // En silencio no hay nada que suavizar: el siguiente golpe
                // empieza ya con el volumen nuevo y los efectos sin memoria.
                track.gain = target;
                track.pan = target_pan;
                track.sends = target_sends;
                // El sidechain sigue su envolvente (un golpe del origen
                // cuenta para cuando vuelva a sonar); lo demás, sin memoria.
                let keys = Keys {
                    side: &self.side_buf,
                    live: &live,
                    post: &self.side_post,
                    live_post: &live_post,
                    hits: &self.hits,
                    audible: &audible_now,
                };
                rest_fx(&mut track.fx, &mut track.lines, n, t, &keys);
                // Los parámetros que se movían vuelven a su valor fijo.
                if track.mods.iter().flatten().any(Option::is_some)
                    && let Some(pattern) = &track.pattern
                {
                    for (i, state) in track.fx.iter_mut().enumerate() {
                        for (p, m) in track.mods[i].iter_mut().enumerate() {
                            if m.take().is_some()
                                && let Some(base) = pattern.fx[i].and_then(|fx| fx.param_value(p))
                            {
                                state.set_param(p, base, rate);
                            }
                        }
                    }
                }
                track.mods = [[None; MAX_PARAMS]; MAX_FX];
                continue;
            }
            let fresh = std::mem::take(&mut track.fresh);
            if fresh {
                track.audible = audible;
                // Con curvas, la voz que empieza desde el silencio suena ya
                // con su valor (como los efectos automatizados).
                if curved {
                    track.gain = target;
                    track.pan = target_pan;
                    track.sends = target_sends;
                }
            }
            let buf = &mut self.track_buf[..2 * n];
            buf.fill(0.0);
            let scratch = &mut self.voice_buf[..2 * n];
            if let Some(voice) = &mut track.voice {
                voice.mix_with_fx(buf, scratch, &clock);
            }
            if let Some(fading) = &mut track.fading {
                fading.mix_with_fx(buf, scratch, &clock);
            }
            let voices = track
                .notes
                .iter()
                .flatten()
                .filter(|n| n.is_voice())
                .count();
            for note in track.notes.iter_mut().chain(&mut track.tails).flatten() {
                note.mix_into(buf);
            }
            let voices = voices + track.synth.voices();
            if track.synth.is_active()
                && let Some(patch) = track.patch().copied()
            {
                let curves = track
                    .pattern
                    .as_ref()
                    .filter(|p| p.synth.is_some())
                    .map_or([None; crate::synth::PARAM_COUNT], |p| p.synth_curves);
                let at = SongClock {
                    steps: clock.steps,
                    seconds: clock.seconds,
                    frames_per_step: clock.frames_per_step,
                    frame: self.transport.frame,
                    bar: self.transport.running.then(|| self.transport.current_bar()),
                    bar_length: self.transport.bar_length(rate),
                    env: clock.env,
                    knobs: clock.knobs,
                    track: t,
                };
                track
                    .synth
                    .mix_into_with_mods(buf, &patch, &curves, &at, clock.mods);
            }
            let mut ended = None;
            let born = track.cloud.born;
            let granular = track
                .pattern
                .as_ref()
                .and_then(|p| p.granular)
                .or(track.cloud.standby);
            if let Some(params) = granular {
                let at = Position {
                    frame: self.transport.frame,
                    steps: clock.steps,
                    seconds: clock.seconds,
                    frames_per_step: clock.frames_per_step,
                    sample_rate: rate,
                    env: clock.env,
                };
                let fade = ((FADE_SECONDS * rate as f32) as u32).max(1);
                ended = track.cloud.mix_into(buf, &params, &at, fade);
            } else if track.cloud.is_active() {
                // El patrón ya no tiene granos: no nacen más y los que
                // suenan acaban su ventana.
                let fade = ((FADE_SECONDS * rate as f32) as u32).max(1);
                ended = track.cloud.emission.take();
                let at = Position {
                    frame: self.transport.frame,
                    steps: clock.steps,
                    seconds: clock.seconds,
                    frames_per_step: clock.frames_per_step,
                    sample_rate: rate,
                    env: clock.env,
                };
                track
                    .cloud
                    .mix_into(buf, &crate::grain::Granular::new(0), &at, fade);
            }
            let grains_born = track.cloud.born.wrapping_sub(born);
            let moving = track.lock.is_some()
                || clock.knobs.on_fx(t)
                || track.mods.iter().flatten().any(Option::is_some)
                || track
                    .pattern
                    .as_ref()
                    .is_some_and(|p| p.automation.iter().any(Option::is_some));
            let keys = Keys {
                side: &self.side_buf,
                live: &live,
                post: &self.side_post,
                live_post: &live_post,
                hits: &self.hits,
                audible: &audible_now,
            };
            if moving {
                modulate(track, buf, &clock, fresh, t, &keys);
            } else {
                run_fx(
                    &mut track.fx,
                    &mut track.lines,
                    buf,
                    t,
                    &keys,
                    0..2 * n,
                    &lfo_at(&clock, 0),
                );
            }
            // Un NaN o un infinito (un sample roto, un efecto que diverge)
            // no pasa de aquí: a cero, los efectos sin memoria (el NaN se
            // quedaría para siempre en un filtro) y la pista se calla al
            // acabar el bloque. Lo finito no cambia.
            let bad = scrub(buf);
            if bad > 0 {
                reset_chain(&mut track.fx, &mut track.lines);
                poisoned[t] = true;
                non_finite += bad;
            }
            // La reducción de sus efectos de dinámica, para la vista del
            // sidechain (atómicos: ni reservas ni bloqueos).
            for (slot, state) in track.fx.iter().enumerate() {
                if let Some(db) = state.reduction() {
                    self.status.add_reduction(t, slot, db);
                }
            }
            if heard[t] {
                self.side_buf[t][..2 * n].copy_from_slice(buf);
                live[t] = true;
            }

            // A su grupo, o al master.
            let group = self.groups.of(t);
            let master = match group {
                Some(g) => &mut self.group_buf[g][..2 * n],
                None => &mut self.master[..2 * n],
            };
            let mut peak = 0.0f32;
            let sending: [bool; BUSES] = std::array::from_fn(|b| {
                target_sends[b] > 0.0
                    || track.sends[b] > 0.0
                    || curves[MIX_SEND + b].is_some()
                    || clock
                        .knobs
                        .find(crate::knob::KnobTarget::Mix {
                            track: t as u8,
                            index: (MIX_SEND + b) as u8,
                        })
                        .is_some()
            });
            for (k, (dst, src)) in master
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(buf.as_chunks::<2>().0)
                .enumerate()
            {
                if curved && k > 0 && k % MOD_BLOCK == 0 {
                    (target, target_pan, target_sends) = mix_target(base, &curves, &clock, k, t);
                }
                track.gain += (target - track.gain) * smoothing;
                // Mute y solo también se suavizan: las voces siguen su curso
                // (al quitar el mute suenan por donde iban) pero no se oyen.
                track.audible += (audible - track.audible) * smoothing;
                let gain = track.gain * track.audible;
                let (mut l, mut r) = (gain * src[0], gain * src[1]);
                // Pan de la pista (ley de balance); al centro, nada.
                if target_pan != 0.0 || track.pan != 0.0 {
                    track.pan += (target_pan - track.pan) * smoothing;
                    l *= (1.0 - track.pan).min(1.0);
                    r *= (1.0 + track.pan).min(1.0);
                }
                dst[0] += l;
                dst[1] += r;
                if heard_post[t] {
                    self.side_post[t][2 * k] = l;
                    self.side_post[t][2 * k + 1] = r;
                }
                peak = peak.max(l.abs()).max(r.abs());
                // Para su visualización, si está encendida (si no, nada).
                if self.viz.on[t] {
                    self.viz.writers[t].push(0.5 * (l + r));
                }
                // Envíos después del volumen, el mute y el solo.
                for b in 0..BUSES {
                    if !sending[b] {
                        continue;
                    }
                    track.sends[b] += (target_sends[b] - track.sends[b]) * smoothing;
                    let send = track.sends[b];
                    self.send_buf[b][2 * k] += send * l;
                    self.send_buf[b][2 * k + 1] += send * r;
                    fed[b] |= send > 0.0 && (l != 0.0 || r != 0.0);
                }
            }
            if heard_post[t] {
                live_post[t] = true;
            }
            if let Some(g) = group {
                group_fed[g] |= peak > 0.0;
            }
            self.status.add_peak(t, peak);
            self.status.add_voices(t, voices);
            self.status.add_grains(t, grains_born);

            if track
                .fading
                .as_ref()
                .is_some_and(|v| !v.is_active() && !v.ringing())
                && let Some(done) = track.fading.take()
            {
                self.discard(done.sample);
            }
            // Los granos y las notas que han acabado sueltan su sample.
            if let Some(done) = ended {
                self.discard(done.sample);
            }
            for g in 0..crate::grain::MAX_GRAINS {
                if let Some(done) = self.tracks[t].cloud.grains[g].take_if(|g| !g.is_active()) {
                    self.discard(done.sample);
                }
            }
            for v in 0..MAX_VOICES {
                if let Some(done) = self.tracks[t].notes[v].take_if(|n| !n.is_active()) {
                    self.discard(done.sample);
                }
                if let Some(done) = self.tracks[t].tails[v].take_if(|n| !n.is_active()) {
                    self.discard(done.sample);
                }
            }
        }
        // Las pistas que dieron algo no finito, calladas (como el pánico,
        // solo esas).
        for (t, _) in poisoned.iter().enumerate().filter(|(_, p)| **p) {
            self.hush_track(t);
        }
        non_finite += self.mix_groups(n, &clock, group_fed, &live, &mut fed);
        // Lo que devuelven los buses (los dormidos no tocan nada).
        self.rack.mix_into(
            &self.send_buf,
            fed,
            n,
            self.transport.bpm(),
            &crate::bus::BusClock {
                steps: clock.steps,
                seconds: clock.seconds,
                frames_per_step: clock.frames_per_step,
                env: clock.env,
                knobs: clock.knobs,
            },
            &mut self.master[..2 * n],
        );
        // La preescucha, directa al master.
        let master = &mut self.master[..2 * n];
        if let Some(voice) = &mut self.preview {
            voice.mix_into(master, &clock);
        }
        if let Some(voice) = &mut self.preview_fading {
            voice.mix_into(master, &clock);
        }
        if self.preview_fading.as_ref().is_some_and(|v| !v.is_active())
            && let Some(done) = self.preview_fading.take()
        {
            self.discard(done.sample);
        }
        self.metronome.mix_into(&mut self.master[..2 * n]);
        // Lo no finito que quede (de los buses, la preescucha), a cero; y
        // si había, los buses se vacían (la reverb lo guardaría).
        let bad = scrub(&mut self.master[..2 * n]);
        if bad > 0 {
            self.rack.clear();
            non_finite += bad;
        }
        self.status.add_non_finite(non_finite);
        // Medidor del master antes del limitador, y cuándo actúa.
        let mut peak = 0.0f32;
        let mut limited = 0u64;
        for frame in self.master[..2 * n].as_chunks_mut::<2>().0 {
            let level = frame[0].abs().max(frame[1].abs());
            peak = peak.max(level);
            if level > LIMIT_THRESHOLD {
                limited += 1;
            }
            frame[0] = soft_limit(frame[0]);
            frame[1] = soft_limit(frame[1]);
        }
        self.status.add_master(peak, limited);
        self.viz.feed(crate::viz::VIZ_MASTER, &self.master[..2 * n]);
        self.stereo.feed(&self.master[..2 * n]);
        // Tomando una pista: su salida tras sus efectos, en vez del master.
        if let Some(t) = self.tap.filter(|&t| t < MAX_TRACKS) {
            let master = &mut self.master[..2 * n];
            if live[t] {
                master.copy_from_slice(&self.side_buf[t][..2 * n]);
            } else {
                master.fill(0.0);
            }
        }
    }

    /// Los grupos: cada uno despierto pasa lo que le han mandado sus pistas
    /// por su cadena y lo suma al master y a los buses con su volumen, pan y
    /// envíos (suavizados, con sus curvas, como los de una pista). Un grupo
    /// que lleva [`GROUP_TAIL_SECONDS`] sin recibir nada y ya no suena se
    /// duerme.
    fn mix_groups(
        &mut self,
        n: usize,
        clock: &Clock,
        group_fed: [bool; MAX_GROUPS],
        live: &[bool; MAX_TRACKS],
        fed: &mut [bool; BUSES],
    ) -> u64 {
        let rate = self.sample_rate;
        let smoothing = 1.0 - (-1.0 / (GAIN_SMOOTHING_SECONDS * rate as f32)).exp();
        let tail = (GROUP_TAIL_SECONDS * rate as f32) as usize;
        // Muestras no finitas puestas a cero (ver `scrub`).
        let mut non_finite = 0u64;
        for (g, &fed_group) in group_fed.iter().enumerate() {
            let Some(group) = self.groups.groups[g] else {
                continue;
            };
            let state = &mut self.group_state[g];
            if fed_group {
                state.awake = true;
                state.idle = 0;
            } else {
                state.idle += n;
            }
            if !state.awake {
                continue;
            }
            let buf = &mut self.group_buf[g][..2 * n];
            let keys = Keys {
                side: &self.side_buf,
                live,
                post: &self.side_post,
                live_post: &NO_TRACKS,
                hits: &NO_TRACKS,
                audible: &NO_TRACKS,
            };
            let moving = state.mods.iter().flatten().any(Option::is_some)
                || group.automation.iter().any(Option::is_some);
            if moving {
                modulate_chain(
                    &group.fx,
                    &group.automation,
                    None,
                    &mut state.fx,
                    &mut self.group_lines[g],
                    &mut state.mods,
                    buf,
                    clock,
                    false,
                    NO_TRACK,
                    &keys,
                );
            } else {
                run_fx(
                    &mut state.fx,
                    &mut self.group_lines[g],
                    buf,
                    NO_TRACK,
                    &keys,
                    0..2 * n,
                    &lfo_at(clock, 0),
                );
            }
            // Como en las pistas: lo no finito, a cero y sin memoria.
            let bad = scrub(buf);
            if bad > 0 {
                reset_chain(&mut state.fx, &mut self.group_lines[g]);
                non_finite += bad;
            }
            let base = (group.gain, group.pan, group.sends);
            let curves = group.mix_curves;
            let (mut target, mut target_pan, mut target_sends) =
                mix_target(base, &curves, clock, 0, NO_TRACK);
            let curved = curves.iter().any(Option::is_some);
            let sending: [bool; BUSES] = std::array::from_fn(|b| {
                target_sends[b] > 0.0 || state.sends[b] > 0.0 || curves[MIX_SEND + b].is_some()
            });
            let mut peak = 0.0f32;
            for (k, (dst, src)) in self.master[..2 * n]
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(buf.as_chunks::<2>().0)
                .enumerate()
            {
                if curved && k > 0 && k % MOD_BLOCK == 0 {
                    (target, target_pan, target_sends) =
                        mix_target(base, &curves, clock, k, NO_TRACK);
                }
                state.gain += (target - state.gain) * smoothing;
                let (mut l, mut r) = (state.gain * src[0], state.gain * src[1]);
                if target_pan != 0.0 || state.pan != 0.0 {
                    state.pan += (target_pan - state.pan) * smoothing;
                    l *= (1.0 - state.pan).min(1.0);
                    r *= (1.0 + state.pan).min(1.0);
                }
                dst[0] += l;
                dst[1] += r;
                peak = peak.max(l.abs()).max(r.abs());
                for b in 0..BUSES {
                    if !sending[b] {
                        continue;
                    }
                    state.sends[b] += (target_sends[b] - state.sends[b]) * smoothing;
                    let send = state.sends[b];
                    self.send_buf[b][2 * k] += send * l;
                    self.send_buf[b][2 * k + 1] += send * r;
                    fed[b] |= send > 0.0 && (l != 0.0 || r != 0.0);
                }
            }
            self.status.add_group_peak(g, peak);
            if state.idle > tail && peak < 1e-6 && !fx_ringing(&state.fx) {
                reset_chain(&mut state.fx, &mut self.group_lines[g]);
                state.sleep(&group, rate);
            }
        }
        non_finite
    }

    /// Calla una pista que ha dado algo no finito: lo del pánico, solo en
    /// ella (sus voces con el fundido mínimo; el secuenciador sigue).
    fn hush_track(&mut self, t: usize) {
        let now = self.transport.frame;
        self.tracks[t].retrig = None;
        self.trigger(t, None);
        if let Some(fading) = &mut self.tracks[t].fading {
            fading.hush();
        }
        self.kill_notes(t);
        self.midi_note_off(t, now);
    }

    /// Pasa una voz interrumpida a la ranura de fundido de su pista. Si ya
    /// había otra fundiéndose, esa se descarta (le quedaba como mucho un
    /// fundido).
    fn fade_out(&mut self, track: usize, mut voice: Voice) {
        // Una voz acabada cuyos efectos de corte siguen con su cola, la
        // termina aparte.
        if !voice.is_active() && !voice.ringing() {
            self.discard(voice.sample);
            return;
        }
        voice.release();
        if let Some(previous) = self.tracks[track].fading.replace(voice) {
            self.discard(previous.sample);
        }
    }

    /// La voz de preescucha sustituida hace su fundido de salida.
    fn fade_preview(&mut self, mut voice: Voice) {
        if !voice.is_active() {
            self.discard(voice.sample);
            return;
        }
        voice.release();
        if let Some(previous) = self.preview_fading.replace(voice) {
            self.discard(previous.sample);
        }
    }

    /// Suelta un `Arc<Sample>` sin liberar memoria en el hilo de audio. Si el
    /// motor guarda otra referencia al mismo sample, soltarlo solo baja el
    /// contador; si no, podría ser la última y se devuelve al hilo de control.
    fn discard(&mut self, sample: Arc<Sample>) {
        if self.holds(&sample) {
            drop(sample);
            return;
        }
        if let Err(rtrb::PushError::Full(garbage)) = self.garbage.push(Garbage::Sample(sample)) {
            // No debería ocurrir; antes filtrar memoria que liberarla en el callback.
            std::mem::forget(garbage);
        }
    }

    /// Devuelve un patrón entero al hilo de control: soltarlo aquí liberaría
    /// sus compases (memoria) en el callback.
    fn discard_pattern(&mut self, pattern: Pattern) {
        if let Err(rtrb::PushError::Full(garbage)) = self.garbage.push(Garbage::Pattern(pattern)) {
            std::mem::forget(garbage);
        }
    }

    /// Publica lo que da cada lane al empezar el trozo (para la vista):
    /// solo con lanes, y una vez más al quitarlas, para borrarlas. Un
    /// atómico por lane.
    fn publish_lanes(&mut self, lanes: &crate::lane::Lanes) {
        if lanes.is_empty() && !self.lanes_published {
            return;
        }
        self.lanes_published = !lanes.is_empty();
        let (origin_step, _) = self
            .playlist
            .as_ref()
            .map_or((0, 0), |p| (p.origin_step, p.origin_frame));
        let steps = self.transport.position_steps(self.sample_rate) - origin_step as f64;
        for index in 0..crate::lane::MAX_LANES {
            let live = lanes.get(index).map(|lane| crate::status::LaneLive {
                value: lane.value(steps),
                phase: lane.phase(steps).map(|p| p as f32),
            });
            self.status.set_lane(index, live);
        }
    }

    /// Devuelve una tabla de lanes al hilo de control.
    fn discard_lanes(&mut self, lanes: Box<crate::lane::Lanes>) {
        if let Err(rtrb::PushError::Full(garbage)) = self.garbage.push(Garbage::Lanes(lanes)) {
            std::mem::forget(garbage);
        }
    }

    /// Devuelve una tabla de mod sets al hilo de control.
    fn discard_mods(&mut self, table: Box<crate::modulation::ModTable>) {
        if let Err(rtrb::PushError::Full(garbage)) = self.garbage.push(Garbage::ModSets(table)) {
            std::mem::forget(garbage);
        }
    }

    /// Las tablas de mod sets anteriores que ya no usa ninguna voz vuelven
    /// al hilo de control.
    fn retire_mods(&mut self) {
        if !self.mods.has_old() {
            return;
        }
        let tracks = &self.tracks;
        let preview = (&self.preview, &self.preview_fading);
        let used = |generation: u32| {
            let voice = |v: &Option<Voice>| v.as_ref().is_some_and(|v| v.uses_mods(generation));
            tracks
                .iter()
                .any(|t| voice(&t.voice) || voice(&t.fading) || t.synth.uses_mods(generation))
                || voice(preview.0)
                || voice(preview.1)
        };
        let mut out: [Option<Box<crate::modulation::ModTable>>; crate::modulation::OLD_TABLES] =
            Default::default();
        let mut n = 0;
        self.mods.retire(used, |t| {
            out[n] = Some(t);
            n += 1;
        });
        for table in out.into_iter().flatten() {
            self.discard_mods(table);
        }
    }

    /// Devuelve un arreglo entero al hilo de control.
    fn discard_arrangement(&mut self, arrangement: Arrangement) {
        if let Err(rtrb::PushError::Full(garbage)) =
            self.garbage.push(Garbage::Arrangement(arrangement))
        {
            std::mem::forget(garbage);
        }
    }

    /// Al empezar un compás: entra el arreglo pendiente (seguir por la
    /// misma sección si sigue estando) o se avanza por la línea de tiempo;
    /// si cambia la sección, sus patrones pasan a las pistas y los de la
    /// anterior vuelven a su sitio en el arreglo. Publica la posición.
    fn advance_playlist(&mut self, bar: u64, global: u64, now: u64) {
        let bar_steps = self.transport.meter().steps as u64;
        let bar_frames = crate::sequencer::bar_frames_steps(
            bar_steps as usize,
            self.transport.bpm(),
            self.sample_rate,
        );
        if let Some(change) = self.pending_arrangement.take() {
            let old = self.playlist.take();
            let Some(new) = change else {
                // Sin arreglo: los patrones de las pistas son los del lote
                // (llegan como `pending`); los de la sección que sonaba, a la
                // basura con su arreglo.
                if let Some(old) = old {
                    self.discard_arrangement(old.arrangement);
                }
                self.status.set_section(None);
                return;
            };
            // Dónde seguir: lo que iba a sonar ahora en el arreglo anterior,
            // en el nuevo.
            let (place, kept, lost) = match &old {
                Some(old) if !old.restart => {
                    let next = old.next();
                    match resume(&old.arrangement, next, &new) {
                        Some(place) => {
                            let same = place == next && next.bar > 0;
                            (
                                place,
                                same.then_some((old.origin_step, old.origin_frame)),
                                false,
                            )
                        }
                        None => (Place { entry: 0, bar: 0 }, None, true),
                    }
                }
                // Al arrancar, donde se arrancó (el compás 0 con `Start`).
                _ if bar == self.transport.first_bar() => (new.place_at(bar), None, false),
                _ => (Place { entry: 0, bar: 0 }, None, false),
            };
            let (looping, origin) = match &old {
                Some(old) => (old.looping, kept),
                None => (false, None),
            };
            let back = place.bar as u64;
            let (origin_step, origin_frame) = origin.unwrap_or((
                global.saturating_sub(back * bar_steps),
                now.saturating_sub(back * bar_frames),
            ));
            let mut playlist = Playlist {
                current: new.timeline[place.entry].0,
                arrangement: new,
                place,
                origin_step,
                origin_frame,
                looping,
                jump: None,
                restart: false,
            };
            // Los patrones de la sección nueva, a las pistas; los que había
            // (del arreglo anterior), a la basura.
            for t in 0..MAX_TRACKS {
                let incoming = playlist.arrangement.sections[playlist.current].patterns[t].take();
                let outgoing = put_pattern(&mut self.tracks[t], incoming, self.sample_rate);
                if let Some(outgoing) = outgoing {
                    self.discard_pattern(outgoing);
                }
            }
            if let Some(old) = old {
                self.discard_arrangement(old.arrangement);
            }
            self.playlist = Some(playlist);
            self.status.set_lost(lost);
        } else if let Some(playlist) = &mut self.playlist {
            let restart = playlist.restart;
            let place = if restart {
                playlist.arrangement.place_at(bar)
            } else {
                playlist.next()
            };
            playlist.restart = false;
            playlist.jump = None;
            if place.bar == 0 || restart {
                // Al arrancar a media entrada, como si se hubiera llegado a
                // ella: su origen, los compases de antes.
                let back = place.bar as u64;
                playlist.origin_step = global.saturating_sub(back * bar_steps);
                playlist.origin_frame = now.saturating_sub(back * bar_frames);
            }
            playlist.place = place;
            let section = playlist.arrangement.timeline[place.entry].0;
            if section != playlist.current {
                let from = playlist.current;
                for t in 0..MAX_TRACKS {
                    let incoming = playlist.arrangement.sections[section].patterns[t].take();
                    let outgoing = put_pattern(&mut self.tracks[t], incoming, self.sample_rate);
                    playlist.arrangement.sections[from].patterns[t] = outgoing;
                }
                playlist.current = section;
            }
        }
        if let Some(playlist) = &self.playlist {
            self.status.set_section(Some((
                playlist.place.entry,
                playlist.place.bar,
                playlist.looping,
            )));
        }
    }

    fn holds(&self, sample: &Arc<Sample>) -> bool {
        let same = |other: &Arc<Sample>| Arc::ptr_eq(sample, other);
        let same_pattern = |p: &Option<Pattern>| p.as_ref().is_some_and(|p| same(&p.sample));
        self.tracks.iter().any(|t| {
            t.voice.as_ref().is_some_and(|v| same(&v.sample))
                || t.fading.as_ref().is_some_and(|v| same(&v.sample))
                || t.notes
                    .iter()
                    .chain(&t.tails)
                    .flatten()
                    .any(|n| same(&n.sample))
                || t.cloud.emission.as_ref().is_some_and(|e| same(&e.sample))
                || t.cloud.grains.iter().flatten().any(|g| same(&g.sample))
                || same_pattern(&t.pattern)
                || t.pending.as_ref().is_some_and(same_pattern)
                || t.staged.as_ref().is_some_and(same_pattern)
        }) || [
            self.playlist.as_ref().map(|p| &p.arrangement),
            self.pending_arrangement.as_ref().and_then(Option::as_ref),
            self.staged_arrangement.as_ref().and_then(Option::as_ref),
        ]
        .into_iter()
        .flatten()
        .flat_map(|a| a.sections.iter())
        .flat_map(|s| s.patterns.iter().flatten())
        .any(|p| same(&p.sample))
            || self.preview.as_ref().is_some_and(|v| same(&v.sample))
            || self
                .preview_fading
                .as_ref()
                .is_some_and(|v| same(&v.sample))
    }
}

/// Pone `new` como patrón de la pista (al empezar un compás) y devuelve
/// el que tenía. Lo que dependía del patrón anterior se ajusta: los
/// parámetros suavizados de un efecto de otro tipo, los subdisparos
/// pendientes, el volumen y los envíos si la pista está callada, y el
/// estado de los efectos.
fn put_pattern(track: &mut Track, new: Option<Pattern>, sample_rate: u32) -> Option<Pattern> {
    let old = std::mem::replace(&mut track.pattern, new);
    // Una nube en vivo con los parámetros del patrón que esperaba: ya
    // manda el que ha entrado.
    track.cloud.standby = None;
    // Un efecto de otro tipo en la ranura: su parámetro suavizado ya no
    // vale.
    for (i, mods) in track.mods.iter_mut().enumerate() {
        let kind = |p: &Option<Pattern>| {
            p.as_ref()
                .and_then(|p| p.fx[i])
                .map(|fx| std::mem::discriminant(&fx))
        };
        if kind(&old) != kind(&track.pattern) {
            *mods = [None; MAX_PARAMS];
        }
    }
    // Los disparos pendientes eran del patrón anterior (quizá de otro
    // sample): no se mezclan con el nuevo.
    track.retrig = None;
    // Si la pista está callada, el volumen nuevo entra ya, sin suavizado:
    // el primer golpe suena con él desde el principio.
    if !track.sounding() {
        track.gain = track.pattern.as_ref().map_or(1.0, |p| p.gain);
        track.pan = track.pattern.as_ref().map_or(0.0, |p| p.pan);
        track.sends = track.pattern.as_ref().map_or([0.0; BUSES], |p| p.sends);
    }
    for (i, state) in track.fx.iter_mut().enumerate() {
        let fx = track.pattern.as_ref().and_then(|p| p.fx[i]);
        *state = state.update(fx, sample_rate);
    }
    old
}

/// Dónde está la canción al empezar un trozo de mezcla.
pub(crate) struct Clock<'a> {
    pub steps: f64,
    pub seconds: f64,
    pub frames_per_step: f64,
    pub sample_rate: u32,
    /// Lo que miran las curvas en este trozo (las macros).
    pub env: CurveEnv<'a>,
    /// Lo que mandan los mandos MIDI en este trozo.
    pub knobs: crate::knob::KnobLive,
    /// Las tablas de mod sets (las voces buscan la suya).
    pub mods: &'a crate::modulation::ModTables,
}

/// Pasa `buf` por los efectos de la pista con sus parámetros movidos:
/// cada `MOD_BLOCK` frames calcula el destino de cada parámetro (la curva
/// de su automatización o, el corte del primer filtro, el del último
/// golpe con `~`), lo suaviza (~5 ms) y se lo pasa al efecto. Con `snap`
/// (la voz acaba de empezar desde el silencio), el primer valor entra ya.
/// Un parámetro que vuelve a su valor fijo deja de moverse.
fn modulate(
    track: &mut Track,
    buf: &mut [f32],
    clock: &Clock,
    snap: bool,
    own: usize,
    keys: &Keys,
) {
    let Some(pattern) = &track.pattern else {
        run_fx(
            &mut track.fx,
            &mut track.lines,
            buf,
            own,
            keys,
            0..buf.len(),
            &lfo_at(clock, 0),
        );
        return;
    };
    let first_filter = pattern
        .fx
        .iter()
        .position(|f| matches!(f, Some(Fx::Filter { .. })));
    let lock = track.lock.zip(first_filter).map(|(hz, slot)| (slot, hz));
    modulate_chain(
        &pattern.fx,
        &pattern.automation,
        lock,
        &mut track.fx,
        &mut track.lines,
        &mut track.mods,
        buf,
        clock,
        snap,
        own,
        keys,
    );
}

/// Pista que no es ninguna (un grupo, para el sidechain de sus efectos).
const NO_TRACK: usize = usize::MAX;

/// El volumen, el pan y los envíos de una pista o un grupo a `k` frames
/// del inicio del trozo: los fijos (`base`), o los de su curva.
fn mix_target(
    base: (f32, f32, [f32; BUSES]),
    curves: &MixCurves,
    clock: &Clock,
    k: usize,
    track: usize,
) -> (f32, f32, [f32; BUSES]) {
    let knobs = track < MAX_TRACKS && clock.knobs.on_mix(track);
    if curves.iter().all(Option::is_none) && !knobs {
        return base;
    }
    let steps = clock.steps + k as f64 / clock.frames_per_step;
    let seconds = clock.seconds + k as f64 / clock.sample_rate as f64;
    let at = |i: usize, fixed: f32| {
        let value = curves[i].map_or(fixed, |c| {
            c.value_in(steps, seconds, 0.0, &clock.env, false)
        });
        if knobs {
            let target = crate::knob::KnobTarget::Mix {
                track: track as u8,
                index: i as u8,
            };
            clock.knobs.apply(target, value, false)
        } else {
            value
        }
    };
    (
        at(MIX_GAIN, base.0),
        at(MIX_PAN, base.1),
        std::array::from_fn(|b| at(MIX_SEND + b, base.2[b])),
    )
}

/// Pasa `buf` por una cadena de efectos (la de una pista o un grupo) con
/// sus parámetros movidos, por bloques de `MOD_BLOCK` frames (ver
/// [`drive_block`]).
#[allow(clippy::too_many_arguments)]
fn modulate_chain(
    chain: &[Option<Fx>; MAX_FX],
    automation: &[Option<Automation>],
    lock: Option<(usize, f32)>,
    states: &mut [FxState; MAX_FX],
    lines: &mut Lines,
    mods: &mut [[Option<f32>; MAX_PARAMS]; MAX_FX],
    buf: &mut [f32],
    clock: &Clock,
    snap: bool,
    own: usize,
    keys: &Keys,
) {
    let rate = clock.sample_rate;
    let keep = (-(MOD_BLOCK as f32) / (GAIN_SMOOTHING_SECONDS * rate as f32)).exp();
    for (block, sub) in buf.chunks_mut(2 * MOD_BLOCK).enumerate() {
        let frames = (block * MOD_BLOCK) as f64;
        drive_block(
            chain,
            automation,
            lock,
            states,
            mods,
            clock.steps + frames / clock.frames_per_step,
            clock.seconds + frames / rate as f64,
            0.0,
            &clock.env,
            (own < MAX_TRACKS).then_some((&clock.knobs, own)),
            snap,
            snap && block == 0,
            keep,
            rate,
        );
        let from = block * 2 * MOD_BLOCK;
        let range = from..from + sub.len();
        run_fx(
            states,
            lines,
            sub,
            own,
            keys,
            range,
            &lfo_at(clock, block * MOD_BLOCK),
        );
    }
}

/// Un bloque de `MOD_BLOCK` frames de los parámetros movidos de una
/// cadena de efectos (la de una pista o la del corte de una voz): el
/// destino de cada uno (`lock`, el corte por paso `~` del efecto de esa
/// ranura; si no, su curva en `steps`/`seconds`), suavizado con `keep`
/// desde el valor anterior (`mods`), y se lo pasa al efecto. Con `snap`
/// (empieza desde el silencio), lo que no se movía arranca en su destino;
/// con `first`, el destino entra ya. Un parámetro que vuelve a su valor
/// fijo deja de moverse.
#[allow(clippy::too_many_arguments)]
pub(crate) fn drive_block(
    chain: &[Option<Fx>; MAX_FX],
    automation: &[Option<Automation>],
    lock: Option<(usize, f32)>,
    states: &mut [FxState; MAX_FX],
    mods: &mut [[Option<f32>; MAX_PARAMS]; MAX_FX],
    steps: f64,
    seconds: f64,
    origin: f64,
    env: &CurveEnv,
    knobs: Option<(&crate::knob::KnobLive, usize)>,
    snap: bool,
    first: bool,
    keep: f32,
    rate: u32,
) {
    for (slot, (state, mods)) in states.iter_mut().zip(mods.iter_mut()).enumerate() {
        let Some(fx) = chain[slot] else { continue };
        for (p, current) in mods.iter_mut().enumerate().take(fx.params().len()) {
            let (base, (_, _, log)) = (
                fx.param_value(p).unwrap_or(0.0),
                fx.param_range(p).unwrap_or((0.0, 1.0, false)),
            );
            let curve = automation
                .iter()
                .flatten()
                .find(|a| a.fx == slot && a.param == p);
            let lock = lock.filter(|&(s, _)| p == 0 && s == slot).map(|(_, hz)| hz);
            let mut target = match (lock, curve) {
                (Some(hz), _) => Some(hz),
                (None, Some(a)) => Some(a.curve.value_in(steps, seconds, origin, env, log)),
                (None, None) => None,
            };
            // Un mando MIDI encima (de la pista): manda según su peso.
            if let Some((knobs, track)) = knobs {
                let knob = crate::knob::KnobTarget::Fx {
                    track: track as u8,
                    slot: slot as u8,
                    param: p as u8,
                };
                if knobs.find(knob).is_some() {
                    target = Some(knobs.apply(knob, target.unwrap_or(base), log));
                }
            }
            if target.is_none() && current.is_none() {
                continue;
            }
            let goal = target.unwrap_or(base);
            let from = current.unwrap_or(if snap { goal } else { base });
            let next = if first {
                goal
            } else {
                mix(goal, from, keep, log)
            };
            // Sin nada que lo mueva y ya en su sitio: vuelve al fijo.
            if target.is_none() && (next - base).abs() <= 1e-4 * base.abs().max(1.0) {
                *current = None;
                state.set_param(p, base, rate);
            } else {
                *current = Some(next);
                state.set_param(p, next, rate);
            }
        }
    }
}

/// Pone a cero las muestras no finitas (NaN o infinito) de `buf` y dice
/// cuántas había. Las finitas no cambian: con entradas normales no hace
/// nada.
fn scrub(buf: &mut [f32]) -> u64 {
    let bad = buf.iter().filter(|x| !x.is_finite()).count();
    if bad > 0 {
        for x in buf.iter_mut().filter(|x| !x.is_finite()) {
            *x = 0.0;
        }
    }
    bad as u64
}

/// Copia la mezcla estéreo a la salida con `channels` canales: en mono se
/// promedia; con más de dos, los demás canales quedan en silencio.
fn write_out(master: &[f32], out: &mut [f32], channels: usize) {
    for (src, dst) in master
        .as_chunks::<2>()
        .0
        .iter()
        .zip(out.chunks_exact_mut(channels))
    {
        match dst {
            [mono] => *mono = 0.5 * (src[0] + src[1]),
            [l, r, rest @ ..] => {
                *l = src[0];
                *r = src[1];
                rest.fill(0.0);
            }
            [] => {}
        }
    }
}

#[cfg(test)]
mod nan_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::parse_steps;
    use crate::offline;

    /// Un lote leído a medias por el motor no se aplica aunque pase un
    /// cambio de compás: solo entra entero, tras `CommitBatch`.
    #[test]
    fn half_read_batch_is_not_applied_until_commit() {
        const RATE: u32 = 48_000;
        let bar = crate::bar_frames(120.0, RATE) as usize;
        let sample = Arc::new(Sample::from_interleaved(&vec![0.5; 4000], 1, RATE, RATE).unwrap());
        let slices = Slices::detect(&sample, 1);
        let every_step = parse_steps("1 1 1 1  1 1 1 1  1 1 1 1  1 1 1 1").unwrap();
        let pattern = || Pattern::from_steps(sample.clone(), &slices, every_step).unwrap();

        let (mut controller, mut engine) = new_engine(RATE);
        controller.start().unwrap();
        // Primera mitad del lote: el motor la lee y renderiza dos compases.
        controller.commands.push(Command::BeginBatch).ok().unwrap();
        let set = |track| Command::SetPattern {
            track,
            pattern: Some(pattern()),
        };
        controller.commands.push(set(0)).ok().unwrap();
        let silent = offline::render(&mut engine, 2 * bar, 2);
        assert!(silent.iter().all(|&s| s == 0.0), "se aplicó medio lote");

        // Segunda mitad y cierre: entra en el siguiente compás, entero.
        controller.commands.push(set(1)).ok().unwrap();
        controller.commands.push(Command::CommitBatch).ok().unwrap();
        let audio = offline::render(&mut engine, bar, 2);
        // Las dos pistas suenan a la vez: 0.5 + 0.5, por el limitador.
        assert_eq!(audio[2 * 200], soft_limit(1.0));
    }
}
