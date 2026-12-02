//! Motor de audio del sampler. Independiente de la interfaz.

pub mod arrangement;
pub mod automation;
pub mod bpm;
pub mod bus;
pub mod deform;
pub mod device;
pub mod duck;
mod engine;
mod fx;
pub mod grain;
pub mod group;
pub mod instrument;
mod interp;
pub mod key;
pub mod knob;
pub mod lane;
mod limiter;
pub mod masking;
pub mod metronome;
pub mod modfx;
pub mod modulation;
pub mod notation;
pub mod offline;
mod output;
pub mod pitch;
pub mod ratchet;
mod sample;
mod sequencer;
mod shift;
mod slice;
mod slice_fx;
mod status;
pub mod stretch;
pub mod synth;
pub mod viz;

pub use arrangement::{Arrangement, MAX_ENTRIES, MAX_SECTIONS};
pub use automation::{
    Automation, Curve, CurveEnv, LfoRate, MAX_AUTOMATIONS, MAX_MACROS, MIX_GAIN, MIX_PAN,
    MIX_PARAMS, MIX_SEND, Macros, MixCurves,
};
pub use bpm::{BpmGuess, detect_bpm};
pub use bus::{Buses, DelayParams, Division, ReverbParams};
pub use deform::{MAX_WARP_POINTS, RenderKey, Warp};
pub use device::{
    AudioBackend, AudioDeviceInfo, AudioEvent, AudioOutput, CpalBackend, NULL_NAME, OutputInfo,
};
pub use engine::{
    Batch, Controller, DEFAULT_BEND_MS, DEFAULT_VOICE_LIMIT, Dur, Engine, Fit, HitShape,
    MAX_ATTACK_MS, MAX_BEND, MAX_BEND_MS, MAX_CHOKE, MAX_CROSSFADE_MS, MAX_DUR_BARS, MAX_DUR_MS,
    MAX_DUR_NOTE, MAX_FIT_STRETCH, MAX_RELEASE_MS, MAX_SLICE_BEND, MAX_START_BAR, MAX_TRACKS,
    MAX_VOICE_LIMIT, MidiNote, PlayMode, SHAPE_ATTACK, SHAPE_BEND, SHAPE_BEND_TIME,
    SHAPE_CROSSFADE, SHAPE_FORMANT, SHAPE_LENGTH, SHAPE_PAN, SHAPE_PARAMS, SHAPE_RELEASE,
    SendError, ShapeCurves, SliceShape, loop_seam_room, new_engine,
};
pub use fx::{
    ChorusParams, DEFAULT_Q, DuckCurve, DuckMode, DuckParams, DuckTap, DynEqParams, EQ_BANDS,
    EQ_DEFAULT_FREQS, EQ_DEFAULT_Q, EQ_FREQ_RANGE, EQ_GAIN_RANGE, EQ_Q_RANGE, EqBand, EqKind,
    FilterKind, FlangerParams, Fx, Lfo, LfoWave, MAX_FX, MAX_LEVEL, MAX_PARAMS, PhaserParams, Sync,
};
pub use grain::{GRAIN_PARAMS, Granular, Knob, MAX_GRAINS};
pub use group::{Group, Groups, MAX_GROUPS};
pub use instrument::{Adsr, Instrument, MAX_TUNE, MAX_VOICES};
pub use key::{KeyAnalysis, KeyGuess, LOW_CONFIDENCE, detect_key};
pub use knob::{GESTURES, KnobCurve, KnobLive, KnobMap, KnobTarget, Knobs, LiveQueue, MAX_KNOBS};
pub use lane::{
    Lane, LaneCurve, LaneMode, LanePoint, Lanes, MAX_LANE_POINTS, MAX_LANE_STEPS, MAX_LANES,
};
pub use limiter::{LIMIT_THRESHOLD, soft_limit};
pub use output::{NullOutput, Output, open_null_output, open_output};
pub use pitch::{NoteGuess, detect_mono, detect_note, detect_notes, note_name};
pub use sample::{ImportOptions, LoadError, MAX_SAMPLE_LEVEL, Repairs, SAMPLE_EXTENSIONS, Sample};
pub use sequencer::{
    DEFAULT_BPM, MAX_BPM, MAX_CHORD, MAX_CYCLE_BARS, MAX_DELAY, MAX_GAIN, MAX_RETRIG,
    MAX_SEMITONES, MAX_STEPS, MIN_BPM, Meter, Pattern, STEPS, Step, TempoRamp, bar_frames,
    bar_frames_steps, valid_bpm,
};
pub use shift::MAX_FORMANT;
pub use slice::{
    DEFAULT_MIN_GAP_SECONDS, DetectOptions, Detector, RangeError, Slices, nearest_zero_crossing,
    snap_frame,
};
pub use slice_fx::SliceFx;
pub use status::{Cursor, LaneLive, MAX_TAG, MasterStatus, SectionStatus, Status, TrackStatus};
pub use stretch::{MAX_STRETCH, MIN_STRETCH};
pub use viz::{STEREO_FRAMES, VIZ_CAPACITY, VIZ_MASTER, VIZ_SOURCES};
