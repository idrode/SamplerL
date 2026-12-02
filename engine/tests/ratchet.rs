//! Redobles con rampa (`xr8{vol=0.3..1,pitch=0..7}`): cada golpe cae en su
//! posición exacta del compás (aritmética entera, sin deriva) y toma su
//! parte de la rampa, del primero al último; sin rampa, el redoble suena
//! como siempre.

use std::sync::Arc;

use engine::ratchet::{Ramp, RampTarget};
use engine::synth::{self, perc};
use engine::{Pattern, Sample, Slices, Step, new_engine, offline};

const RATE: u32 = 48_000;
/// A 120 BPM, un paso son 6000 frames.
const STEP: usize = 6000;
/// El impulso, a esta distancia del principio del sample (para que ningún
/// fundido de entrada lo toque).
const AT: usize = 100;

/// Un sample que es un impulso de 0,5 en `AT`.
fn impulse() -> Arc<Sample> {
    let mut mono = vec![0.0f32; 4000];
    mono[AT] = 0.5;
    Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap())
}

fn render_steps(steps: Vec<Option<Step>>, synth: Option<synth::Patch>) -> Vec<f32> {
    let sample = impulse();
    let slices = Slices::grid(&sample, 1);
    let mut pattern = Pattern::from_steps(sample, &slices, steps).unwrap();
    if let Some(patch) = synth {
        pattern = pattern
            .with_synth(Some(patch), [None; synth::PARAM_COUNT])
            .unwrap();
    }
    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(120.0).unwrap();
    controller.set_track_pattern(0, Some(pattern)).unwrap();
    controller.start().unwrap();
    let out = offline::render(&mut engine, 2 * 16 * STEP, 2);
    out.iter().step_by(2).copied().collect()
}

/// Un compás con el paso 4 (desde 0) dado y el resto en silencio.
fn bar_with(step: Step) -> Vec<Option<Step>> {
    let mut steps = vec![None; 16];
    steps[4] = Some(step);
    steps
}

/// Dónde están los impulsos (muestras por encima de 0,01).
fn impulses(y: &[f32]) -> Vec<(usize, f32)> {
    y.iter()
        .enumerate()
        .filter(|(_, v)| v.abs() > 0.01)
        .map(|(i, &v)| (i, v))
        .collect()
}

#[test]
fn every_hit_of_a_ratchet_lands_on_its_exact_frame() {
    for n in [3u8, 4, 5, 7, 16] {
        let y = render_steps(
            bar_with(Step {
                retrig: n,
                ..Step::new(0)
            }),
            None,
        );
        let found: Vec<usize> = impulses(&y[..16 * STEP]).iter().map(|&(i, _)| i).collect();
        let start = 4 * STEP;
        let expected: Vec<usize> = (0..n as usize)
            .map(|k| start + (k * STEP * 2 + n as usize) / (2 * n as usize) + AT)
            .collect();
        assert_eq!(found, expected, "r{n}");
        // Y en el segundo compás, en el mismo sitio (sin deriva).
        let next: Vec<usize> = impulses(&y[16 * STEP..]).iter().map(|&(i, _)| i).collect();
        assert_eq!(next, expected, "r{n}, segundo compás");
    }
}

#[test]
fn a_volume_ramp_goes_from_the_first_hit_to_the_last() {
    let plain = impulses(
        &render_steps(
            bar_with(Step {
                retrig: 4,
                ..Step::new(0)
            }),
            None,
        )[..16 * STEP],
    );
    let ramp = Ramp {
        gain: Some((0.25, 1.0)),
        ..Ramp::default()
    };
    let step = Step {
        retrig: 4,
        ramp: Some(ramp),
        ..Step::new(0)
    };
    let ramped = impulses(&render_steps(bar_with(step), None)[..16 * STEP]);
    assert_eq!(ramped.len(), 4);
    for (k, (&(i, a), &(j, b))) in plain.iter().zip(&ramped).enumerate().take(4) {
        assert_eq!(i, j, "golpe {k}: otra posición");
        let expected = 0.25 + 0.75 * k as f32 / 3.0;
        assert!(
            (b / a - expected).abs() < 1e-4,
            "golpe {k}: {} y {expected}",
            b / a
        );
    }
}

#[test]
fn a_pitch_ramp_speeds_up_each_hit() {
    // Con el pitch del golpe, el impulso sale antes (se lee más deprisa).
    let ramp = Ramp {
        semitones: Some((0.0, 12.0)),
        ..Ramp::default()
    };
    let step = Step {
        retrig: 4,
        ramp: Some(ramp),
        ..Step::new(0)
    };
    let y = render_steps(bar_with(step), None);
    let start = 4 * STEP;
    for k in 0..4usize {
        let hit = start + k * STEP / 4;
        let rate = (k as f64 * 4.0 / 12.0).exp2();
        let window = &y[hit..hit + 2 * AT];
        let peak = window
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        let expected = AT as f64 / rate;
        assert!(
            (peak as f64 - expected).abs() <= 1.0,
            "golpe {k}: impulso en {peak}, esperado {expected:.1}"
        );
    }
}

#[test]
fn a_drum_parameter_ramp_changes_each_hit() {
    // Un charles con el decay del primer golpe al último de 10 a 200 ms:
    // la energía de la cola de cada golpe crece.
    let mut patch = synth::hat::patch(60.0);
    synth::hat::param_named("quality")
        .unwrap()
        .set(&mut patch, 1.0);
    let mut ramp = Ramp {
        target: RampTarget::Drum,
        ..Ramp::default()
    };
    ramp.put(synth::KICK_DECAY, 10.0, 200.0).unwrap();
    let step = Step {
        retrig: 4,
        ramp: Some(ramp),
        ..Step::new(0)
    };
    let y = render_steps(bar_with(step), Some(patch));
    let start = 4 * STEP;
    let part = STEP / 4;
    let tails: Vec<f32> = (0..4)
        .map(|k| {
            let from = start + k * part + part / 2;
            y[from..from + part / 2].iter().map(|v| v * v).sum()
        })
        .collect();
    assert!(
        tails.windows(2).all(|w| w[1] > 1.5 * w[0]) && tails[3] > 10.0 * tails[1],
        "colas {tails:?}"
    );
    // Lo que cambia el paso queda debajo: con el charles abierto y la
    // rampa del decay del cerrado, cada golpe sigue abierto.
    let note = perc::DrumNote {
        open: true,
        ..Default::default()
    };
    let step = Step {
        retrig: 2,
        ramp: Some(ramp),
        drum: Some(note),
        ..Step::new(0)
    };
    let sample = impulse();
    let slices = Slices::grid(&sample, 1);
    assert!(
        Pattern::from_steps(sample, &slices, bar_with(step))
            .unwrap()
            .with_synth(Some(patch), [None; synth::PARAM_COUNT])
            .is_ok()
    );
}

#[test]
fn a_ramp_needs_a_ratchet_and_its_ranges() {
    let sample = impulse();
    let slices = Slices::grid(&sample, 1);
    let ramp = Ramp {
        gain: Some((0.0, 1.0)),
        ..Ramp::default()
    };
    let alone = Step {
        ramp: Some(ramp),
        ..Step::new(0)
    };
    assert!(Pattern::from_steps(sample.clone(), &slices, bar_with(alone)).is_err());
    let loud = Step {
        retrig: 4,
        ramp: Some(Ramp {
            gain: Some((0.0, 5.0)),
            ..Ramp::default()
        }),
        ..Step::new(0)
    };
    assert!(Pattern::from_steps(sample.clone(), &slices, bar_with(loud)).is_err());
    // Parámetros del golpe en una pista de cortes: no.
    let mut params = Ramp::default();
    params.put(synth::KICK_DECAY, 10.0, 20.0).unwrap();
    let wrong = Step {
        retrig: 4,
        ramp: Some(params),
        ..Step::new(0)
    };
    assert!(Pattern::from_steps(sample, &slices, bar_with(wrong)).is_err());
}

#[test]
fn without_a_ramp_a_ratchet_sounds_as_before() {
    // Lo mismo con una rampa que no cambia nada: igual bit a bit.
    let plain = render_steps(
        bar_with(Step {
            retrig: 8,
            ..Step::new(0)
        }),
        None,
    );
    let flat = Step {
        retrig: 8,
        ramp: Some(Ramp {
            gain: Some((1.0, 1.0)),
            semitones: Some((0.0, 0.0)),
            ..Ramp::default()
        }),
        ..Step::new(0)
    };
    assert_eq!(plain, render_steps(bar_with(flat), None));
}
