//! El sintetizador FM: el seno determinista y portable.

use engine::synth::sin_cycles;

/// El seno propio frente a `f64::sin` en un millón de fases (también fuera
/// de [0, 1) y negativas): error acotado.
#[test]
fn the_portable_sine_matches_the_reference() {
    let mut worst = 0.0f64;
    for i in 0..1_000_000 {
        let x = (i as f64 / 1_000_000.0) * 6.0 - 3.0;
        let got = sin_cycles(x as f32) as f64;
        let want = (std::f64::consts::TAU * (x as f32) as f64).sin();
        worst = worst.max((got - want).abs());
    }
    println!("error máximo del seno: {worst:e}");
    assert!(worst < 3e-7, "error {worst:e}");
    assert_eq!(sin_cycles(0.0), 0.0);
    assert!((sin_cycles(0.25) - 1.0).abs() < 3e-7);
    assert!((sin_cycles(-0.25) + 1.0).abs() < 3e-7);
    // Simetrías exactas.
    for i in 0..1000 {
        let x = i as f32 / 997.0;
        assert_eq!(sin_cycles(-x), -sin_cycles(x));
        assert!(sin_cycles(x).abs() <= 1.0);
    }
}

/// La misma huella en todas las arquitecturas: solo sumas, productos y
/// `round` de IEEE 754 (sin `libm` ni `mul_add`), así que esta comprobación
/// vale en x86_64 y en ARM64 (a diferencia de las de `golden.rs`).
#[test]
fn the_portable_sine_is_bit_identical_everywhere() {
    let hash = (0..100_000).fold(0xcbf2_9ce4_8422_2325u64, |h, i| {
        let x = i as f32 * 0.000_731 - 20.0;
        sin_cycles(x)
            .to_bits()
            .to_le_bytes()
            .iter()
            .fold(h, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
    });
    println!("huella del seno: {hash:#x}");
    assert_eq!(hash, HASH);
}

const HASH: u64 = 0xdc2b_e3a7_3e2e_7de7;

use engine::synth::{self, HELD, NoteEvent, PARAM_COUNT, Patch, SynthCurves, fm};

const RATE: u32 = 48_000;
const NO_CURVES: SynthCurves = [None; PARAM_COUNT];

fn left(stereo: &[f32]) -> Vec<f32> {
    stereo.iter().step_by(2).copied().collect()
}

fn ms(ms: f32) -> usize {
    (ms / 1000.0 * RATE as f32) as usize
}

fn set(patch: &mut Patch, name: &str, value: f32) {
    fm::param(name)
        .unwrap_or_else(|| panic!("parámetro {name}"))
        .set(patch, value);
}

/// Dos operadores sostenidos (sin envolvente que cambie), el 2 modulando
/// al 1 con un índice de `beta` radianes y los ratios dados.
fn steady(beta: f32, carrier: f32, modulator: f32) -> Patch {
    let mut p = fm::patch(60.0);
    for op in ["1", "2"] {
        set(&mut p, &format!("a{op}"), 0.0);
        set(&mut p, &format!("s{op}"), 1.0);
    }
    set(&mut p, "ratio1", carrier);
    set(&mut p, "ratio2", modulator);
    set(&mut p, "nivel2", beta / fm::MAX_INDEX);
    p
}

fn render(patch: &Patch, notes: &[(usize, NoteEvent)], frames: usize) -> Vec<f32> {
    left(&synth::render(patch, &NO_CURVES, notes, frames, RATE))
}

fn held(note: f32) -> NoteEvent {
    NoteEvent::new(note, HELD)
}

/// Amplitud del seno de `hz` en `y` (DFT con ventana de Hann, normalizada
/// para que un seno de amplitud 1 dé 1).
fn amplitude(y: &[f32], hz: f64) -> f64 {
    let n = y.len() as f64;
    let (mut re, mut im, mut w_sum) = (0.0, 0.0, 0.0);
    for (i, &v) in y.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
        let a = std::f64::consts::TAU * hz * i as f64 / RATE as f64;
        re += w * v as f64 * a.cos();
        im += w * v as f64 * a.sin();
        w_sum += w;
    }
    2.0 * (re * re + im * im).sqrt() / w_sum
}

/// J_n(x) por su serie.
fn bessel(n: i32, x: f64) -> f64 {
    if n < 0 {
        return if n % 2 == 0 { 1.0 } else { -1.0 } * bessel(-n, x);
    }
    let mut sum = 0.0;
    let mut term = (x / 2.0).powi(n) / (1..=n).map(|k| k as f64).product::<f64>();
    for k in 0..40 {
        sum += term;
        term *= -(x / 2.0).powi(2) / ((k + 1) as f64 * (k + 1 + n) as f64);
    }
    sum
}

/// La nota cuyo periodo son 128 muestras exactas (375 Hz).
fn note_375() -> f32 {
    (69.0 + 12.0 * (375.0f64 / 440.0).log2()) as f32
}

#[test]
fn sidebands_follow_the_bessel_functions() {
    // sen(ωt + β sen ωt) = Σ J_n(β) sen((1+n)ωt): con 1:1, el armónico h
    // es J_{h−1}(β) + (−1)^h J_{h+1}(β) (las bandas negativas se pliegan).
    for beta in [0.5f64, 1.0, 2.0, 4.0] {
        let p = steady(beta as f32, 1.0, 1.0);
        let y = render(&p, &[(0, held(note_375()))], ms(400.0));
        let seg = &y[ms(100.0)..ms(100.0) + 128 * 100];
        let f0 = 375.0;
        let gain = fm::LEVEL_OUT as f64;
        for h in 1..=8 {
            let want = (bessel(h - 1, beta)
                + if h % 2 == 0 { 1.0 } else { -1.0 } * bessel(h + 1, beta))
            .abs();
            let got = amplitude(seg, f0 * h as f64) / gain;
            // Tolerancia: el 3 % (el paso bajo abierto y el paso alto de
            // 20 Hz apenas tocan) y 0,002 absoluto (la fuga de la ventana).
            assert!(
                (got - want).abs() < 0.03 * want + 0.002,
                "β = {beta}, armónico {h}: {got:.4}, Bessel {want:.4}"
            );
        }
    }
}

#[test]
fn with_one_to_one_the_fundamental_is_the_note() {
    for note in [48.0f32, 60.0, 69.0, 81.0] {
        let p = steady(1.0, 1.0, 1.0);
        let y = render(&p, &[(0, held(note))], ms(500.0));
        // Con β = 1 la fundamental es lo más fuerte (J0 − J2 = 0,65):
        // la amplitud en la nota supera a la de media octava arriba y abajo.
        let seg = &y[ms(100.0)..ms(450.0)];
        let f = 440.0 * ((note as f64 - 69.0) / 12.0).exp2();
        let at = amplitude(seg, f);
        assert!(at > 0.25, "nota {note}: {at}");
        for off in [0.7, 1.41, 1.5] {
            assert!(amplitude(seg, f * off) < 0.05 * at, "nota {note}, ×{off}");
        }
        // Y el periodo es el de la nota: la señal se repite cada periodo.
        let period = RATE as f64 / f;
        let k = period.round() as usize;
        if (period - k as f64).abs() < 0.01 {
            let diff = seg[..seg.len() - k]
                .iter()
                .zip(&seg[k..])
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(diff < 1e-3, "nota {note}: {diff}");
        }
    }
}

/// Energía fuera de los armónicos de `f0` (±3 bins), relativa a la total,
/// en dB (Blackman-Harris).
fn inharmonic_db(y: &[f32], f0: f64) -> f64 {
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
    let (mut off, mut total) = (1e-30, 1e-30);
    for (k, c) in buf[..n / 2].iter().enumerate().skip(1) {
        let f = k as f64 * bin;
        let e = c.norm_sqr();
        total += e;
        let h = (f / f0).round();
        if h < 1.0 || (f - h * f0).abs() > 3.0 * bin {
            off += e;
        }
    }
    10.0 * (off / total).log10()
}

#[test]
fn integer_ratios_are_harmonic_and_fractional_ones_are_not() {
    let f0 = 375.0;
    let seg = |p: &Patch| {
        let y = render(p, &[(0, held(note_375()))], ms(600.0));
        y[ms(100.0)..ms(100.0) + 16_384].to_vec()
    };
    for ratio in [1.0, 2.0, 3.0, 7.0] {
        let db = inharmonic_db(&seg(&steady(3.0, 1.0, ratio)), f0);
        assert!(
            db < -60.0,
            "ratio {ratio}: {db:.1} dB fuera de los armónicos"
        );
    }
    for ratio in [1.41, 3.5, 2.7] {
        let db = inharmonic_db(&seg(&steady(3.0, 1.0, ratio)), f0);
        assert!(
            db > -10.0,
            "ratio {ratio}: {db:.1} dB fuera de los armónicos"
        );
    }
}

#[test]
fn a_fixed_operator_does_not_follow_the_note() {
    // El modulador fijo en 1000 Hz: con la portadora a 0 (nivel1 0) no se
    // oye; probamos el fijo como portadora (el 1) sin modulación.
    let mut p = steady(0.0, 1.0, 1.0);
    set(&mut p, "fijo1", 1000.0);
    for note in [36.0, 60.0, 84.0] {
        let y = render(&p, &[(0, held(note))], ms(300.0));
        let seg = &y[ms(50.0)..ms(250.0)];
        let at = amplitude(seg, 1000.0) / fm::LEVEL_OUT as f64;
        assert!((at - 1.0).abs() < 0.02, "nota {note}: {at}");
    }
}

/// Centroide espectral (Hz) de `y`.
fn centroid(y: &[f32]) -> f64 {
    let (mut num, mut den) = (0.0, 1e-30);
    for h in 1..=40 {
        let a = amplitude(y, 375.0 * h as f64);
        num += a * 375.0 * h as f64;
        den += a;
    }
    num / den
}

#[test]
fn the_modulator_envelope_makes_the_tone_darker_in_time() {
    // El piano eléctrico: el índice cae con la envolvente del modulador.
    let mut p = steady(6.0, 1.0, 1.0);
    set(&mut p, "a2", 0.0);
    set(&mut p, "d2", 300.0);
    set(&mut p, "s2", 0.0);
    let y = render(&p, &[(0, held(note_375()))], ms(800.0));
    let at = |t: f32| centroid(&y[ms(t)..ms(t) + 2048]);
    let (early, mid, late) = (at(5.0), at(150.0), at(600.0));
    assert!(
        early > mid && mid > late,
        "{early:.0} > {mid:.0} > {late:.0}"
    );
    assert!(late < 450.0, "al final casi un seno: {late:.0} Hz");
}

#[test]
fn feedback_adds_harmonics_and_stays_bounded() {
    // La realimentación en el modulador (el 2), que modula con β = 1.
    let harmonics = |fb: f32| {
        let mut p = steady(1.0, 1.0, 1.0);
        set(&mut p, "fb", fb);
        let y = render(&p, &[(0, held(note_375()))], ms(400.0));
        let seg = &y[ms(100.0)..ms(100.0) + 128 * 100];
        assert!(seg.iter().all(|v| v.is_finite()));
        (4..=12)
            .map(|h| amplitude(seg, 375.0 * h as f64))
            .sum::<f64>()
    };
    let (none, some, full) = (harmonics(0.0), harmonics(0.5), harmonics(1.0));
    assert!(
        none < some && some < full,
        "{none:.4} < {some:.4} < {full:.4}"
    );
    // Al máximo con el índice al máximo: acotado, sin NaN, en un golpe
    // corto (impulso) y sostenido.
    let mut p = steady(fm::MAX_INDEX, 1.0, 1.0);
    set(&mut p, "fb", 1.0);
    for gate in [1u64, 60, HELD] {
        let y = render(&p, &[(0, NoteEvent::new(60.0, gate))], ms(1500.0));
        assert!(y.iter().all(|v| v.is_finite()));
        let peak = y.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak < 1.0, "pico {peak}");
    }
    // Sin notas, silencio exacto.
    assert!(render(&p, &[], ms(50.0)).iter().all(|&v| v == 0.0));
}

#[test]
fn extreme_settings_stay_finite_and_nothing_passes_nyquist() {
    for (r1, r2, fixed) in [
        (0.0625, 32.0, 0.0),
        (32.0, 32.0, 0.0),
        (1.0, 1.0, 20_000.0),
        (32.0, 0.0625, 19_000.0),
    ] {
        let mut p = steady(fm::MAX_INDEX, r1, r2);
        set(&mut p, "fb", 1.0);
        set(&mut p, "fijo2", fixed);
        for note in [0.0, 60.0, 127.0] {
            let y = render(&p, &[(0, held(note))], ms(200.0));
            assert!(
                y.iter().all(|v| v.is_finite()),
                "{r1} {r2} {fixed} nota {note}"
            );
            assert!(y.iter().fold(0.0f32, |m, v| m.max(v.abs())) < 1.0);
        }
    }
    // Una portadora por encima de Nyquist (ratio 32 sobre G9) se calla.
    let mut p = steady(0.0, 32.0, 1.0);
    set(&mut p, "nivel2", 0.0);
    let y = render(&p, &[(0, held(127.0))], ms(100.0));
    assert!(
        y.iter().all(|v| v.abs() < 1e-6),
        "se calla por encima de Nyquist"
    );
}
