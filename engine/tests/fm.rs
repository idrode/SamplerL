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

/// Energía fuera de los armónicos de `f0` (±5 bins: el lóbulo principal de
/// Blackman-Harris mide ±4), relativa a la total, en dB.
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
        if h < 1.0 || (f - h * f0).abs() > 5.0 * bin {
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

fn peak(y: &[f32]) -> f32 {
    y.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

#[test]
fn velocity_and_key_tracking_scale_the_level_as_defined() {
    let p = steady(0.0, 1.0, 1.0);
    let at = |p: &Patch, ev: NoteEvent| peak(&render(p, &[(0, ev)], ms(200.0))[ms(50.0)..]);
    let full = at(&p, held(60.0));
    let half = at(
        &p,
        NoteEvent {
            gain: 0.5,
            ..held(60.0)
        },
    );
    assert!((half / full - 0.5).abs() < 0.01, "vel 1: {}", half / full);
    let mut deaf = p;
    set(&mut deaf, "vel1", 0.0);
    let half = at(
        &deaf,
        NoteEvent {
            gain: 0.5,
            ..held(60.0)
        },
    );
    assert!((half / full - 1.0).abs() < 0.01, "vel 0: {}", half / full);
    let mut some = p;
    set(&mut some, "vel1", 0.5);
    let half = at(
        &some,
        NoteEvent {
            gain: 0.5,
            ..held(60.0)
        },
    );
    assert!(
        (half / full - 0.75).abs() < 0.01,
        "vel 0,5: {}",
        half / full
    );
    // Teclado: con 1, una octava por encima de C4 suena a la mitad; una por
    // debajo, al doble (con el nivel 0,4 para no pasar del máximo).
    let mut keyed = p;
    set(&mut keyed, "tecla1", 1.0);
    set(&mut keyed, "nivel1", 0.4);
    let c4 = at(&keyed, held(60.0));
    assert!((at(&keyed, held(72.0)) / c4 - 0.5).abs() < 0.01);
    assert!((at(&keyed, held(48.0)) / c4 - 2.0).abs() < 0.02);
    // En un modulador, la velocidad cambia el brillo, no el volumen.
    let mut bright = steady(4.0, 1.0, 1.0);
    set(&mut bright, "vel1", 0.0);
    set(&mut bright, "vel2", 1.0);
    let c = |gain: f32| {
        let y = render(
            &bright,
            &[(
                0,
                NoteEvent {
                    gain,
                    ..held(note_375())
                },
            )],
            ms(300.0),
        );
        centroid(&y[ms(100.0)..ms(100.0) + 4096])
    };
    assert!(c(1.0) > c(0.3) * 1.3, "{} frente a {}", c(1.0), c(0.3));
}

#[test]
fn the_oldest_voice_is_stolen() {
    let mut p = steady(0.0, 1.0, 1.0);
    set(&mut p, "voices", 2.0);
    // Tres notas sostenidas a 300, 500 y 700 Hz: con dos voces, la primera
    // se va (con el fundido de robo) al llegar la tercera.
    let note = |hz: f64| (69.0 + 12.0 * (hz / 440.0).log2()) as f32;
    let notes = [
        (0, held(note(300.0))),
        (ms(50.0), held(note(500.0))),
        (ms(100.0), held(note(700.0))),
    ];
    let y = render(&p, &notes, ms(300.0));
    let seg = &y[ms(150.0)..ms(290.0)];
    assert!(amplitude(seg, 300.0) < 0.01, "la más antigua se ha ido");
    assert!(amplitude(seg, 500.0) > 0.3 && amplitude(seg, 700.0) > 0.3);
    let mut s = synth::Synth::new(RATE);
    for (_, ev) in notes {
        s.note_on(&p, ev);
    }
    assert_eq!(s.voices(), 2);
    // Y con ocho, ocho a la vez.
    let p8 = steady(0.0, 1.0, 1.0);
    let mut s = synth::Synth::new(RATE);
    for k in 0..12 {
        s.note_on(&p8, held(48.0 + k as f32));
    }
    assert_eq!(s.voices(), 8);
}

#[test]
fn a_tied_note_glides_and_the_vibrato_waits() {
    let mut p = steady(0.0, 1.0, 1.0);
    set(&mut p, "voices", 1.0);
    set(&mut p, "glide", 200.0);
    let slide = NoteEvent {
        slide: true,
        ..held(72.0)
    };
    let y = render(&p, &[(0, held(60.0)), (ms(100.0), slide)], ms(500.0));
    let f = |from: f32| {
        let seg = &y[ms(from)..ms(from + 30.0)];
        let c = seg.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        c as f32 / 0.03
    };
    let (start, mid, end) = (f(50.0), f(150.0), f(450.0));
    assert!((start - 261.6).abs() < 40.0, "{start}");
    assert!(
        mid > start + 40.0 && mid < end - 40.0,
        "{start} {mid} {end}"
    );
    assert!((end - 523.3).abs() < 40.0, "{end}");
    // Vibrato de un semitono que tarda 300 ms en llegar: al principio,
    // casi quieto.
    let mut v = steady(0.0, 1.0, 1.0);
    set(&mut v, "vib_hz", 6.0);
    set(&mut v, "vib_prof", 1.0);
    set(&mut v, "vib_ret", 300.0);
    let y = render(&v, &[(0, held(69.0))], ms(1200.0));
    let spread = |from: f32| {
        let seg = &y[ms(from)..ms(from + 60.0)];
        let c: Vec<f32> = seg
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0)
            .map(|(i, w)| i as f32 + -w[0] / (w[1] - w[0]))
            .collect();
        let periods: Vec<f32> = c.windows(2).map(|w| w[1] - w[0]).collect();
        let lo = periods.iter().cloned().fold(f32::MAX, f32::min);
        let hi = periods.iter().cloned().fold(0.0, f32::max);
        hi - lo
    };
    let (early, late) = (spread(0.0), spread(900.0));
    assert!(early < late / 3.0, "al empezar {early}, después {late}");
    // Un semitono a 440 Hz: el periodo va de 107 a 113 muestras.
    assert!(late > 4.0, "con vibrato: {late}");
}

#[test]
fn a_live_change_does_not_click() {
    // Una portadora a 220 Hz; a mitad, otro patch con el nivel a 0,2 y el
    // fino a +50 cents: el cambio se suaviza (5 ms), sin saltos.
    let a = steady(0.0, 1.0, 1.0);
    let mut b = a;
    set(&mut b, "nivel1", 0.2);
    set(&mut b, "fino1", 50.0);
    let mut s = synth::Synth::new(RATE);
    s.note_on(&a, held(57.0));
    let clock = synth::SongClock::stopped(RATE as f64 / 8.0, 2 * RATE as u64);
    let mut out = vec![0.0f32; 2 * ms(200.0)];
    let (x, y) = out.split_at_mut(2 * ms(100.0));
    s.mix_into(x, &a, &NO_CURVES, &clock);
    s.mix_into(y, &b, &NO_CURVES, &clock);
    let l = left(&out);
    let natural = std::f32::consts::TAU * 233.0 / RATE as f32 * fm::LEVEL_OUT;
    let jump = l[ms(99.0)..ms(110.0)]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < 1.2 * natural, "salto {jump}, natural {natural}");
}

/// Las portadoras y las conexiones de cada algoritmo, escritas aquí aparte
/// de la tabla del motor (operadores desde 1; `(j, k)`: j modula a k).
/// Nombre, portadoras y flechas `(j, k)` de un algoritmo.
type Expected = (&'static str, &'static [usize], &'static [(usize, usize)]);

const EXPECTED: [Expected; 7] = [
    ("dos en serie", &[1], &[(2, 1)]),
    ("cuatro en serie", &[1], &[(2, 1), (3, 2), (4, 3)]),
    ("rama", &[1], &[(2, 1), (3, 2), (4, 1)]),
    ("tres a uno", &[1], &[(2, 1), (3, 1), (4, 1)]),
    ("dos pares", &[1, 3], &[(2, 1), (4, 3)]),
    ("uno a tres", &[1, 2, 3], &[(4, 1), (4, 2), (4, 3)]),
    ("aditivo", &[1, 2, 3, 4], &[]),
];

/// El algoritmo `algo` (desde 1) con solo los operadores de `levels`
/// sonando (los demás a nivel 0), ratios inarmónicos distintos, sostenido.
fn graph(algo: usize, levels: &[(usize, f32)]) -> Vec<f32> {
    let mut p = fm::patch(60.0);
    set(&mut p, "algoritmo", algo as f32);
    for (k, ratio) in [(1, 1.0), (2, 1.37), (3, 2.11), (4, 3.03)] {
        set(&mut p, &format!("ratio{k}"), ratio);
        set(&mut p, &format!("nivel{k}"), 0.0);
        set(&mut p, &format!("a{k}"), 0.0);
        set(&mut p, &format!("s{k}"), 1.0);
    }
    for &(k, level) in levels {
        set(&mut p, &format!("nivel{k}"), level);
    }
    render(&p, &[(0, held(60.0))], ms(120.0))
}

#[test]
fn every_algorithm_connects_what_it_says() {
    assert_eq!(fm::ALGORITHMS.len(), EXPECTED.len());
    for (i, (name, carriers, edges)) in EXPECTED.iter().enumerate() {
        let algo = i + 1;
        assert_eq!(fm::ALGORITHMS[i].name, *name);
        let ops = fm::ALGORITHMS[i].ops;
        // Una portadora suena sola; un modulador solo, no.
        for k in 1..=ops {
            let y = graph(algo, &[(k, 0.5)]);
            assert_eq!(peak(&y) > 0.01, carriers.contains(&k), "{name}: el {k}");
        }
        // j modula a k si, con k (y el camino de k a una portadora) sonando,
        // encender j cambia la salida.
        for k in 1..=ops {
            let mut chain = vec![k];
            while !carriers.contains(chain.last().unwrap()) {
                let last = *chain.last().unwrap();
                let next = edges.iter().find(|(j, _)| *j == last).unwrap().1;
                chain.push(next);
            }
            let levels: Vec<(usize, f32)> = chain
                .iter()
                .map(|&c| (c, if carriers.contains(&c) { 0.5 } else { 0.2 }))
                .collect();
            let base = graph(algo, &levels);
            for j in (k + 1)..=ops {
                if chain.contains(&j) {
                    continue;
                }
                let mut with = levels.clone();
                with.push((j, 0.2));
                let y = graph(algo, &with);
                let differs = base.iter().zip(&y).any(|(a, b)| (a - b).abs() > 1e-3);
                let modulates_chain = chain.iter().any(|c| edges.contains(&(j, *c)));
                let sounds = carriers.contains(&j);
                assert_eq!(
                    differs,
                    modulates_chain || sounds,
                    "{name}: ¿el {j} modula a {chain:?}?"
                );
            }
        }
    }
}

/// La energía fuera de los armónicos de la nota (el aliasing) en un
/// barrido del índice, con `quality` 1 y 2: con 2, mucho menos a partir de
/// índices medios. Imprime la tabla (con `--nocapture`).
#[test]
fn quality_2_folds_less_across_an_index_sweep() {
    // D#6 (1244,5 Hz) con el modulador en 3 (3,7 kHz): la banda de Carson
    // (2(β+1)·fm) pasa de Nyquist desde β ≈ 2 y lo de más arriba se pliega
    // fuera de los armónicos (48 kHz no es múltiplo de la nota).
    let note = 87.0f32;
    let f0 = 440.0 * ((note as f64 - 69.0) / 12.0).exp2();
    let fold = |beta: f32, quality: f32, fb: f32| {
        let mut p = steady(beta, 1.0, 3.0);
        set(&mut p, "quality", quality);
        set(&mut p, "fb", fb);
        let y = render(&p, &[(0, held(note))], ms(700.0));
        inharmonic_db(&y[ms(200.0)..ms(200.0) + 16_384], f0)
    };
    println!("β     quality 1   quality 2");
    let mut gains = Vec::new();
    for beta in [1.0, 2.0, 4.0, 6.0, 8.0] {
        let (one, two) = (fold(beta, 1.0, 0.0), fold(beta, 2.0, 0.0));
        println!("{beta:<5} {one:>8.1} dB {two:>8.1} dB");
        gains.push((beta, one - two));
    }
    let (one, two) = (fold(8.0, 1.0, 1.0), fold(8.0, 2.0, 1.0));
    println!("8 y fb 1 {one:>6.1} dB {two:>8.1} dB");
    for (beta, gain) in &gains {
        if *beta >= 4.0 {
            assert!(
                *gain > 10.0,
                "β = {beta}: solo {gain:.1} dB menos con quality 2"
            );
        }
    }
    // Con la realimentación al máximo ya es casi ruido: mejora menos.
    assert!(one - two > 3.0, "con fb al máximo: {one:.1} y {two:.1}");
}

/// Coste de CPU (ignorado; con `--release --nocapture`): ocho voces
/// sostenidas con 2 y 4 operadores (algoritmos 1 y 2, con realimentación),
/// con `quality` 1 y 2; el coste por voz y cuántas caben en un núcleo.
#[test]
#[ignore]
fn cpu_cost_per_voice() {
    use std::time::Instant;
    let seconds = 10;
    let frames = RATE as usize * seconds;
    for (ops, algo) in [(2, 1.0), (4, 2.0)] {
        for quality in [1.0, 2.0] {
            let mut p = steady(3.0, 1.0, 2.0);
            set(&mut p, "algoritmo", algo);
            for k in 3..=4 {
                set(&mut p, &format!("nivel{k}"), 0.3);
                set(&mut p, &format!("a{k}"), 0.0);
                set(&mut p, &format!("s{k}"), 1.0);
            }
            set(&mut p, "fb", 0.4);
            set(&mut p, "quality", quality);
            let notes: Vec<_> = (0..8)
                .map(|i| (i * 64, held(48.0 + 3.0 * i as f32)))
                .collect();
            let started = Instant::now();
            let out = synth::render(&p, &NO_CURVES, &notes, frames, RATE);
            let took = started.elapsed().as_secs_f64();
            assert!(out.iter().all(|v| v.is_finite()));
            let per_voice = 100.0 * took / seconds as f64 / 8.0;
            println!(
                "{ops} operadores, quality {quality}: {per_voice:.2} % de un núcleo por voz ({:.0} voces por núcleo)",
                100.0 / per_voice
            );
        }
    }
}

/// Cada sonido de partida: válido, suena, no pasa de 0 dBFS con una nota,
/// y se distingue en lo que dice.
#[test]
fn every_sound_is_what_it_says() {
    let mut peaks = Vec::new();
    for s in fm::SOUNDS {
        let mut p = fm::patch(s.root as f32);
        s.apply(&mut p);
        p.validate().unwrap();
        let y = render(
            &p,
            &[(0, NoteEvent::new(s.root as f32, ms(400.0) as u64))],
            ms(3000.0),
        );
        assert!(y.iter().all(|v| v.is_finite()), "{}", s.name);
        let top = peak(&y);
        assert!((0.05..1.0).contains(&top), "{}: pico {top}", s.name);
        peaks.push((s.name, top));
        println!("{}: pico {:.1} dBFS", s.name, 20.0 * top.log10());
    }
    let sound = |name: &str| {
        let s = fm::sound(name).unwrap();
        let mut p = fm::patch(s.root as f32);
        s.apply(&mut p);
        (p, s.root as f32)
    };
    // El metal no sigue la nota.
    let (metal, _) = sound("metal");
    let a = render(&metal, &[(0, held(40.0))], ms(100.0));
    let b = render(&metal, &[(0, held(80.0))], ms(100.0));
    assert_eq!(a, b, "el metal suena igual con cualquier nota");
    // El pad se abre: más brillo a los 3 s que a los 0,3.
    let (pad, root) = sound("pad");
    let y = render(&pad, &[(0, held(root))], ms(4000.0));
    let f = 440.0 * ((root as f64 - 69.0) / 12.0).exp2();
    let bright = |t: f32| {
        let seg = &y[ms(t)..ms(t) + 8192];
        let low = amplitude(seg, f);
        let high: f64 = (2..=6).map(|h| amplitude(seg, f * h as f64)).sum();
        high / low
    };
    assert!(
        bright(3000.0) > 1.5 * bright(300.0),
        "{} frente a {}",
        bright(3000.0),
        bright(300.0)
    );
    // La marimba se apaga antes que la campana.
    let tail = |name: &str| {
        let (p, root) = sound(name);
        let y = render(&p, &[(0, held(root))], ms(1500.0));
        peak(&y[ms(1000.0)..]) / peak(&y)
    };
    assert!(tail("marimba") < 0.1 * tail("campana"));
    // El bajo es mono.
    let (bass, _) = sound("bajo");
    assert!(bass.mono);
}
