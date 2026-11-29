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
