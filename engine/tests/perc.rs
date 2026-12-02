//! La percusión sintética (`snare`, `hat`, `clap`): lo que se oye medido
//! por propiedades (frecuencias, caídas, espectro, choke, determinismo,
//! plegado) y valores extremos sin NaN.

use engine::synth::{self, NoteEvent, PARAM_COUNT, Patch, SongClock, Synth, SynthCurves};
use engine::synth::{clap, hat, perc, snare};

const RATE: u32 = 48_000;
const NO_CURVES: SynthCurves = [None; PARAM_COUNT];

fn left(stereo: &[f32]) -> Vec<f32> {
    stereo.iter().step_by(2).copied().collect()
}

fn ms(ms: f32) -> usize {
    (ms / 1000.0 * RATE as f32) as usize
}

fn hz(note: f32) -> f64 {
    440.0 * ((note as f64 - 69.0) / 12.0).exp2()
}

fn set(patch: &mut Patch, name: &str, value: f32) {
    let p = [&snare::PRESET, &hat::PRESET, &clap::PRESET]
        .into_iter()
        .filter(|p| match p.name {
            "snare" => patch.drum.unwrap().kind == perc::DrumKind::Snare,
            "hat" => patch.drum.unwrap().kind == perc::DrumKind::Hat,
            _ => patch.drum.unwrap().kind == perc::DrumKind::Clap,
        })
        .find_map(|p| p.param(name))
        .unwrap_or_else(|| panic!("parámetro {name}"));
    p.set(patch, value);
}

fn hit(pitch: f32) -> NoteEvent {
    NoteEvent::new(pitch, ms(60.0) as u64)
}

fn render(patch: &Patch, notes: &[(usize, NoteEvent)], frames: usize) -> Vec<f32> {
    left(&synth::render(patch, &NO_CURVES, notes, frames, RATE))
}

fn peak(y: &[f32]) -> f32 {
    y.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

/// El pico de una ventana de 2 ms alrededor de `at`.
fn window_peak(y: &[f32], at: usize) -> f32 {
    peak(&y[at.saturating_sub(ms(1.0))..(at + ms(1.0)).min(y.len())])
}

/// Lo más que salta la señal entre dos muestras seguidas en `range`.
fn max_step(y: &[f32], range: std::ops::Range<usize>) -> f32 {
    y[range.start.max(1)..range.end]
        .iter()
        .zip(&y[range.start.max(1) - 1..range.end - 1])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

/// El espectro de potencia (ventana de Blackman-Harris) de `y`, con la
/// frecuencia de cada bin.
fn spectrum(y: &[f32]) -> Vec<(f64, f64)> {
    use rustfft::{FftPlanner, num_complex::Complex};
    let n = y.len();
    let mut buf: Vec<Complex<f64>> = y
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = std::f64::consts::TAU * i as f64 / n as f64;
            let w =
                0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos();
            Complex::new(v as f64 * w, 0.0)
        })
        .collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut buf);
    let bin = RATE as f64 / n as f64;
    buf[..n / 2]
        .iter()
        .enumerate()
        .map(|(k, c)| (k as f64 * bin, c.norm_sqr()))
        .collect()
}

/// La energía (dB) del espectro entre `lo` y `hi` Hz.
fn band(s: &[(f64, f64)], lo: f64, hi: f64) -> f64 {
    let e: f64 = s
        .iter()
        .filter(|(f, _)| *f >= lo && *f < hi)
        .map(|(_, p)| p)
        .sum();
    10.0 * (e + 1e-30).log10()
}

/// El centroide del espectro (Hz).
fn centroid(s: &[(f64, f64)]) -> f64 {
    let (num, den) = s
        .iter()
        .fold((0.0, 1e-30), |(n, d), (f, p)| (n + f * p, d + p));
    num / den
}

/// Frecuencia media de los cruces por cero subiendo entre `from` y `to`.
fn frequency(y: &[f32], from: usize, to: usize) -> f64 {
    let ups: Vec<f64> = (from.max(1)..to)
        .filter(|&i| y[i - 1] < 0.0 && y[i] >= 0.0)
        .map(|i| i as f64 - 1.0 + (-y[i - 1] / (y[i] - y[i - 1])) as f64)
        .collect();
    assert!(ups.len() >= 2, "pocos cruces entre {from} y {to}");
    RATE as f64 * (ups.len() - 1) as f64 / (ups[ups.len() - 1] - ups[0])
}

fn snare() -> Patch {
    snare::patch(54.0)
}

fn hat() -> Patch {
    hat::patch(60.0)
}

fn clap() -> Patch {
    clap::patch(60.0)
}

/// Solo el cuerpo de la caja: sin chasquido, sin saturación ni
/// sobremuestreo (sin el retardo del diezmado).
fn body_only() -> Patch {
    let mut p = snare();
    set(&mut p, "snap", 0.0);
    set(&mut p, "drive", 0.0);
    set(&mut p, "quality", 1.0);
    p
}

// La familia ----------------------------------------------------------

#[test]
fn every_instrument_validates_sounds_and_ends() {
    for p in [snare(), hat(), clap()] {
        p.validate().unwrap();
        assert!(p.mono && p.drum.is_some() && p.kick.is_none());
        let y = render(&p, &[(0, hit(p.root))], ms(1500.0));
        let top = peak(&y);
        assert!((0.2..1.0).contains(&top), "{:?}: pico {top}", p.drum);
        assert!(peak(&y[ms(1400.0)..]) < 1e-4, "{:?}: no acaba", p.drum);
    }
}

#[test]
fn every_parameter_is_in_range_and_round_trips() {
    for preset in [&snare::PRESET, &hat::PRESET, &clap::PRESET] {
        let mut p = preset.patch(preset.root as f32);
        for param in preset.params {
            assert!(param.min <= param.default && param.default <= param.max);
            assert_eq!(param.get(&p), param.default, "{}", param.name);
            let mid = if param.name == "quality" {
                1.0
            } else {
                0.5 * (param.min + param.max)
            };
            param.set(&mut p, mid);
            assert_eq!(param.get(&p), mid, "{}", param.name);
        }
        p.validate().unwrap();
    }
}

#[test]
fn every_sound_validates_and_sounds() {
    let all = [
        (&snare::SOUNDS[..], snare()),
        (&hat::SOUNDS[..], hat()),
        (&clap::SOUNDS[..], clap()),
    ];
    for (sounds, base) in all {
        assert!(sounds.len() >= 4);
        for s in sounds {
            let mut p = base;
            s.apply(&mut p);
            p.root = s.root as f32;
            p.validate().unwrap();
            let y = render(&p, &[(0, hit(p.root))], ms(1500.0));
            let top = peak(&y);
            assert!((0.1..1.0).contains(&top), "{}: pico {top}", s.name);
            assert!(y.iter().all(|v| v.is_finite()));
        }
    }
}

#[test]
fn equal_hits_give_the_same_wave() {
    for mut p in [snare(), hat(), clap()] {
        p.seed = 11;
        let gap = ms(600.0);
        let y = render(&p, &[(0, hit(p.root)), (gap, hit(p.root))], 2 * gap);
        for i in ms(3.0)..gap - ms(5.0) {
            assert_eq!(y[i], y[gap + i], "{:?}, muestra {i}", p.drum);
        }
    }
}

#[test]
fn variation_changes_each_hit_with_the_same_sequence_every_run() {
    for mut p in [snare(), hat(), clap()] {
        set(&mut p, "variacion", 1.0);
        p.seed = 5;
        let gap = ms(600.0);
        let notes: Vec<(usize, NoteEvent)> = (0..3).map(|i| (i * gap, hit(p.root))).collect();
        let a = render(&p, &notes, 3 * gap);
        let b = render(&p, &notes, 3 * gap);
        assert_eq!(a, b, "{:?}: otra secuencia", p.drum);
        let differs = (ms(3.0)..gap - ms(5.0)).any(|i| (a[i] - a[gap + i]).abs() > 1e-4);
        assert!(differs, "{:?}: dos golpes iguales con variación", p.drum);
        // Con otra semilla, otra secuencia.
        p.seed = 6;
        let c = render(&p, &notes, 3 * gap);
        assert_ne!(a, c);
    }
}

#[test]
fn velocity_and_accent_scale_the_hit() {
    for p in [snare(), hat(), clap()] {
        let full = peak(&render(&p, &[(0, hit(p.root))], ms(300.0)));
        let soft = NoteEvent {
            gain: 0.5,
            ..hit(p.root)
        };
        let half = peak(&render(&p, &[(0, soft)], ms(300.0)));
        assert!(
            (half / full - 0.5).abs() < 0.02,
            "{:?}: {half} / {full}",
            p.drum
        );
        let accent = NoteEvent {
            accent: true,
            ..hit(p.root)
        };
        let loud = peak(&render(&p, &[(0, accent)], ms(300.0)));
        // Con saturación no es lineal: algo más fuerte, sin pasarse de 1,4.
        assert!(loud > 1.1 * full && loud < 1.45 * full, "{:?}", p.drum);
    }
}

#[test]
fn fast_retriggers_never_run_out_of_slots() {
    for p in [snare(), hat(), clap()] {
        let gap = ms(1.0);
        let notes: Vec<(usize, NoteEvent)> = (0..300).map(|i| (i * gap, hit(p.root))).collect();
        let y = render(&p, &notes, 300 * gap + ms(800.0));
        assert!(y.iter().all(|v| v.is_finite()));
        assert!(peak(&y) < 1.5, "{:?}", p.drum);
        let mut s = Synth::new(RATE);
        for _ in 0..5 {
            s.note_on(&p, hit(p.root));
        }
        assert_eq!(s.voices(), 1);
    }
}

#[test]
fn there_is_no_dc_after_the_drive() {
    for mut p in [snare(), hat(), clap()] {
        set(&mut p, "drive", 1.0);
        let gap = ms(100.0);
        let notes: Vec<(usize, NoteEvent)> = (0..20).map(|i| (i * gap, hit(p.root))).collect();
        let y = render(&p, &notes, 20 * gap);
        let mean = y.iter().map(|&v| v as f64).sum::<f64>() / y.len() as f64;
        let rms = (y.iter().map(|&v| (v as f64).powi(2)).sum::<f64>() / y.len() as f64).sqrt();
        assert!(
            mean.abs() < 0.01 * rms,
            "{:?}: media {mean}, rms {rms}",
            p.drum
        );
    }
}

#[test]
fn extreme_settings_stay_finite_and_bounded() {
    let all = [
        (snare(), &snare::PARAMS[..]),
        (hat(), &hat::PARAMS[..]),
        (clap(), &clap::PARAMS[..]),
    ];
    for (base, params) in all {
        for corner in 0..48u32 {
            let mut p = base;
            for (k, param) in params.iter().enumerate() {
                let pick = (corner.wrapping_mul(2_654_435_761) >> (k % 31)) & 1;
                let value = if param.name == "quality" {
                    1.0 + pick as f32
                } else if pick == 0 {
                    param.min
                } else {
                    param.max
                };
                param.set(&mut p, value);
            }
            p.validate().unwrap();
            for note in [0.0, p.root, 127.0] {
                let notes: Vec<(usize, NoteEvent)> = (0..4)
                    .map(|i| {
                        let drum = perc::DrumNote {
                            open: i % 2 == 0,
                            ..Default::default()
                        };
                        let ev = NoteEvent {
                            accent: i % 2 == 1,
                            slide: i == 2,
                            gain: 4.0,
                            drum,
                            ..hit(note)
                        };
                        (i * ms(3.0), ev)
                    })
                    .collect();
                let y = synth::render(&p, &NO_CURVES, &notes, ms(150.0), RATE);
                assert!(y.iter().all(|v| v.is_finite()), "{:?} {corner}", p.drum);
                // Con el volumen del paso a 4, accent y las resonancias al
                // máximo (o el charles en la nota 0 con el paso alto abajo del todo, las
                // cuadradas enteras), pica alto: acotado, y el limitador
                // del final lo para.
                assert!(peak(&y) < 48.0, "{:?} {corner}: pico {}", p.drum, peak(&y));
            }
        }
        // Sin golpes, silencio exacto.
        assert!(render(&base, &[], ms(50.0)).iter().all(|&v| v == 0.0));
    }
}

#[test]
fn the_state_stays_finite_in_the_engine_loop() {
    for p in [snare(), hat(), clap()] {
        let mut s = Synth::new(RATE);
        let clock = SongClock::stopped(RATE as f64 / 8.0, 2 * RATE as u64);
        let mut out = vec![0.0f32; 2 * 256];
        for i in 0..400 {
            if i % 3 == 0 {
                s.note_on(&p, hit(p.root + (i % 5) as f32));
            }
            out.fill(0.0);
            s.mix_into(&mut out, &p, &NO_CURVES, &clock);
            assert!(out.iter().all(|v| v.is_finite()));
            assert!(s.is_finite());
        }
    }
}

// La caja ---------------------------------------------------------------

#[test]
fn the_body_of_the_snare_sounds_at_its_note() {
    for note in [50.0f32, 54.0, 59.0] {
        let mut p = body_only();
        set(&mut p, "caida", 0.0);
        set(&mut p, "cuerpo2", 0.0);
        set(&mut p, "cuerpo_decay", 2000.0);
        let y = render(&p, &[(0, hit(note))], ms(400.0));
        let s = spectrum(&y[ms(20.0)..ms(20.0) + 8192]);
        let (f, _) = s
            .iter()
            .copied()
            .fold((0.0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        let bin = RATE as f64 / 8192.0;
        assert!(
            (f - hz(note)).abs() <= bin,
            "{note}: pico en {f}, nota {}",
            hz(note)
        );
        // Y por cruces por cero, más fino.
        let measured = frequency(&y, ms(20.0), ms(200.0));
        assert!((measured / hz(note) - 1.0).abs() < 0.005, "{measured}");
    }
}

#[test]
fn the_pitch_drop_lands_on_the_note_in_caida_t() {
    let mut p = body_only();
    set(&mut p, "caida", 12.0);
    set(&mut p, "caida_t", 40.0);
    set(&mut p, "cuerpo2", 0.0);
    set(&mut p, "cuerpo_decay", 2000.0);
    let note = 54.0;
    let y = render(&p, &[(0, hit(note))], ms(300.0));
    // Al principio, muy por encima; desde `caida_t`, la nota.
    let early = frequency(&y, 0, ms(8.0));
    assert!(early > 1.25 * hz(note), "al principio {early}");
    let late = frequency(&y, ms(42.0), ms(150.0));
    assert!((late / hz(note) - 1.0).abs() < 0.01, "tras caida_t {late}");
    // A mitad de camino sigue bajando.
    let mid = frequency(&y, ms(12.0), ms(28.0));
    assert!(mid > late * 1.01 && mid < early, "a mitad {mid}");
}

#[test]
fn the_snap_has_its_energy_above_the_filter_and_decays_in_snap_decay() {
    let mut p = snare();
    set(&mut p, "cuerpo", 0.0);
    set(&mut p, "drive", 0.0);
    set(&mut p, "quality", 1.0);
    set(&mut p, "tono_ruido", 0.0);
    set(&mut p, "snap_filtro", 4000.0);
    set(&mut p, "snap_decay", 200.0);
    let y = render(&p, &[(0, hit(54.0))], ms(400.0));
    let s = spectrum(&y[..8192]);
    let above = band(&s, 4000.0, 20_000.0);
    let below = band(&s, 20.0, 1000.0);
    assert!(
        above > below + 20.0,
        "arriba {above:.1} dB, abajo {below:.1}"
    );
    // -60 dB en snap_decay (el ruido en ventanas de 2 ms: ± unos dB).
    let top = peak(&y[..ms(5.0)]);
    let at = db(window_peak(&y, ms(200.0)) / top);
    assert!((-68.0..-50.0).contains(&at), "en snap_decay: {at:.1} dB");
    let half = db(window_peak(&y, ms(100.0)) / top);
    assert!((-36.0..-24.0).contains(&half), "a mitad: {half:.1} dB");
}

#[test]
fn ruido_moves_between_body_and_snap() {
    let energy_above = |mix: f32| {
        let mut p = snare();
        set(&mut p, "ruido", mix);
        let y = render(&p, &[(0, hit(54.0))], ms(200.0));
        band(&spectrum(&y[..8192]), 3000.0, 20_000.0)
    };
    assert!(energy_above(0.0) < energy_above(0.5) - 20.0);
    assert!(energy_above(1.0) > energy_above(0.5) - 1.0);
}

// El charles ------------------------------------------------------------

/// Un charles sostenido (para medir su espectro): `decay` largo y la
/// curva que se sostiene.
fn held_hat() -> Patch {
    let mut p = hat();
    set(&mut p, "decay", 2000.0);
    set(&mut p, "curva", 1.0);
    p
}

#[test]
fn the_hat_is_bright_with_little_below_hp() {
    let p = held_hat();
    let y = render(&p, &[(0, hit(60.0))], ms(500.0));
    let s = spectrum(&y[ms(20.0)..ms(20.0) + 8192]);
    let c = centroid(&s);
    assert!(c > 7000.0, "centroide {c:.0} Hz");
    let above = band(&s, 7000.0, 24_000.0);
    let below = band(&s, 20.0, 2000.0);
    assert!(below < above - 30.0, "arriba {above:.1}, abajo {below:.1}");
}

#[test]
fn metal_moves_the_centroid_up() {
    let measure = |metal: f32| {
        let mut p = held_hat();
        set(&mut p, "metal", metal);
        let y = render(&p, &[(0, hit(60.0))], ms(500.0));
        centroid(&spectrum(&y[ms(20.0)..ms(20.0) + 8192]))
    };
    let (low, mid, high) = (measure(0.5), measure(1.0), measure(2.0));
    assert!(low < mid && mid < high, "{low:.0} < {mid:.0} < {high:.0}");
}

#[test]
fn closed_decays_in_decay_and_open_in_decay_abierto() {
    let mut p = hat();
    set(&mut p, "decay", 60.0);
    set(&mut p, "decay_abierto", 500.0);
    set(&mut p, "drive", 0.0);
    set(&mut p, "quality", 1.0);
    let closed = render(&p, &[(0, hit(60.0))], ms(800.0));
    let mut open = hit(60.0);
    open.drum.open = true;
    let opened = render(&p, &[(0, open)], ms(800.0));
    for (y, decay) in [(&closed, 60.0), (&opened, 500.0)] {
        let top = peak(&y[..ms(5.0)]);
        let at = db(window_peak(y, ms(decay)) / top);
        assert!((-68.0..-50.0).contains(&at), "decay {decay}: {at:.1} dB");
        let half = db(window_peak(y, ms(decay / 2.0)) / top);
        assert!(
            (-36.0..-24.0).contains(&half),
            "decay {decay}, a mitad: {half:.1}"
        );
    }
}

#[test]
fn a_closed_hit_chokes_the_open_one_in_the_choke_time_without_a_click() {
    for choke in [1.0f32, 2.0] {
        let mut p = hat();
        set(&mut p, "choke", choke);
        set(&mut p, "decay_abierto", 1000.0);
        let mut open = hit(60.0);
        open.drum.open = true;
        let at = ms(100.0);
        let frames = ms(300.0);
        let a = render(&p, &[(0, open)], frames);
        let b = render(&p, &[(at, hit(60.0))], frames);
        let c = render(&p, &[(0, open), (at, hit(60.0))], frames);
        // Lo que queda del abierto en la mezcla: el abierto con el fundido
        // de `choke` ms (recto, de 1 a 0) y luego nada.
        let fade = ms(choke);
        for i in at..frames {
            let rest = c[i] - b[i];
            let k = 1.0 - (i - at) as f32 / fade as f32;
            let expected = if i - at < fade { a[i] * k } else { 0.0 };
            assert!(
                (rest - expected).abs() < 1e-5,
                "choke {choke}: muestra {}, {rest} y {expected}",
                i - at
            );
        }
        // Sin clics: lo que salta en la unión no pasa de lo que salta el
        // abierto solo más el cerrado solo.
        let union = max_step(&c, at - 2..at + fade + 2);
        let natural = max_step(&a, at - 2..at + fade + 2) + max_step(&b, at..at + fade + 2);
        assert!(union <= natural + 1e-4, "salto {union}, natural {natural}");
    }
}

#[test]
fn quality_2_folds_less_in_the_hat() {
    // Sin saturación: lo que no cae en un armónico impar de una de las
    // seis cuadradas es plegado.
    let folded = |quality: f32| {
        let mut p = held_hat();
        set(&mut p, "metal", 3.0);
        set(&mut p, "hp", 300.0);
        set(&mut p, "brillo", 1.0);
        set(&mut p, "quality", quality);
        let y = render(&p, &[(0, hit(60.0))], ms(600.0));
        let s = spectrum(&y[ms(100.0)..ms(100.0) + 16_384]);
        let bin = RATE as f64 / 16_384.0;
        let harmonic = |f: f64| {
            hat::METAL_HZ.iter().any(|&f0| {
                let f0 = f0 as f64 * 3.0;
                let h = (f / f0).round();
                h >= 1.0 && h as u64 % 2 == 1 && (f - h * f0).abs() <= 4.0 * bin
            })
        };
        let (alias, total) =
            s.iter()
                .filter(|(f, _)| *f > 200.0)
                .fold((1e-30, 1e-30), |(a, t), &(f, p)| {
                    if harmonic(f) {
                        (a, t + p)
                    } else {
                        (a + p, t + p)
                    }
                });
        10.0 * (alias / total).log10()
    };
    let (one, two) = (folded(1.0), folded(2.0));
    eprintln!("charles, plegado: {one:.1} dB con quality 1, {two:.1} con 2");
    assert!(two < one - 6.0, "plegado {one:.1} con 1, {two:.1} con 2");
    // Con mucha saturación, frente a lo mismo a 192 kHz (donde casi
    // nada se pliega): lo que sobra por debajo de 18 kHz es plegado.
    let spectrum_at = |quality: f32, rate: u32| {
        let mut p = held_hat();
        set(&mut p, "drive", 1.0);
        set(&mut p, "metal", 2.0);
        set(&mut p, "quality", quality);
        let frames = (rate as f32 * 0.6) as usize;
        let y = left(&synth::render(
            &p,
            &NO_CURVES,
            &[(0, hit(60.0))],
            frames,
            rate,
        ));
        // La misma duración (y la misma resolución, 2,9 Hz) a las dos
        // frecuencias.
        let n = 16_384 * (rate / RATE) as usize;
        let from = rate as usize / 10;
        let s = spectrum(&y[from..from + n]);
        let scale = (n as f64).powi(2);
        let bin = rate as f64 / n as f64;
        s.iter()
            .map(|&(k, p)| {
                (
                    k / RATE as f64 * bin * n as f64 / rate as f64 * RATE as f64 / bin,
                    p / scale,
                )
            })
            .collect::<Vec<_>>()
    };
    let reference = spectrum_at(2.0, 4 * RATE);
    let excess = |quality: f32| {
        let s = spectrum_at(quality, RATE);
        let (mut extra, mut total) = (1e-30, 1e-30);
        for (k, &(f, p)) in s.iter().enumerate() {
            if !(200.0..18_000.0).contains(&f) {
                continue;
            }
            let truth = reference[k].1;
            total += truth;
            if p > 4.0 * truth {
                extra += p - truth;
            }
        }
        10.0 * (extra / total).log10()
    };
    let (one, two) = (excess(1.0), excess(2.0));
    eprintln!("charles saturado, plegado frente a 192 kHz: {one:.1} dB con 1, {two:.1} con 2");
    assert!(two < one - 6.0, "{one:.1} con 1, {two:.1} con 2");
}

#[test]
fn metal_near_nyquist_is_silenced_not_folded() {
    // Todo arriba: las cuadradas por encima del 45 % del sobremuestreo
    // callan; lo que queda, finito.
    let mut p = held_hat();
    set(&mut p, "metal", 4.0);
    set(&mut p, "quality", 1.0);
    let y = render(&p, &[(0, hit(127.0))], ms(200.0));
    assert!(y.iter().all(|v| v.is_finite()));
    assert!(peak(&y) < 1e-3, "pico {}", peak(&y));
}

// Las palmas ------------------------------------------------------------

#[test]
fn the_clap_has_the_bursts_asked_for() {
    for bursts in [1u32, 3, 4, 6] {
        let mut p = clap();
        set(&mut p, "rafagas", bursts as f32);
        set(&mut p, "separacion", 10.0);
        set(&mut p, "drive", 0.0);
        set(&mut p, "quality", 1.0);
        let y = render(&p, &[(0, hit(60.0))], ms(400.0));
        // Cada ráfaga sube de golpe: el pico del primer ms tras su inicio
        // está muy por encima del del último ms antes.
        let rms = |a: usize, b: usize| {
            (y[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt()
        };
        let mut onsets = 0;
        for j in 1..8 {
            let at = j * ms(10.0);
            let jump = db(rms(at, at + ms(1.5)) / rms(at - ms(1.5), at));
            if jump > 8.0 {
                onsets += 1;
            }
        }
        assert_eq!(onsets + 1, bursts, "{bursts} ráfagas");
    }
}

#[test]
#[ignore]
fn cpu_cost_of_the_percussion() {
    // cargo test --release -p engine --test perc cpu_cost -- --ignored --nocapture
    use std::time::Instant;
    let seconds = 20;
    let frames = RATE as usize * seconds;
    let beat = (60.0 / 170.0 * RATE as f64) as usize;
    for quality in [1.0, 2.0] {
        for (name, mut p) in [("caja", snare()), ("charles", hat()), ("palmas", clap())] {
            set(&mut p, "quality", quality);
            set(&mut p, "drive", 0.5);
            for (what, every) in [
                ("negras", beat),
                ("semicorcheas", beat / 4),
                ("fusas", beat / 8),
            ] {
                let notes: Vec<_> = (0..frames / every)
                    .map(|i| (i * every, hit(p.root)))
                    .collect();
                let started = Instant::now();
                let out = synth::render(&p, &NO_CURVES, &notes, frames, RATE);
                let took = started.elapsed().as_secs_f64();
                assert!(out.iter().all(|v| v.is_finite()));
                println!(
                    "{name}, quality {quality}, {what} a 170: {:.2} % de un núcleo",
                    100.0 * took / seconds as f64
                );
            }
            // Golpes enteros, uno tras otro.
            let hits = 200;
            let len = ms(300.0);
            let notes: Vec<_> = (0..hits).map(|i| (i * len, hit(p.root))).collect();
            let started = Instant::now();
            let _ = synth::render(&p, &NO_CURVES, &notes, hits * len, RATE);
            let per_hit = started.elapsed().as_secs_f64() / hits as f64;
            println!(
                "{name}, quality {quality}: {:.0} µs por golpe de 0,3 s",
                1e6 * per_hit
            );
        }
    }
}
