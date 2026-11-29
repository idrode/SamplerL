//! El bombo (`kick`): voz mono con choke en otra ranura (sin clics en la
//! unión), golpes iguales con la misma onda, slide que liga, el gate del
//! patrón que no corta el golpe y la tecla soltada que acaba la cola.

use engine::synth::{
    self, CLICK, DRIVE, HELD, KICK_DECAY, NoteEvent, PARAM_COUNT, Patch, SWEEP, SongClock, Synth,
    SynthCurves, TAIL, kick,
};

const RATE: u32 = 48_000;
const NO_CURVES: SynthCurves = [None; PARAM_COUNT];

fn left(stereo: &[f32]) -> Vec<f32> {
    stereo.iter().step_by(2).copied().collect()
}

fn ms(ms: f32) -> usize {
    (ms / 1000.0 * RATE as f32) as usize
}

/// El bombo por defecto en G1.
fn kick() -> Patch {
    kick::patch(31.0)
}

fn set(patch: &mut Patch, name: &str, value: f32) {
    kick::param(name)
        .expect("parámetro del bombo")
        .set(patch, value);
}

/// Un seno solo: sin barrido, sin click, sin saturación.
fn plain() -> Patch {
    let mut p = kick();
    set(&mut p, "sweep", 49.0);
    set(&mut p, "click", 0.0);
    set(&mut p, "drive", 0.0);
    p
}

fn hit(pitch: f32) -> NoteEvent {
    NoteEvent::new(pitch, ms(60.0) as u64)
}

fn render(patch: &Patch, notes: &[(usize, NoteEvent)], frames: usize) -> Vec<f32> {
    left(&synth::render(patch, &NO_CURVES, notes, frames, RATE))
}

/// Lo más que salta la señal entre dos muestras seguidas en `range`.
fn max_step(y: &[f32], range: std::ops::Range<usize>) -> f32 {
    y[range.start.max(1)..range.end]
        .iter()
        .zip(&y[range.start.max(1) - 1..range.end - 1])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

#[test]
fn the_kick_patch_validates_and_sounds() {
    let p = kick();
    p.validate().unwrap();
    assert!(p.mono && p.kick.is_some() && p.analog.is_none());
    let y = render(&p, &[(0, hit(31.0))], ms(500.0));
    let peak = y.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!((0.3..1.0).contains(&peak), "pico {peak}");
    // Acaba solo: al final, silencio.
    let tail = y[ms(450.0)..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(tail < 1e-3, "cola {tail}");
}

#[test]
fn every_parameter_of_the_preset_is_in_range_and_round_trips() {
    let mut p = kick();
    for param in kick::PARAMS.iter() {
        assert!(param.min <= param.default && param.default <= param.max);
        assert_eq!(param.get(&p), param.default, "{}", param.name);
        let mid = 0.5 * (param.min + param.max);
        let mid = if matches!(param.name, "quality") {
            mid.round()
        } else {
            mid
        };
        param.set(&mut p, mid);
        assert!((param.get(&p) - mid).abs() < 1e-3, "{}", param.name);
    }
    p.validate().unwrap();
    let mut bad = kick();
    bad.kick.as_mut().unwrap().phase = 400.0;
    assert!(bad.validate().is_err());
    let mut bad = kick();
    bad.kick.as_mut().unwrap().choke_ms = 0.0;
    assert!(bad.validate().is_err());
    let mut bad = kick();
    bad.mono = false;
    assert!(bad.validate().is_err());
}

#[test]
fn equal_hits_give_the_same_wave() {
    let mut p = kick();
    p.seed = 3;
    let gap = ms(400.0);
    let y = render(&p, &[(0, hit(31.0)), (gap, hit(31.0))], 2 * gap);
    // El segundo corta al primero (ya casi callado): desde el fundido
    // del choke, la misma onda que el primero, también el click.
    let from = ms(5.0);
    for i in from..gap - ms(5.0) {
        assert!(
            (y[i] - y[gap + i]).abs() < 1e-6,
            "muestra {i}: {} y {}",
            y[i],
            y[gap + i]
        );
    }
}

#[test]
fn a_new_hit_chokes_the_old_one_without_a_click() {
    let p = plain();
    // Un golpe largo y otro encima a mitad del primer ciclo (el seno arriba).
    let at = ms(5.0);
    let y = render(&p, &[(0, hit(31.0)), (at, hit(31.0))], ms(60.0));
    // En la unión (el fundido del viejo y el ataque del nuevo), los saltos
    // no pasan de lo que salta un seno de 49 Hz a esta amplitud.
    let natural = std::f32::consts::TAU * 49.0 / RATE as f32;
    let jump = max_step(&y, at - 2..at + ms(3.0));
    assert!(jump < 4.0 * natural, "salto {jump} (natural {natural})");
    // Y solo cuenta una voz.
    let mut s = Synth::new(RATE);
    s.note_on(&p, hit(31.0));
    s.note_on(&p, hit(31.0));
    assert_eq!(s.voices(), 1);
    assert!(s.is_active());
}

#[test]
fn fast_retriggers_never_run_out_of_slots() {
    let p = kick();
    let gap = ms(2.0);
    let notes: Vec<(usize, NoteEvent)> = (0..200).map(|i| (i * gap, hit(31.0))).collect();
    let y = render(&p, &notes, 200 * gap + ms(400.0));
    assert!(y.iter().all(|v| v.is_finite()));
    let peak = y.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak < 1.5, "pico {peak}");
}

#[test]
fn a_slide_ties_the_hit_without_attacking_again() {
    let p = plain();
    let at = ms(100.0);
    let slide = NoteEvent {
        slide: true,
        ..hit(43.0)
    };
    let tied = render(&p, &[(0, hit(31.0)), (at, slide)], ms(200.0));
    let single = render(&p, &[(0, hit(31.0))], ms(200.0));
    // Hasta el slide, lo mismo; en él, sin salto (la fase sigue).
    assert_eq!(tied[..at], single[..at]);
    let natural = std::f32::consts::TAU * 98.0 / RATE as f32;
    assert!(max_step(&tied, at - 1..at + ms(2.0)) < 2.0 * natural);
    // Y luego suena más agudo (cruza más veces el cero).
    let crossings = |y: &[f32]| y.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!(crossings(&tied[at + ms(60.0)..]) > crossings(&single[at + ms(60.0)..]));
}

#[test]
fn the_pattern_gate_does_not_cut_the_hit() {
    let mut p = plain();
    set(&mut p, "decay", 400.0);
    let short = render(&p, &[(0, NoteEvent::new(31.0, 10))], ms(300.0));
    let held = render(&p, &[(0, NoteEvent::new(31.0, HELD))], ms(300.0));
    assert_eq!(short, held, "el gate no cambia nada");
    assert!(short[ms(150.0)..].iter().any(|v| v.abs() > 0.01));
}

#[test]
fn releasing_a_live_key_ends_the_tail() {
    let mut p = plain();
    set(&mut p, "tail", 2000.0);
    set(&mut p, "decay", 100.0);
    let clock = SongClock::stopped(RATE as f64 / 8.0, 2 * RATE as u64);
    let level_at = |release: Option<usize>| {
        let mut s = Synth::new(RATE);
        s.note_on(
            &p,
            NoteEvent {
                key: Some(36),
                ..NoteEvent::new(31.0, HELD)
            },
        );
        let mut out = vec![0.0f32; 2 * ms(600.0)];
        let split = release.unwrap_or(out.len() / 2);
        let (a, b) = out.split_at_mut(2 * split);
        s.mix_into(a, &p, &NO_CURVES, &clock);
        if release.is_some() {
            s.note_off(&p, 36);
        }
        s.mix_into(b, &p, &NO_CURVES, &clock);
        let y = left(&out);
        y[ms(500.0)..].iter().fold(0.0f32, |m, v| m.max(v.abs()))
    };
    assert!(level_at(None) > 0.3, "con la cola, sigue entero");
    assert!(level_at(Some(ms(100.0))) < 1e-3, "soltada, cae");
}

#[test]
fn the_core_params_of_the_kick_are_in_the_table() {
    for (k, name) in [
        (SWEEP, "sweep"),
        (KICK_DECAY, "decay"),
        (TAIL, "tail"),
        (CLICK, "click"),
        (DRIVE, "drive"),
    ] {
        assert_eq!(synth::PARAMS[k].name, name);
    }
}

/// Las subidas por el cero de `y` (con interpolación lineal), en frames.
fn rising(y: &[f32]) -> Vec<f64> {
    y.windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
        .map(|(i, w)| i as f64 + (-w[0] / (w[1] - w[0])) as f64)
        .collect()
}

/// La frecuencia media entre `from` y `to` (frames), por los cruces.
fn frequency(y: &[f32], from: usize, to: usize) -> f64 {
    let c = rising(&y[from..to]);
    let periods = (c.len() - 1) as f64;
    periods * RATE as f64 / (c[c.len() - 1] - c[0])
}

fn hz(note: f32) -> f64 {
    440.0 * ((note as f64 - 69.0) / 12.0).exp2()
}

#[test]
fn the_final_frequency_is_the_note() {
    for note in [31.0, 36.0, 43.0, 24.0] {
        let mut p = kick();
        set(&mut p, "decay", 1500.0);
        set(&mut p, "click", 0.0);
        set(&mut p, "drive", 0.0);
        let y = render(&p, &[(0, hit(note))], ms(700.0));
        let f = frequency(&y, ms(150.0), ms(650.0));
        let cents = 1200.0 * (f / hz(note)).log2();
        assert!(
            cents.abs() < 3.0,
            "nota {note}: {f:.2} Hz ({cents:+.1} cents)"
        );
    }
}

#[test]
fn the_sweep_starts_at_sweep_and_lands_on_the_note_in_sweep_t() {
    // Recto (curva 0) y largo: la frecuencia de cada periodo sigue la recta
    // de 400 Hz a la nota en 200 ms; después, la nota.
    let mut p = plain();
    set(&mut p, "sweep", 400.0);
    set(&mut p, "sweep_t", 200.0);
    set(&mut p, "sweep_curve", 0.0);
    set(&mut p, "decay", 2000.0);
    let y = render(&p, &[(0, hit(31.0))], ms(500.0));
    let end = hz(31.0);
    let c = rising(&y);
    let expected = |t: f64| {
        let u = (t / 0.2).min(1.0);
        end + (400.0 - end) * (1.0 - u)
    };
    for w in c.windows(2) {
        let mid = 0.5 * (w[0] + w[1]) / RATE as f64;
        let f = RATE as f64 / (w[1] - w[0]);
        let want = expected(mid);
        assert!(
            (f / want - 1.0).abs() < 0.03,
            "a {:.1} ms: {f:.1} Hz, se esperaba {want:.1}",
            1000.0 * mid
        );
    }
    // El primer periodo, cerca de `sweep`.
    let first = RATE as f64 / (c[1] - c[0]);
    assert!(first > 350.0, "empieza en {first:.0} Hz");
    // Con la curva, cae antes (a mitad del barrido ya está más abajo).
    let mut curved = p;
    set(&mut curved, "sweep_curve", 1.0);
    let z = render(&curved, &[(0, hit(31.0))], ms(500.0));
    let half = frequency(&z, ms(80.0), ms(120.0));
    assert!(
        half < expected(0.1) * 0.7,
        "con curva, a 100 ms: {half:.0} Hz"
    );
    // Y en los dos, al acabar, la nota.
    for y in [&y, &z] {
        let f = frequency(y, ms(220.0), ms(480.0));
        assert!((f / end - 1.0).abs() < 0.003, "al final {f:.2} Hz");
    }
}

#[test]
fn sweep_equal_to_the_note_is_a_plain_sine() {
    let mut p = plain();
    set(&mut p, "sweep", hz(31.0) as f32);
    set(&mut p, "sweep_t", 1.0);
    let y = render(&p, &[(0, hit(31.0))], ms(300.0));
    assert!(y.iter().all(|v| v.is_finite()));
    let f = frequency(&y, ms(5.0), ms(250.0));
    assert!((f / hz(31.0) - 1.0).abs() < 0.002, "{f:.2} Hz");
}

/// El pico de |y| en `[at, at + 25 ms)` (más de un periodo de la nota).
fn window_peak(y: &[f32], at: usize) -> f32 {
    y[at..at + ms(25.0)]
        .iter()
        .fold(0.0f32, |m, v| m.max(v.abs()))
}

fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

#[test]
fn the_decay_falls_60_db_in_its_time() {
    for decay in [80.0, 320.0, 1200.0] {
        let mut p = plain();
        set(&mut p, "decay", decay);
        let y = render(&p, &[(0, hit(31.0))], ms(decay + 200.0));
        let start = window_peak(&y, 0);
        let at = window_peak(&y, ms(decay));
        let fall = db(at) - db(start);
        assert!(
            (-62.0..-55.0).contains(&fall),
            "decay {decay} ms: {fall:.1} dB"
        );
        // A mitad de camino, la mitad en dB (exponencial pura).
        let half = db(window_peak(&y, ms(decay / 2.0))) - db(start);
        assert!(
            (-33.0..-26.0).contains(&half),
            "decay {decay}: {half:.1} dB"
        );
    }
}

#[test]
fn the_tail_holds_the_level_before_the_decay() {
    let mut p = plain();
    set(&mut p, "decay", 100.0);
    set(&mut p, "tail", 150.0);
    let y = render(&p, &[(0, hit(31.0))], ms(400.0));
    let start = window_peak(&y, 0);
    let held = window_peak(&y, ms(120.0));
    assert!(
        db(held) - db(start) > -0.5,
        "sostenido: {}",
        db(held) - db(start)
    );
    let after = window_peak(&y, ms(250.0));
    assert!(db(after) - db(start) < -55.0);
}

#[test]
fn every_hit_starts_at_its_phase() {
    let start = |phase: f32| {
        let mut p = plain();
        set(&mut p, "phase", phase);
        let y = render(&p, &[(0, hit(31.0))], ms(10.0));
        (y[0], y[ms(0.5)])
    };
    let (first, early) = start(0.0);
    assert_eq!(first, 0.0);
    // A 0,5 ms, el seno de 49 Hz apenas ha subido (sen 9° ≈ 0,15).
    assert!((0.0..0.12).contains(&early), "en el cero: {early}");
    let (_, early) = start(90.0);
    assert!(early > 0.4, "en el pico: {early}");
    let (_, early) = start(270.0);
    assert!(early < -0.4, "abajo: {early}");
}

#[test]
fn body_adds_odd_harmonics_and_stays_in_phase() {
    let third = |body: f32| {
        let mut p = plain();
        set(&mut p, "body", body);
        set(&mut p, "decay", 2000.0);
        let y = render(&p, &[(0, hit(31.0))], ms(400.0));
        // La tercera armónica (147 Hz) en un trozo de la cola, por DFT.
        let seg = &y[ms(100.0)..ms(300.0)];
        let f = 3.0 * hz(31.0);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        let n = seg.len() as f64;
        for (i, v) in seg.iter().enumerate() {
            let a = std::f64::consts::TAU * f * i as f64 / RATE as f64;
            let hann = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
            re += hann * *v as f64 * a.cos();
            im += hann * *v as f64 * a.sin();
        }
        ((re * re + im * im).sqrt() / seg.len() as f64, y[0])
    };
    let (clean, first) = third(0.0);
    let (bodied, first_bodied) = third(1.0);
    assert!(bodied > 20.0 * clean, "{bodied} frente a {clean}");
    assert_eq!(first, 0.0);
    assert!(first_bodied.abs() < 1e-6, "en fase: {first_bodied}");
}

#[test]
fn velocity_and_accent_scale_the_hit() {
    let p = plain();
    let peak = |ev: NoteEvent| {
        let y = render(&p, &[(0, ev)], ms(100.0));
        y.iter().fold(0.0f32, |m, v| m.max(v.abs()))
    };
    let full = peak(hit(31.0));
    let soft = peak(NoteEvent {
        gain: 0.5,
        ..hit(31.0)
    });
    let accent = peak(NoteEvent {
        accent: true,
        ..hit(31.0)
    });
    assert!((soft / full - 0.5).abs() < 1e-3);
    assert!((accent / full - 1.4).abs() < 1e-3);
}
