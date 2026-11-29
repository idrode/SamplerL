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
