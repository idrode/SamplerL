//! Lo que entra ya, sin esperar al compás, mientras se ajusta un número:
//! un patrón con otros valores por golpe (el golpe siguiente los lee) y una
//! tabla de lanes con otros valores (el parámetro la sigue con su
//! suavizado); y el gesto que se retira sin saltos.

use std::sync::Arc;

use engine::{Pattern, STEPS, Sample, Slices, Step, new_engine, offline};

const RATE: u32 = 48_000;

/// Un golpe corto y fuerte al principio de cada paso.
fn sample() -> (Arc<Sample>, Slices) {
    let mut mono = vec![0.0f32; 2400];
    for (i, s) in mono.iter_mut().enumerate().take(1200) {
        *s = 0.5 * (i as f32 * 0.07).sin();
    }
    let sample = Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap());
    let slices = Slices::grid(&sample, 1);
    (sample, slices)
}

fn pattern(gain: f32) -> Pattern {
    let (sample, slices) = sample();
    Pattern::from_steps(sample, &slices, [Some(Step::new(0).with_gain(gain)); STEPS]).unwrap()
}

/// El pico de cada paso de una tanda de `steps` pasos (120 bpm: un paso son
/// 6000 frames).
fn peaks(engine: &mut engine::Engine, steps: usize) -> Vec<f32> {
    let out = offline::render(engine, 6000 * steps, 2);
    out.chunks(6000 * 2)
        .map(|c| c.iter().fold(0.0f32, |m, s| m.max(s.abs())))
        .collect()
}

#[test]
fn a_pattern_now_is_heard_on_the_next_hit_not_the_next_bar() {
    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(120.0).unwrap();
    controller.set_pattern(pattern(1.0)).unwrap();
    controller.start().unwrap();
    let loud = peaks(&mut engine, 4);
    // A mitad del compás: el patrón con la cuarta parte de volumen por
    // golpe entra ya.
    controller.set_pattern_now(0, pattern(0.25)).unwrap();
    let after = peaks(&mut engine, 4);
    assert!(loud[1] > 0.1, "{loud:?}");
    for p in &after[1..] {
        assert!((p / loud[1] - 0.25).abs() < 0.05, "{after:?} {loud:?}");
    }
    // Un patrón al compás normal, en cambio, espera al paso 0.
    controller.set_pattern(pattern(1.0)).unwrap();
    let waiting = peaks(&mut engine, 4);
    assert!(waiting.iter().all(|p| (p / loud[1] - 0.25).abs() < 0.05));
}

#[test]
fn a_lane_table_now_moves_its_parameter_before_the_bar() {
    let point = |at: f64, value: f32| engine::LanePoint {
        at,
        value,
        curve: engine::LaneCurve::Linear,
    };
    let table = |level: f32| {
        let mut t = engine::Lanes::new();
        let lane = engine::Lane::new(&[point(0.0, level), point(16.0, level)], 16.0, false);
        t.set(0, Some(lane.unwrap())).unwrap();
        Box::new(t)
    };
    let mut mix = [None; engine::MIX_PARAMS];
    mix[engine::MIX_GAIN] = Some(engine::Curve::Lane {
        index: 0,
        min: 0.0,
        max: 1.0,
    });
    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(120.0).unwrap();
    let mut batch = engine::Batch::new();
    batch
        .set_lanes(*table(1.0))
        .set_pattern(0, Some(pattern(1.0).with_mix_automation(mix).unwrap()));
    controller.apply(batch).unwrap();
    controller.start().unwrap();
    let loud = peaks(&mut engine, 4);
    controller.set_lanes_now(table(0.5)).unwrap();
    let after = peaks(&mut engine, 4);
    // El volumen de la pista sigue a la lane ya (con su suavizado).
    for p in &after[1..] {
        assert!((p / loud[1] - 0.5).abs() < 0.05, "{after:?} {loud:?}");
    }
}

#[test]
fn a_gesture_leaves_without_a_jump() {
    // Un tono continuo: cualquier salto de volumen se vería como un clic.
    let tone: Vec<f32> = (0..RATE as usize * 4)
        .map(|i| 0.5 * (i as f32 * 2.0 * std::f32::consts::PI * 220.0 / RATE as f32).sin())
        .collect();
    let long = Arc::new(Sample::from_interleaved(&tone, 1, RATE, RATE).unwrap());
    let long_slices = Slices::grid(&long, 1);
    let mut steps = [None; STEPS];
    steps[0] = Some(Step::new(0));
    let pattern = Pattern::from_steps(long, &long_slices, steps).unwrap();
    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(120.0).unwrap();
    controller.set_pattern(pattern).unwrap();
    controller.start().unwrap();
    offline::render(&mut engine, 4800, 2);
    let gain = engine::KnobMap {
        target: engine::KnobTarget::Mix {
            track: 0,
            index: engine::MIX_GAIN as u8,
        },
        min: 0.0,
        max: 1.0,
        curve: engine::KnobCurve::Linear,
        latch: true,
    };
    // El gesto baja el volumen a 0,2 y después se quita (vuelve a 1).
    controller.gesture(0, Some(gain), 0.2).unwrap();
    let mut out = offline::render(&mut engine, 9600, 2);
    controller.gesture(0, None, 0.0).unwrap();
    out.extend(offline::render(&mut engine, 9600, 2));
    // La diferencia entre muestras seguidas no pasa de la de la onda
    // (2π·220/48000·0,5 ≈ 0,0144) más un poco.
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let jump = left
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < 0.02, "salto de {jump}");
    let tail = left[left.len() - 2400..]
        .iter()
        .fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(tail > 0.45, "vuelve al volumen escrito: {tail}");
}

#[test]
fn with_param_value_undoes_param_value() {
    use engine::Fx;
    let mut all = vec![
        Fx::lowpass(800.0),
        Fx::compressor(-20.0, 4.0),
        Fx::bitcrush(8, 2),
        Fx::distortion(4.0, 0.5),
        Fx::eq(&[]),
        Fx::Gain { level: 0.5 },
    ];
    all.extend([
        Fx::Flanger(engine::FlangerParams::DEFAULT),
        Fx::Phaser(engine::PhaserParams::DEFAULT),
        Fx::Chorus(engine::ChorusParams::DEFAULT),
        Fx::Duck(engine::DuckParams::new(1)),
        Fx::DynEq(engine::DynEqParams::new(1000.0)),
    ]);
    for fx in all {
        for i in 0..fx.params().len() {
            let before = fx.param_value(i).unwrap();
            let moved = fx.with_param_value(i, before + 2.0);
            assert_eq!(moved.param_value(i), Some(before + 2.0), "{fx:?} {i}");
            for j in (0..fx.params().len()).filter(|&j| j != i) {
                assert_eq!(moved.param_value(j), fx.param_value(j), "{fx:?} {i} {j}");
            }
            assert_eq!(moved.with_param_value(i, before), fx, "{fx:?} {i}");
        }
    }
}
