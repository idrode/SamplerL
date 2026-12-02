//! El callback de audio no reserva memoria (regla 1 de CLAUDE.md): un
//! asignador global cuenta las reservas que hace este hilo mientras corre
//! `Engine::process`, con retrasos (swing, humanize), retrigger, pitch,
//! instrumentos (polifonía, ADSR, bucles), variantes de duración de los cortes (recortar, estirar y sostener), cortes como instrumento, bend y rev, cortes precalculados (warp, smear) que cambian al compás sonando, formant por corte, lanes de automatización (y su tabla cambiada al compás), las colas de las visualizaciones encendidas, la cola estéreo del master (encendida, llena y encendiéndose y apagándose), el EQ (suavizado y automatizado),
//! el EQ dinámico con sidechain (y la reducción que publica para su vista),
//! el límite de voces entre pistas y el pánico (puntual y en pausa), efectos por corte (con sus colas), bucles de corte con fundido, nubes de granos en vivo, sintetizadores (mono con accent, slide y el sub de cada nota, polifónicos con unison y sub abierto, un subharm de 8 voces con sus seis capas, un sh101 con legato, curvas y notas en vivo), grupos con sus efectos y macros que se mueven en vivo, mandos MIDI en todos sus destinos (moviéndose y soltándose), cambios de
//! patrón al compás, un patrón que se suelta a la cola de basura y el paso
//! de cada pista y el retardo de salida que se publican para la interfaz;
//! y el callback de un dispositivo con el traspaso del motor de uno a otro.

/// El último algoritmo del FM (se cambia a él en vivo).
const ALGORITHM_LAST: f32 = engine::synth::fm::ALGORITHMS.len() as f32;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use engine::{Fx, Pattern, STEPS, Sample, Slices, Step, new_engine};

struct Counting;

thread_local! {
    /// Solo cuenta este hilo y solo mientras está activo (el arnés de tests
    /// reserva memoria en otros hilos).
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    /// Lo que ha reservado o liberado este hilo contando. Por hilo: los
    /// tests corren en paralelo y uno (`the_counter_sees_allocations`)
    /// reserva a propósito mientras cuenta.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn note_allocation() {
    ALLOCATIONS.with(|a| a.set(a.get() + 1));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            note_allocation();
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if COUNTING.with(Cell::get) {
            note_allocation();
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            note_allocation();
        }
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const RATE: u32 = 48_000;

fn counted(f: impl FnOnce()) -> usize {
    let before = ALLOCATIONS.with(Cell::get);
    COUNTING.with(|c| c.set(true));
    f();
    COUNTING.with(|c| c.set(false));
    ALLOCATIONS.with(Cell::get) - before
}

#[test]
fn the_audio_thread_never_allocates() {
    let mut mono = vec![0.0f32; 6000];
    mono[..800].fill(0.5);
    mono[3000..3800].fill(0.25);
    let sample = Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap());
    let slices = Slices::detect(&sample, 2);

    // Swing en los contratiempos, retrigger retrasado y un ciclo de compases
    // con retrasos distintos (como humanize).
    let bar = |seed: f32| {
        let mut steps = [None; STEPS];
        for (k, slot) in steps.iter_mut().enumerate() {
            let delay = if k % 2 == 1 { 0.32 } else { 0.0 } + (seed * k as f32) % 0.3;
            // Pitch arriba y abajo: la interpolación sinc (su tabla se
            // calcula al crear el motor).
            let pitch = [0.0, 7.0, 24.0, -12.0, 0.0, 12.5][k % 6];
            *slot = Some(
                Step::new(k % 2)
                    .with_retrig(if k % 4 == 3 { 3 } else { 1 })
                    .with_delay(delay.min(0.9))
                    .with_pitch(pitch),
            );
        }
        steps
    };
    let bars: Vec<_> = (0..4).map(|b| bar(0.07 * b as f32)).collect();
    let first = Pattern::from_bars(sample.clone(), &slices, &bars)
        .unwrap()
        .with_fx(&[
            Fx::lowpass(3000.0),
            Fx::bitcrush(8, 2),
            Fx::compressor(-20.0, 6.0),
            Fx::distortion(6.0, 0.5),
        ])
        .unwrap()
        .with_tag(engine::MAX_TAG)
        .unwrap();
    let second = Pattern::from_bars(sample.clone(), &slices, &bars[..2]).unwrap();

    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(170.0).unwrap();
    controller.set_pattern(first).unwrap();
    controller.start().unwrap();
    let mut out = vec![0.0f32; 512 * 2];

    let n = counted(|| {
        for _ in 0..400 {
            // Como el callback de la salida: el retardo y el bloque. El
            // paso de cada pista (su cursor) se publica en cada paso.
            engine.set_output_delay(1024);
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas en process");
    assert!(controller.status().tracks[0].cursor.is_some());

    // Un patrón nuevo entra al compás y el viejo se va a la cola de basura.
    controller.set_track_pattern(1, Some(second)).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al cambiar de patrón");
    // Mute y solo en vivo, un patrón con mute del script y el metrónomo.
    controller.set_metronome(true).unwrap();
    controller.set_mute(0, true).unwrap();
    controller.set_solo(1, true).unwrap();
    let muted = Pattern::from_bars(sample.clone(), &slices, &bars[..1])
        .unwrap()
        .with_mute(true)
        .with_solo(true);
    controller.set_track_pattern(2, Some(muted)).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con mute y solo");
    controller.set_mute(0, false).unwrap();
    controller.set_solo(1, false).unwrap();

    // Preescucha: varias seguidas (con fundido cruzado) y parada.
    for i in [0, 1, 0] {
        controller.preview_slice(&sample, &slices, i).unwrap();
        let n = counted(|| {
            for _ in 0..20 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con preescucha");
    }
    controller.stop_preview().unwrap();
    let n = counted(|| {
        for _ in 0..20 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al parar la preescucha");

    // Longitudes variables: 12 y 32 pasos con ciclo, en polirritmia.
    let laps = |length: usize| -> Vec<Vec<Option<Step>>> {
        (0..3)
            .map(|lap| {
                (0..length)
                    .map(|k| ((k + lap) % 3 == 0).then(|| Step::new(k % 2).with_delay(0.2)))
                    .collect()
            })
            .collect()
    };
    controller
        .set_track_pattern(
            3,
            Some(Pattern::from_bars(sample.clone(), &slices, &laps(12)).unwrap()),
        )
        .unwrap();
    controller
        .set_track_pattern(
            4,
            Some(Pattern::from_bars(sample.clone(), &slices, &laps(32)).unwrap()),
        )
        .unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con longitudes variables");

    // Envíos al delay y a la reverb, con cambio de parámetros al compás.
    // Con automatización (rampa y LFO) y cortes por paso (`~`).
    let locked: Vec<Option<Step>> = (0..STEPS)
        .map(|k| Some(Step::new(k % 2).with_lock(200.0 + 500.0 * k as f32)))
        .collect();
    let sending = Pattern::from_steps(sample.clone(), &slices, locked)
        .unwrap()
        .with_fx(&[
            Fx::lowpass(3000.0),
            Fx::distortion(4.0, 0.5),
            Fx::eq(&[
                engine::EqBand::bell(300.0, -3.0, 2.0),
                engine::EqBand {
                    kind: engine::EqKind::HighShelf,
                    freq_hz: 6000.0,
                    gain_db: 4.0,
                    q: 0.707,
                },
            ]),
        ])
        .unwrap()
        .with_automation(&[
            // La ganancia de la primera banda del EQ, con un LFO.
            engine::Automation {
                fx: 2,
                param: 1,
                curve: engine::Curve::Lfo {
                    min: -6.0,
                    max: 0.0,
                    rate: engine::LfoRate::Steps(8.0),
                },
            },
            engine::Automation {
                fx: 0,
                param: 1,
                curve: engine::Curve::Ramp {
                    from: 0.5,
                    to: 4.0,
                    steps: 32.0,
                },
            },
            engine::Automation {
                fx: 1,
                param: 1,
                curve: engine::Curve::Lfo {
                    min: 0.0,
                    max: 1.0,
                    rate: engine::LfoRate::Hz(2.0),
                },
            },
        ])
        .unwrap()
        .with_sends([0.8, 0.6])
        .unwrap()
        .with_midi(Some((10, 36)))
        .unwrap();
    controller.set_track_pattern(5, Some(sending)).unwrap();
    controller
        .set_buses(engine::Buses {
            delay: engine::DelayParams {
                division: engine::Division::Quarter,
                feedback: 0.9,
                level: 1.0,
            },
            ..engine::Buses::default()
        })
        .unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(
        n, 0,
        "reservas con envíos, automatización y cortes por paso"
    );

    // Otro EQ en la misma ranura con otras ganancias: suaviza hacia ellas.
    let reshaped = Pattern::from_bars(sample.clone(), &slices, &bars[..1])
        .unwrap()
        .with_fx(&[Fx::eq(&[
            engine::EqBand::bell(250.0, 6.0, 1.0),
            engine::EqBand::flat(1),
            engine::EqBand::bell(3000.0, -9.0, 4.0),
        ])])
        .unwrap();
    let first_eq = Pattern::from_bars(sample.clone(), &slices, &bars[..1])
        .unwrap()
        .with_fx(&[Fx::eq(&[engine::EqBand::bell(250.0, -6.0, 1.0)])])
        .unwrap();
    controller.set_track_pattern(6, Some(first_eq)).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con el EQ");
    controller.set_track_pattern(6, Some(reshaped)).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al suavizar el EQ");

    // EQ dinámico: uno que se escucha a sí mismo y otro que escucha a la
    // pista 6 por sidechain (con el orden de mezcla cambiado y la salida de
    // la 6 guardada para él), con la 6 sonando y luego callada.
    let ducked = Pattern::from_bars(sample.clone(), &slices, &bars[..1])
        .unwrap()
        .with_fx(&[
            Fx::DynEq(engine::DynEqParams {
                threshold_db: -40.0,
                ..engine::DynEqParams::new(200.0)
            }),
            Fx::DynEq(
                engine::DynEqParams {
                    threshold_db: -40.0,
                    range_db: 12.0,
                    ..engine::DynEqParams::new(100.0)
                }
                .with_sidechain(6),
            ),
        ])
        .unwrap();
    controller.set_track_pattern(3, Some(ducked)).unwrap();
    controller.status();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(
        n, 0,
        "reservas con el EQ dinámico, el sidechain y la reducción publicada"
    );
    // Y la reducción llegó a la vista del sidechain.
    assert!(
        controller.status().tracks[3]
            .reduction
            .iter()
            .any(|&db| db > 0.0)
    );

    // Modo gate, forma por corte (envolvente, pan, parte, bucle e ida y
    // vuelta) y choke entre dos pistas.
    let shaped = |steps: [Option<Step>; STEPS]| {
        Pattern::from_steps(sample.clone(), &slices, steps)
            .unwrap()
            .with_gate(true)
            .with_choke(Some(2))
            .unwrap()
            .with_shapes(&[
                // Con pan, una parte del corte, bucle e ida y vuelta.
                engine::SliceShape {
                    attack_ms: 5.0,
                    release_ms: 30.0,
                    pan: -0.5,
                    length: 1.0,
                    play: engine::PlayMode::Loop,
                    crossfade_ms: 0.0,
                    curves: [None; engine::SHAPE_PARAMS],
                    ..engine::SliceShape::DEFAULT
                },
                engine::SliceShape {
                    pan: 0.7,
                    length: 0.5,
                    play: engine::PlayMode::PingPong,
                    ..engine::SliceShape::DEFAULT
                },
            ])
            .unwrap()
    };
    let mut odd = [None; STEPS];
    let mut even = [None; STEPS];
    for k in 0..STEPS {
        if k % 2 == 0 {
            even[k] = Some(Step::new(0).with_retrig(2));
        } else {
            odd[k] = Some(Step::new(1));
        }
    }
    controller.set_track_pattern(6, Some(shaped(even))).unwrap();
    controller.set_track_pattern(7, Some(shaped(odd))).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con gate, envolvente y choke");
    controller
        .play_slice_shaped(7, &sample, &slices, 0, engine::SliceShape::DEFAULT)
        .unwrap();
    // Una nota MIDI: un pad con su velocidad.
    controller
        .play_slice_with_gain(7, &sample, &slices, 1, engine::SliceShape::DEFAULT, 0.4)
        .unwrap();
    let n = counted(|| {
        for _ in 0..20 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con un pad que hace choke");

    // Instrumento: polifonía con robo de voces (más notas que voces, un
    // acorde), ADSR, bucle sostenido con fundido, notas alargadas con `_` y
    // salida MIDI de sus notas.
    let tone: Vec<f32> = (0..24_000).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
    let tone = Arc::new(Sample::from_interleaved(&tone, 1, RATE, RATE).unwrap());
    let whole = Slices::grid(&tone, 1);
    let melody: Vec<Option<Step>> = (0..STEPS)
        .map(|k| {
            let step = Step::new(0)
                .with_pitch(k as f32 - 5.0)
                .with_hold((k % 3) as u8);
            Some(if k % 4 == 0 {
                step.with_chord(&[k as f32 - 1.0, k as f32 + 2.0])
            } else {
                step.with_retrig(if k % 5 == 0 { 2 } else { 1 })
            })
        })
        .collect();
    let mut instrument = engine::Instrument::new(3);
    instrument.adsr = engine::Adsr {
        attack_ms: 4.0,
        decay_ms: 30.0,
        sustain: 0.6,
        release_ms: 400.0,
    };
    instrument.sustain_loop = Some((4000, 9000));
    instrument.crossfade = 480;
    let synth = Pattern::from_steps(tone.clone(), &whole, melody)
        .unwrap()
        .with_instrument(Some(instrument))
        .unwrap()
        .with_choke(Some(2))
        .unwrap()
        // Sus notas, también por MIDI (con robos y acordes).
        .with_midi(Some((2, 48)))
        .unwrap();
    controller.set_track_pattern(6, Some(synth)).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con un instrumento");
    // Notas en vivo en el instrumento: más que voces (roba), la misma tecla
    // dos veces y sus note off.
    for key in 0..6u8 {
        controller
            .note_on(6, &tone, 0..24_000, instrument, key as f32, 0.8, key % 4)
            .unwrap();
    }
    let n = counted(|| {
        for _ in 0..50 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con notas en vivo");
    for key in 0..4u8 {
        controller.note_off(6, key).unwrap();
    }
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al soltar notas en vivo");

    // Pitch que conserva la duración: pasos con `%` (con reverse, bucle y
    // retrigger) y un instrumento con `keep` (acordes, bucle, notas en
    // vivo).
    let kept: Vec<Option<Step>> = (0..STEPS)
        .map(|k| {
            let step = Step::new(k % 2).with_kept_pitch(k as f32 - 8.0);
            Some(match k % 3 {
                0 => step.reversed(),
                1 => step.with_retrig(3),
                _ => step,
            })
        })
        .collect();
    let looped = vec![
        engine::SliceShape {
            play: engine::PlayMode::Loop,
            ..engine::SliceShape::DEFAULT
        };
        slices.len()
    ];
    let shifted = Pattern::from_steps(sample.clone(), &slices, kept)
        .unwrap()
        .with_shapes(&looped)
        .unwrap();
    // Con los formantes en su sitio (corrección por LPC en cada grano).
    let shifted = shifted.with_formant(Some(0.0)).unwrap();
    controller.set_track_pattern(5, Some(shifted)).unwrap();
    let mut kept_instrument = instrument;
    kept_instrument.keep = true;
    kept_instrument.formant = Some(-3.0);
    let melody_kept: Vec<Option<Step>> = (0..STEPS)
        .map(|k| {
            Some(
                Step::new(0)
                    .with_pitch(k as f32 - 5.0)
                    .with_chord(&[k as f32]),
            )
        })
        .collect();
    let synth_kept = Pattern::from_steps(tone.clone(), &whole, melody_kept)
        .unwrap()
        .with_instrument(Some(kept_instrument))
        .unwrap();
    controller.set_track_pattern(4, Some(synth_kept)).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con pitch que conserva la duración");
    for key in 0..4u8 {
        controller
            .note_on(
                4,
                &tone,
                0..24_000,
                kept_instrument,
                key as f32 * 3.0,
                0.8,
                key,
            )
            .unwrap();
    }
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con notas en vivo con keep");

    // Granos: nubes con curvas, reverse, retrigger, `_`, choke con otra
    // pista de granos, y cambiar de patrón con granos sonando.
    let cloud = |seed: u64, choke: u8| {
        let steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| match k % 4 {
                0 => Some(Step::new(k % 2).with_hold(1)),
                1 => None,
                2 => Some(Step::new(0).reversed().with_retrig(3).with_pitch(5.0)),
                _ => Some(Step::new(1).with_gain(0.5)),
            })
            .collect();
        let granular = engine::Granular {
            size_ms: engine::Knob::Moving(engine::Curve::Lfo {
                min: 10.0,
                max: 120.0,
                rate: engine::LfoRate::Hz(3.0),
            }),
            density: engine::Knob::Moving(engine::Curve::Ramp {
                from: 20.0,
                to: 200.0,
                steps: 8.0,
            }),
            jitter_ms: engine::Knob::Fixed(30.0),
            spread: engine::Knob::Fixed(5.0),
            ..engine::Granular::new(seed)
        };
        Pattern::from_steps(sample.clone(), &slices, steps)
            .unwrap()
            .with_granular(Some(granular))
            .unwrap()
            .with_choke(Some(choke))
            .unwrap()
    };
    controller.set_track_pattern(3, Some(cloud(1, 9))).unwrap();
    controller.set_track_pattern(2, Some(cloud(2, 9))).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con granos");
    // Sin granos en el patrón nuevo: los que suenan acaban.
    controller
        .set_track_pattern(
            3,
            Some(Pattern::from_steps(sample.clone(), &slices, vec![None; STEPS]).unwrap()),
        )
        .unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar los granos");

    // Secciones: un arreglo de tres secciones (con pistas distintas en
    // cada una) que cambia de sección cada compás, un salto, repetir y
    // volver, otro arreglo encima (recargar) y quitarlo.
    let arranged = |seed: u64| {
        let mut arrangement = engine::Arrangement::new();
        for s in 0..3u64 {
            let patterns: Vec<(usize, Pattern)> = (0..3)
                .filter(|t| !(*t as u64 + s).is_multiple_of(3))
                .map(|t| {
                    let steps: Vec<Option<Step>> = (0..STEPS)
                        .map(|k| (k % (t + 2) == 0).then(|| Step::new(k % 2)))
                        .collect();
                    (
                        t,
                        Pattern::from_steps(sample.clone(), &slices, steps).unwrap(),
                    )
                })
                .collect();
            arrangement.add_section(seed + s, patterns).unwrap();
        }
        for (s, bars) in [(0, 1), (1, 2), (2, 1), (1, 1)] {
            arrangement.push(s, bars).unwrap();
        }
        arrangement
    };
    let mut batch = engine::Batch::new();
    batch.set_arrangement(Some(arranged(10)));
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con secciones");
    controller.jump_to(2).unwrap();
    controller.loop_section(true).unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al saltar y repetir una sección");
    controller.loop_section(false).unwrap();
    let mut batch = engine::Batch::new();
    batch.set_arrangement(Some(arranged(11)));
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al recargar el arreglo");
    // Arrancar a media línea de tiempo (en el compás 5, dentro de una
    // entrada).
    controller.stop().unwrap();
    controller.start_at(5).unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al arrancar en un compás con secciones");
    let mut batch = engine::Batch::new();
    batch.set_arrangement(None);
    for t in 0..3 {
        batch.set_pattern(t, None);
    }
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar el arreglo");
    controller.collect_garbage();

    // Efectos por corte: dos pistas con cadenas distintas en cada corte
    // (filtro, EQ, EQ dinámico, bitcrusher, distorsión, compresor, gain),
    // curvas en sus parámetros, retrigger, reverse, pitch con y sin `%`,
    // gate y choke entre ellas; pads con sus efectos, otro patrón con las
    // colas sonando y quitarlos.
    let ramp = engine::Curve::Ramp {
        from: 300.0,
        to: 6000.0,
        steps: 16.0,
    };
    let lfo = engine::Curve::Lfo {
        min: 0.2,
        max: 1.0,
        rate: engine::LfoRate::Steps(8.0),
    };
    let chains = |seed: usize| -> Vec<Option<engine::SliceFx>> {
        let mut filter = Fx::lowpass(1200.0);
        if let Fx::Filter { q, .. } = &mut filter {
            *q = 12.0;
        }
        vec![
            Some(
                engine::SliceFx::new(
                    &[filter, Fx::bitcrush(6, 1 + seed as u32), Fx::gain(0.8)],
                    &[
                        engine::Automation {
                            fx: 0,
                            param: 0,
                            curve: ramp,
                        },
                        engine::Automation {
                            fx: 2,
                            param: 0,
                            curve: lfo,
                        },
                    ],
                )
                .unwrap(),
            ),
            Some(
                engine::SliceFx::new(
                    &[
                        Fx::eq(&[engine::EqBand::bell(800.0, 6.0, 2.0)]),
                        Fx::DynEq(engine::DynEqParams::new(200.0)),
                        Fx::distortion(8.0, 0.5),
                        Fx::compressor(-20.0, 4.0),
                    ],
                    &[],
                )
                .unwrap(),
            ),
        ]
    };
    let sliced = |t: usize, seed: usize| {
        let steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| {
                let step = Step::new((k + t) % 2).with_retrig(if k % 5 == 2 { 3 } else { 1 });
                Some(match (k + seed) % 4 {
                    0 => step.reversed(),
                    1 => step.with_pitch(7.0),
                    2 => step.with_kept_pitch(-5.0),
                    _ => step,
                })
            })
            .collect();
        Pattern::from_steps(sample.clone(), &slices, steps)
            .unwrap()
            .with_fx(&[Fx::highpass(60.0)])
            .unwrap()
            .with_slice_fx(&chains(seed))
            .unwrap()
            .with_gate(t == 0)
            .with_choke(Some(3))
            .unwrap()
    };
    let mut batch = engine::Batch::new();
    for t in 0..2 {
        batch.set_pattern(t, Some(sliced(t, 0)));
    }
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con efectos por corte");
    for i in 0..2 {
        controller
            .play_slice_with_gain(1, &sample, &slices, i, engine::SliceShape::DEFAULT, 1.0)
            .unwrap();
    }
    let mut batch = engine::Batch::new();
    for t in 0..2 {
        batch.set_pattern(t, Some(sliced(t, 1)));
    }
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(
        n, 0,
        "reservas con pads y otro patrón con efectos por corte"
    );
    let mut batch = engine::Batch::new();
    for t in 0..2 {
        batch.set_pattern(t, None);
    }
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar los efectos por corte");
    controller.collect_garbage();

    // Bucles de corte con fundido en el salto (con lo de antes del inicio
    // y con lo de después del final), con pitch, al revés, con `%` y desde
    // un pad.
    let looped = |seed: usize| {
        let shapes: Vec<engine::SliceShape> = (0..2)
            .map(|i| engine::SliceShape {
                play: engine::PlayMode::Loop,
                crossfade_ms: [5.0, 40.0][(i + seed) % 2],
                ..engine::SliceShape::DEFAULT
            })
            .collect();
        let steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| {
                (k % 4 == 0).then(|| {
                    let step = Step::new((k / 4 + seed) % 2);
                    match k / 4 {
                        0 => step,
                        1 => step.reversed(),
                        2 => step.with_pitch(7.0),
                        _ => step.with_kept_pitch(-5.0),
                    }
                })
            })
            .collect();
        Pattern::from_steps(sample.clone(), &slices, steps)
            .unwrap()
            .with_shapes(&shapes)
            .unwrap()
    };
    controller.set_track_pattern(0, Some(looped(0))).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con bucles fundidos");
    let shape = engine::SliceShape {
        play: engine::PlayMode::Loop,
        crossfade_ms: 20.0,
        ..engine::SliceShape::DEFAULT
    };
    controller
        .play_slice_with_gain(0, &sample, &slices, 1, shape, 1.0)
        .unwrap();
    controller.set_track_pattern(0, Some(looped(1))).unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con un pad en bucle fundido y otro patrón");
    controller.set_track_pattern(0, None).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar los bucles");
    controller.collect_garbage();

    // Nubes de granos en vivo: pads y MIDI abren y sueltan nubes (con
    // curvas, jitter y spread) en una pista con granos y en una sin ellos,
    // una tecla sustituye a otra, un patrón nuevo entra con la tecla
    // mantenida, el paro las corta y una emisión del patrón las sustituye.
    let cloud = |seed: u64, density: f32| {
        let params = engine::Granular {
            size_ms: engine::Knob::Fixed(40.0),
            density: engine::Knob::Moving(engine::Curve::Lfo {
                min: density / 2.0,
                max: density,
                rate: engine::LfoRate::Steps(8.0),
            }),
            jitter_ms: engine::Knob::Fixed(80.0),
            spread: engine::Knob::Fixed(3.0),
            ..engine::Granular::new(seed)
        };
        let steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| (k % 8 == 4).then(|| Step::new(k % 2)))
            .collect();
        Pattern::from_steps(sample.clone(), &slices, steps)
            .unwrap()
            .with_granular(Some(params))
            .unwrap()
    };
    controller
        .set_track_pattern(1, Some(cloud(1, 40.0)))
        .unwrap();
    controller.start().unwrap();
    let n = counted(|| {
        for _ in 0..50 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al montar la nube");
    for (i, (key, semitones)) in [(130u8, 0.0f32), (131, 7.0), (132, -12.0)]
        .into_iter()
        .enumerate()
    {
        controller
            .grain_on(1, &sample, slices.get(i % 2).unwrap(), semitones, 0.8, key)
            .unwrap();
        let n = counted(|| {
            for _ in 0..60 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con la tecla {key} de una nube en vivo");
    }
    controller.grain_off(1, 130).unwrap();
    controller.grain_off(1, 132).unwrap();
    // Otro patrón (más denso) con la tecla mantenida, y un pad en otra
    // pista sin granos.
    let mut batch = engine::Batch::new();
    batch.set_pattern(1, Some(cloud(2, 80.0)));
    controller.apply(batch).unwrap();
    controller
        .grain_on(0, &sample, 0..sample.frames(), 3.0, 1.0, 140)
        .unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con otro patrón y una tecla mantenida");
    controller.grain_off(1, 131).unwrap();
    controller.grain_off(0, 140).unwrap();
    controller
        .grain_on(1, &sample, 0..sample.frames(), 0.0, 1.0, 133)
        .unwrap();
    controller.stop().unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al parar con una nube en vivo");
    controller
        .grain_on(1, &sample, 0..sample.frames(), 0.0, 1.0, 134)
        .unwrap();
    controller.set_track_pattern(1, None).unwrap();
    controller.start().unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar el patrón con una nube en vivo");
    controller.set_track_pattern(0, None).unwrap();
    // Una tecla con el patrón con granos todavía esperando al compás (sus
    // parámetros de reserva) y entrando después.
    controller
        .set_track_pattern(2, Some(cloud(3, 40.0)))
        .unwrap();
    controller
        .grain_on(2, &sample, 0..sample.frames(), 0.0, 1.0, 135)
        .unwrap();
    let n = counted(|| {
        for _ in 0..500 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con una nube en vivo y el patrón pendiente");
    controller.grain_off(2, 135).unwrap();
    controller.set_track_pattern(2, None).unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar el patrón de una nube en vivo");
    controller.collect_garbage();

    // Todo automatizado: los parámetros nuevos del compresor, el
    // bitcrusher y el EQ dinámico, el volumen, el pan y los envíos de la
    // pista, y los parámetros de los buses.
    let ramp = |from: f32, to: f32| engine::Curve::Ramp {
        from,
        to,
        steps: 8.0,
    };
    let auto = |fx: usize, param: usize, curve| engine::Automation { fx, param, curve };
    let mut mix: engine::MixCurves = [None; engine::MIX_PARAMS];
    mix[engine::MIX_GAIN] = Some(ramp(0.2, 1.5));
    mix[engine::MIX_PAN] = Some(engine::Curve::Lfo {
        min: -1.0,
        max: 1.0,
        rate: engine::LfoRate::Hz(3.0),
    });
    mix[engine::MIX_SEND] = Some(ramp(0.0, 1.0));
    mix[engine::MIX_SEND + 1] = Some(ramp(1.0, 0.0));
    let everything = Pattern::from_bars(sample.clone(), &slices, &bars[..1])
        .unwrap()
        .with_fx(&[
            Fx::compressor(-30.0, 4.0),
            Fx::bitcrush(8, 1),
            Fx::DynEq(engine::DynEqParams::new(200.0)),
        ])
        .unwrap()
        .with_automation(&[
            auto(0, 2, ramp(1.0, 20.0)),
            auto(0, 3, ramp(0.1, 200.0)),
            auto(0, 4, ramp(1.0, 2000.0)),
            auto(1, 0, ramp(16.0, 1.0)),
            auto(1, 1, ramp(1.0, 64.0)),
            auto(2, 4, ramp(1.0, 20.0)),
            auto(2, 5, ramp(0.1, 200.0)),
            auto(2, 6, ramp(1.0, 2000.0)),
        ])
        .unwrap()
        .with_pan(0.3)
        .unwrap()
        .with_mix_automation(mix)
        .unwrap();
    controller.set_track_pattern(4, Some(everything)).unwrap();
    let buses = engine::Buses {
        curves: [
            Some(ramp(0.0, 0.95)),
            Some(ramp(1.0, 0.0)),
            Some(ramp(0.0, 1.0)),
            Some(ramp(1.0, 0.0)),
            Some(ramp(0.2, 1.0)),
        ],
        ..engine::Buses::default()
    };
    controller.set_buses(buses).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(
        n, 0,
        "reservas con todo automatizado (efectos, mezcla y buses)"
    );
    // Sin las curvas de los buses: vuelven suavizados a sus valores fijos.
    controller.set_buses(engine::Buses::default()).unwrap();
    controller.set_track_pattern(4, None).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar las curvas de los buses");
    controller.collect_garbage();

    // Curvas por golpe: el pitch y el formante de la pista y la forma de
    // los cortes (con `length` y un bucle con fundido), con retrigger.
    let mut curves = [None; engine::SHAPE_PARAMS];
    for (i, curve) in curves.iter_mut().enumerate() {
        let (lo, hi) = [
            (0.0, 50.0),
            (0.0, 80.0),
            (-1.0, 1.0),
            (0.05, 1.0),
            (0.0, 20.0),
            (-24.0, 12.0),
            (5.0, 400.0),
            (-6.0, 6.0),
        ][i];
        *curve = Some(ramp(lo, hi));
    }
    let shaped = engine::SliceShape {
        play: engine::PlayMode::Loop,
        curves,
        ..engine::SliceShape::DEFAULT
    };
    let per_hit = Pattern::from_bars(sample.clone(), &slices, &bars[..1])
        .unwrap()
        .with_shapes(&[shaped, shaped, shaped, shaped])
        .unwrap()
        .with_gate(true)
        .with_formant(Some(0.0))
        .unwrap()
        .with_formant_curve(Some(ramp(-6.0, 6.0)))
        .unwrap()
        .with_pitch_curve(Some(engine::Curve::Lfo {
            min: -12.0,
            max: 12.0,
            rate: engine::LfoRate::Steps(8.0),
        }))
        .unwrap();
    controller.set_track_pattern(3, Some(per_hit)).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con curvas por golpe");
    controller.set_track_pattern(3, None).unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al quitar las curvas por golpe");
    controller.collect_garbage();

    // Efectos por paso: con una rampa de golpe, retrigger, reverse y
    // pitch, juntos con los de su corte (uno sustituido y otro detrás).
    let step_chain = engine::SliceFx::new(
        &[Fx::lowpass(300.0), Fx::bitcrush(6, 2)],
        &[engine::Automation {
            fx: 0,
            param: 0,
            curve: engine::Curve::Hit {
                from: 300.0,
                to: 9000.0,
                steps: 2.0,
            },
        }],
    )
    .unwrap();
    let slice_chain =
        engine::SliceFx::new(&[Fx::lowpass(2000.0), Fx::distortion(3.0, 0.5)], &[]).unwrap();
    let stepped: Vec<Option<Step>> = (0..STEPS)
        .map(|i| {
            let step = Step::new(i % 2).with_fx((i % 3 == 0).then_some(step_chain));
            Some(match i % 4 {
                0 => step.with_retrig(3),
                1 => step.reversed(),
                2 => step.with_pitch(5.0),
                _ => step,
            })
        })
        .collect();
    let with_steps = Pattern::from_steps(sample.clone(), &slices, stepped)
        .unwrap()
        .with_slice_fx(&[Some(slice_chain), None])
        .unwrap();
    controller.set_track_pattern(2, Some(with_steps)).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con efectos por paso");
    controller.set_track_pattern(2, None).unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(
        n, 0,
        "reservas al quitar los efectos por paso con sus colas"
    );
    controller.collect_garbage();

    // Sintetizadores: un acid mono con accents, slides y una rampa del
    // corte, y uno polifónico con unison de 7, acordes y un LFO; notas en
    // vivo y sus note off; choke entre los dos, y quitarlos.
    let silence = Arc::new(Sample::silence(RATE));
    let one = Slices::grid(&silence, 1);
    let acid_steps: Vec<Option<Step>> = (0..STEPS)
        .map(|k| {
            let step = Step::new(0).with_pitch([0.0, 12.0, 3.0, -5.0][k % 4]);
            let mut step = if k % 3 == 0 { step.accented() } else { step };
            // El sub de algunas notas: nivel, divisor, forma y pan.
            if k % 4 == 2 {
                step.sub = Some(engine::synth::SubNote {
                    level: Some(0.7),
                    div: Some(3),
                    wave: Some(engine::synth::Wave::Sine),
                    pan: Some(-0.5),
                    drive: Some(0.4),
                });
            }
            Some(if k % 4 == 1 { step.slid() } else { step })
        })
        .collect();
    let mut curves = [None; engine::synth::PARAM_COUNT];
    curves[engine::synth::CUTOFF] = Some(engine::Curve::Ramp {
        from: 200.0,
        to: 4000.0,
        steps: 16.0,
    });
    let acid = Pattern::from_steps(silence.clone(), &one, acid_steps)
        .unwrap()
        .with_synth(Some(engine::synth::acid::patch(36.0)), curves)
        .unwrap()
        .with_choke(Some(3))
        .unwrap()
        .with_fx(&[Fx::lowpass(5000.0)])
        .unwrap();
    let mut poly = engine::synth::Patch::new()
        .with(engine::synth::DETUNE, 20.0)
        .with(engine::synth::SPREAD, 0.7)
        .with(engine::synth::NOISE, 0.1)
        .with(engine::synth::SUB, 0.3)
        .with(engine::synth::SUB_PAN, 0.6)
        .with(engine::synth::SUB_DRIVE, 0.3);
    poly.sub_div = 3;
    poly.sub_wave = engine::synth::Wave::Triangle;
    poly.unison = 7;
    poly.voices = 8;
    poly.filter = engine::synth::FilterMode::Ladder;
    let mut lfo = [None; engine::synth::PARAM_COUNT];
    lfo[engine::synth::RESONANCE] = Some(engine::Curve::Lfo {
        min: 0.1,
        max: 0.9,
        rate: engine::LfoRate::Hz(3.0),
    });
    let chords: Vec<Option<Step>> = (0..STEPS)
        .map(|k| (k % 2 == 0).then(|| Step::new(0).with_chord(&[3.0, 7.0, 10.0]).with_hold(1)))
        .collect();
    let pads = Pattern::from_steps(silence.clone(), &one, chords)
        .unwrap()
        .with_synth(Some(poly), lfo)
        .unwrap()
        .with_choke(Some(3))
        .unwrap()
        .with_midi(Some((2, 48)))
        .unwrap();
    // Un sub: notas pegadas y ligadas, saturación antes del filtro y una
    // rampa de `tone`.
    let mut sub = engine::synth::sub::patch(24.0);
    engine::synth::sub::param("drive")
        .unwrap()
        .set(&mut sub, 0.5);
    let mut tone = [None; engine::synth::PARAM_COUNT];
    tone[engine::synth::CUTOFF] = Some(engine::Curve::Ramp {
        from: 80.0,
        to: 1500.0,
        steps: 8.0,
    });
    let sub_steps: Vec<Option<Step>> = (0..STEPS)
        .map(|k| {
            let step = Step::new(0).with_pitch([0.0, 7.0, 12.0, 5.0][k % 4]);
            Some(if k % 4 == 2 { step.slid() } else { step })
        })
        .collect();
    let sub = Pattern::from_steps(silence.clone(), &one, sub_steps)
        .unwrap()
        .with_synth(Some(sub), tone)
        .unwrap();
    controller.set_track_pattern(4, Some(sub)).unwrap();
    // Un subharm a plena carga: 8 voces, las seis capas sonando, abiertas
    // y con divisores distintos, con acordes y notas ligadas.
    let mut full = engine::synth::subharm::patch(36.0);
    engine::synth::subharm::param("voices")
        .unwrap()
        .set(&mut full, 8.0);
    full.layers = Some(std::array::from_fn(|i| engine::synth::Layer {
        div: [1, 2, 3, 5, 7, 16][i],
        rdiv: [4, 3, 5, 7, 2, 16][i],
        pan: [-0.8, 0.8, -0.4, 0.4, -1.0, 1.0][i],
        level: 1.0,
    }));
    let harm_steps: Vec<Option<Step>> = (0..STEPS)
        .map(|k| {
            Some(
                Step::new(0)
                    .with_chord(&[0.0, 7.0, 12.0, 19.0])
                    .with_hold(if k % 2 == 0 { 1 } else { 0 }),
            )
        })
        .collect();
    let harm = Pattern::from_steps(silence.clone(), &one, harm_steps)
        .unwrap()
        .with_synth(Some(full), [None; engine::synth::PARAM_COUNT])
        .unwrap();
    controller.set_track_pattern(3, Some(harm)).unwrap();
    controller.set_track_pattern(5, Some(acid)).unwrap();
    controller.set_track_pattern(6, Some(pads)).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con sintetizadores");
    let status = controller.status();
    assert_eq!(status.tracks[3].voices, 8, "el subharm, con sus 8 voces");
    // La pista 4 aún suelta lo que tocaba antes: al menos la voz del sub.
    assert!(status.tracks[4].voices >= 1, "el sub suena");
    let voices = (status.tracks[5].voices, status.tracks[6].voices);
    assert!(voices.0 == 1 && voices.1 >= 4, "voces: {voices:?}");
    for key in 0..10 {
        controller
            .synth_note_on(7, poly, key as f32, 0.8, key)
            .unwrap();
    }
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con notas en vivo del sintetizador");
    for key in 0..10 {
        controller.note_off(7, key).unwrap();
    }
    // Expresión por nota (MPE): bend, presión y slide en cada voz.
    let mut expressive = poly;
    expressive.expr = [
        Some(engine::synth::ExprMap {
            target: engine::synth::ExprTarget::Pitch,
            range: 12.0,
            curve: 1.0,
        }),
        Some(engine::synth::ExprMap {
            target: engine::synth::ExprTarget::Param(engine::synth::CUTOFF),
            range: 3.0,
            curve: 2.0,
        }),
        Some(engine::synth::ExprMap {
            target: engine::synth::ExprTarget::Gain,
            range: 0.5,
            curve: 1.0,
        }),
    ];
    for key in 0..8 {
        controller
            .synth_note_on_expr(7, expressive, key as f32, 0.8, key, [1.0, 0.2, 0.5])
            .unwrap();
    }
    let n = counted(|| {
        for i in 0..100 {
            for key in 0..8u8 {
                let x = (i + key as usize) as f32 / 100.0;
                controller.note_mod(7, key, 0, 4.0 * x - 2.0).unwrap();
                controller.note_mod(7, key, 1, x.min(1.0)).unwrap();
            }
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con expresión por nota");
    for key in 0..8 {
        controller.note_off(7, key).unwrap();
    }
    controller.set_track_pattern(3, None).unwrap();
    controller.set_track_pattern(4, None).unwrap();
    controller.set_track_pattern(5, None).unwrap();
    controller.set_track_pattern(6, None).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al soltar y quitar los sintetizadores");
    controller.collect_garbage();
    let _ = controller.midi_events().count();

    // Un sh101, con el filtro a la frecuencia del motor y al doble: notas
    // ligadas y separadas, el sub en pulso al 25 %, ruido y pulso, el LFO
    // (al azar, sincronizado al compás) al PWM, la altura y el corte, y la
    // deriva; luego teclas en vivo que se ligan y vuelven a la anterior.
    for quality in [1.0, 2.0] {
        let mut sh = engine::synth::sh101::patch(36.0)
            .with(engine::synth::SUB, 0.6)
            .with(engine::synth::RESONANCE, 0.9);
        for (name, value) in [
            ("pulse", 0.5),
            ("noise", 0.2),
            ("glide", 60.0),
            ("quality", quality),
            ("pwm_amt", 0.6),
            ("lfo_pitch", 0.5),
            ("lfo_filter", 1.0),
            ("lfo_sync", 3.0),
            ("drift", 1.0),
        ] {
            engine::synth::sh101::param(name)
                .unwrap()
                .set(&mut sh, value);
        }
        sh.sub_div = 4;
        sh.sub_wave = engine::synth::Wave::Pulse25;
        let analog = sh.analog.as_mut().unwrap();
        analog.glide = engine::synth::GlideMode::Auto;
        analog.pwm = engine::synth::PwmSource::Lfo;
        analog.lfo_wave = engine::synth::LfoWave::Random;
        let sh_steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| {
                let step = Step::new(0).with_pitch([0.0, 12.0, 7.0, 3.0][k % 4]);
                Some(if k % 4 == 1 { step.slid() } else { step })
            })
            .collect();
        let mut sweep = [None; engine::synth::PARAM_COUNT];
        sweep[engine::synth::CUTOFF] = Some(engine::Curve::Ramp {
            from: 100.0,
            to: 18_000.0,
            steps: 16.0,
        });
        let pattern = Pattern::from_steps(silence.clone(), &one, sh_steps)
            .unwrap()
            .with_synth(Some(sh), sweep)
            .unwrap();
        controller.set_track_pattern(3, Some(pattern)).unwrap();
        let n = counted(|| {
            for _ in 0..400 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con un sh101 (quality {quality})");
        // (La pista 3 aún suelta las voces del subharm.)
        assert!(controller.status().tracks[3].voices >= 1, "el sh101 suena");
        controller.set_track_pattern(3, None).unwrap();
        for key in 0..20 {
            controller
                .synth_note_on(7, sh, key as f32, 0.8, key)
                .unwrap();
        }
        let n = counted(|| {
            for _ in 0..100 {
                engine.process(&mut out, 2);
            }
        });
        for key in (0..20).rev() {
            controller.note_off(7, key).unwrap();
        }
        let n = n + counted(|| {
            for _ in 0..200 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(
            n, 0,
            "reservas con notas en vivo del sh101 (quality {quality})"
        );
        controller.collect_garbage();
    }

    // Un FM a plena polifonía: acordes de cuatro notas en cada paso (roban
    // voces), realimentación, curvas en el índice y el fino, otro patch
    // encima al compás, quitarlo con voces sonando y notas en vivo.
    {
        let mut fmp = engine::synth::fm::patch(48.0);
        for (name, value) in [
            ("fb", 0.8),
            ("nivel2", 0.9),
            ("d2", 200.0),
            ("cutoff", 6000.0),
        ] {
            engine::synth::fm::param(name).unwrap().set(&mut fmp, value);
        }
        let fm_steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| {
                let mut step = Step::new(0).with_pitch([0.0, 5.0, 7.0, 12.0][k % 4]);
                step.chord = [Some(3.0), Some(7.0), Some(10.0)];
                Some(if k % 4 == 2 { step.accented() } else { step })
            })
            .collect();
        let mut curves = [None; engine::synth::PARAM_COUNT];
        curves[engine::synth::OP_LEVEL[1]] = Some(engine::Curve::Lfo {
            min: 0.0,
            max: 1.0,
            rate: engine::LfoRate::Steps(4.0),
        });
        curves[engine::synth::OP_FINE[0]] = Some(engine::Curve::Ramp {
            from: -50.0,
            to: 50.0,
            steps: 8.0,
        });
        curves[engine::synth::FEEDBACK] = Some(engine::Curve::Ramp {
            from: 0.0,
            to: 1.0,
            steps: 16.0,
        });
        let pattern = |patch| {
            Pattern::from_steps(silence.clone(), &one, fm_steps.clone())
                .unwrap()
                .with_synth(Some(patch), curves)
                .unwrap()
        };
        controller.set_track_pattern(3, Some(pattern(fmp))).unwrap();
        let n = counted(|| {
            for _ in 0..400 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con un FM a plena polifonía");
        assert!(controller.status().tracks[3].voices >= 4, "el FM suena");
        let mut other = fmp;
        engine::synth::fm::param("ratio2")
            .unwrap()
            .set(&mut other, 3.5);
        engine::synth::fm::param("algoritmo")
            .unwrap()
            .set(&mut other, ALGORITHM_LAST);
        controller
            .set_track_pattern(3, Some(pattern(other)))
            .unwrap();
        let mut n = counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        controller.set_track_pattern(3, None).unwrap();
        n += counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        for k in 0..24u8 {
            controller
                .synth_note_on(7, fmp, (k % 12) as f32, 0.8, 50 + k % 12)
                .unwrap();
            if k % 3 == 2 {
                controller.note_off(7, 50 + (k - 1) % 12).unwrap();
            }
            n += counted(|| engine.process(&mut out, 2));
        }
        n += counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(
            n, 0,
            "reservas al cambiar y quitar el FM y con notas en vivo"
        );
        controller.collect_garbage();
    }

    // Un bombo, con todo a la frecuencia del motor y al doble: un golpe en
    // cada paso (choke) y con retrigger (redisparos muy seguidos), accent y
    // slide, curvas en el barrido, el decay y el click, saturación y paso
    // bajo; luego otro bombo encima (cambio de parámetros al compás), quitarlo
    // con golpes sonando y redisparos en vivo.
    for quality in [1.0, 2.0] {
        let mut bd = engine::synth::kick::patch(31.0);
        for (name, value) in [
            ("quality", quality),
            ("drive", 1.0),
            ("click", 1.0),
            ("body", 0.5),
            ("tail", 30.0),
            ("cutoff", 3000.0),
            ("pan", 0.3),
            ("phase", 90.0),
            ("choke", 2.0),
        ] {
            engine::synth::kick::param(name)
                .unwrap()
                .set(&mut bd, value);
        }
        let bd_steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| {
                let step = Step::new(0).with_pitch([0.0, 12.0, 0.0, -5.0][k % 4]);
                Some(match k % 4 {
                    1 => step.slid(),
                    2 => step.accented(),
                    3 => Step { retrig: 16, ..step },
                    _ => step,
                })
            })
            .collect();
        let mut curves = [None; engine::synth::PARAM_COUNT];
        curves[engine::synth::SWEEP] = Some(engine::Curve::Ramp {
            from: 60.0,
            to: 900.0,
            steps: 8.0,
        });
        curves[engine::synth::KICK_DECAY] = Some(engine::Curve::Lfo {
            min: 10.0,
            max: 2000.0,
            rate: engine::LfoRate::Steps(4.0),
        });
        curves[engine::synth::CLICK] = Some(engine::Curve::Ramp {
            from: 0.0,
            to: 1.0,
            steps: 4.0,
        });
        let pattern = |patch| {
            Pattern::from_steps(silence.clone(), &one, bd_steps.clone())
                .unwrap()
                .with_synth(Some(patch), curves)
                .unwrap()
        };
        controller.set_track_pattern(3, Some(pattern(bd))).unwrap();
        let n = counted(|| {
            for _ in 0..400 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con un bombo (quality {quality})");
        assert!(controller.status().tracks[3].voices >= 1, "el bombo suena");
        let mut other = bd;
        engine::synth::kick::param("sweep_t")
            .unwrap()
            .set(&mut other, 400.0);
        controller
            .set_track_pattern(3, Some(pattern(other)))
            .unwrap();
        let n = counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        controller.set_track_pattern(3, None).unwrap();
        let n = n + counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas al cambiar y quitar el bombo");
        controller.collect_garbage();
        let mut n = 0;
        for k in 0..64u8 {
            controller
                .synth_note_on(7, bd, (k % 12) as f32, 0.8, 40 + k % 8)
                .unwrap();
            if k % 8 == 7 {
                controller.note_off(7, 40 + k % 8).unwrap();
            }
            n += counted(|| engine.process(&mut out, 2));
        }
        n += counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con golpes en vivo del bombo");
        controller.collect_garbage();
    }

    // La percusión (caja, charles, palmas), al doble y sin sobremuestreo,
    // con variación: un golpe en cada paso, abierto y cerrado (choke), con
    // redisparos de 16 por paso, accent y slide, lo que cambia cada paso,
    // curvas en sus parámetros; luego otro encima (cambio de parámetros al
    // compás), quitarla con golpes sonando y golpes en vivo.
    for quality in [1.0, 2.0] {
        let presets = [
            &engine::synth::snare::PRESET,
            &engine::synth::hat::PRESET,
            &engine::synth::clap::PRESET,
        ];
        for preset in presets {
            let mut drum = preset.patch(preset.root as f32);
            for (name, value) in [
                ("quality", quality),
                ("drive", 1.0),
                ("variacion", 1.0),
                ("choke", 2.0),
                ("pan", -0.4),
            ] {
                preset.param(name).unwrap().set(&mut drum, value);
            }
            drum.seed = 9;
            let decay = engine::synth::KICK_DECAY;
            let drum_steps: Vec<Option<Step>> = (0..STEPS)
                .map(|k| {
                    let mut step = Step::new(0).with_pitch([0.0, 7.0, 0.0, -5.0][k % 4]);
                    let mut note = engine::synth::perc::DrumNote {
                        open: k % 2 == 0,
                        ..Default::default()
                    };
                    note.put(decay, 20.0 + 10.0 * k as f32).unwrap();
                    step.drum = Some(note);
                    // Un redoble de 16 con rampa de volumen, tono y decay.
                    let mut ramp = engine::ratchet::Ramp {
                        gain: Some((0.2, 1.0)),
                        semitones: Some((0.0, 7.0)),
                        target: engine::ratchet::RampTarget::Drum,
                        ..Default::default()
                    };
                    ramp.put(decay, 10.0, 300.0).unwrap();
                    Some(match k % 4 {
                        1 => step.slid(),
                        2 => step.accented(),
                        3 => Step {
                            retrig: 16,
                            ramp: Some(ramp),
                            ..step
                        },
                        _ => step,
                    })
                })
                .collect();
            let mut curves = [None; engine::synth::PARAM_COUNT];
            curves[engine::synth::CLICK_TONE] = Some(engine::Curve::Lfo {
                min: 300.0,
                max: 12_000.0,
                rate: engine::LfoRate::Steps(4.0),
            });
            curves[engine::synth::DRIVE] = Some(engine::Curve::Ramp {
                from: 0.0,
                to: 1.0,
                steps: 8.0,
            });
            curves[engine::synth::METAL] = Some(engine::Curve::Ramp {
                from: 0.25,
                to: 4.0,
                steps: 8.0,
            });
            let pattern = |patch| {
                Pattern::from_steps(silence.clone(), &one, drum_steps.clone())
                    .unwrap()
                    .with_synth(Some(patch), curves)
                    .unwrap()
            };
            controller
                .set_track_pattern(3, Some(pattern(drum)))
                .unwrap();
            let n = counted(|| {
                for _ in 0..400 {
                    engine.process(&mut out, 2);
                }
            });
            assert_eq!(n, 0, "reservas con {} (quality {quality})", preset.name);
            assert!(
                controller.status().tracks[3].voices >= 1,
                "{} suena",
                preset.name
            );
            let mut other = drum;
            other.params[engine::synth::SNAP_DECAY] = 900.0;
            other.params[engine::synth::OPEN_DECAY] = 2000.0;
            controller
                .set_track_pattern(3, Some(pattern(other)))
                .unwrap();
            let n = counted(|| {
                for _ in 0..300 {
                    engine.process(&mut out, 2);
                }
            });
            controller.set_track_pattern(3, None).unwrap();
            let n = n + counted(|| {
                for _ in 0..300 {
                    engine.process(&mut out, 2);
                }
            });
            assert_eq!(n, 0, "reservas al cambiar y quitar {}", preset.name);
            controller.collect_garbage();
            let mut n = 0;
            for k in 0..64u8 {
                controller
                    .synth_note_on(7, drum, (k % 12) as f32, 0.8, 40 + k % 8)
                    .unwrap();
                if k % 8 == 7 {
                    controller.note_off(7, 40 + k % 8).unwrap();
                }
                n += counted(|| engine.process(&mut out, 2));
            }
            n += counted(|| {
                for _ in 0..300 {
                    engine.process(&mut out, 2);
                }
            });
            assert_eq!(n, 0, "reservas con golpes en vivo de {}", preset.name);
            controller.collect_garbage();
        }
    }

    // Rampa de tempo y cambio de compás.
    controller
        .set_tempo_ramp(engine::TempoRamp {
            from: 150.0,
            to: 180.0,
            bars: 2,
        })
        .unwrap();
    controller
        .set_meter(engine::Meter::new(7, 8).unwrap())
        .unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con rampa de tempo y compás de 7/8");

    // La posición se publica en cada bloque (un atómico): sin reservas.
    assert!(controller.position().is_some());

    controller.stop().unwrap();
    controller.start().unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al parar y arrancar");

    // Grupos: dos pistas a uno con compresor, un filtro que sigue a una
    // macro, un EQ dinámico que escucha a la pista 6 y envíos con curva;
    // otra a un segundo grupo con distorsión. Las macros se mueven en vivo.
    let macro_cutoff = engine::Automation {
        fx: 1,
        param: 0,
        curve: engine::Curve::Macro {
            index: 0,
            from: 300.0,
            to: 8000.0,
        },
    };
    let glue = engine::Group::new()
        .with_fx(&[
            Fx::compressor(-24.0, 4.0),
            Fx::lowpass(2000.0),
            Fx::DynEq(engine::DynEqParams::new(200.0).with_sidechain(6)),
        ])
        .unwrap()
        .with_automation(&[macro_cutoff])
        .unwrap()
        .with_sends([0.3, 0.5])
        .unwrap()
        .with_mix_automation({
            let mut curves = [None; engine::MIX_PARAMS];
            curves[engine::MIX_GAIN] = Some(engine::Curve::Lfo {
                min: 0.5,
                max: 1.0,
                rate: engine::LfoRate::Hz(2.0),
            });
            curves[engine::MIX_PAN] = Some(engine::Curve::Macro {
                index: 1,
                from: -1.0,
                to: 1.0,
            });
            curves
        })
        .unwrap();
    let mut groups = engine::Groups::new();
    groups.groups[0] = Some(glue);
    groups.groups[1] = Some(
        engine::Group::new()
            .with_fx(&[Fx::distortion(6.0, 0.5)])
            .unwrap(),
    );
    groups.member[0] = Some(0);
    groups.member[5] = Some(0);
    groups.member[3] = Some(1);
    let mut batch = engine::Batch::new();
    batch
        .set_groups(groups)
        .set_macros([0.5; engine::MAX_MACROS]);
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for k in 0..400 {
            if k % 10 == 0 {
                controller
                    .set_macro(k / 10 % 2, (k % 70) as f32 / 70.0)
                    .unwrap();
            }
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con grupos y macros");

    // Mandos MIDI: uno por cada clase de destino (efecto de pista, volumen,
    // envío, bus y sintetizador), uno sobre una curva, moviéndose en vivo y
    // soltándose (vuelta de la curva), y una tabla nueva al compás.
    let knob = |target, latch| {
        Some(engine::KnobMap {
            target,
            min: 0.1,
            max: 1.0,
            curve: engine::KnobCurve::Log,
            latch,
        })
    };
    let mut knobs = [None; engine::MAX_KNOBS];
    knobs[0] = knob(
        engine::KnobTarget::Fx {
            track: 0,
            slot: 0,
            param: 0,
        },
        true,
    );
    knobs[1] = knob(
        engine::KnobTarget::Mix {
            track: 0,
            index: engine::MIX_GAIN as u8,
        },
        false,
    );
    knobs[2] = knob(
        engine::KnobTarget::Mix {
            track: 5,
            index: (engine::MIX_SEND + 1) as u8,
        },
        true,
    );
    knobs[3] = knob(
        engine::KnobTarget::Bus {
            param: engine::bus::REVERB_SIZE as u8,
        },
        true,
    );
    knobs[4] = knob(engine::KnobTarget::Synth { track: 7, param: 0 }, true);
    let mut batch = engine::Batch::new();
    batch.set_knobs(knobs);
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for k in 0..600 {
            if k < 200 && k % 5 == 0 {
                for i in 0..5 {
                    controller
                        .move_knob(i, ((k + 13 * i) % 100) as f32 / 100.0)
                        .unwrap();
                }
            }
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con mandos MIDI");

    // El gesto de ajustar un número con el ratón: entra ya sobre un efecto,
    // un volumen y un sintetizador (manda sobre un mando), se mueve a
    // 30 por segundo, se retira con un lote al compás y se quita ya.
    let n = counted(|| {
        for (k, target) in [
            engine::KnobTarget::Fx {
                track: 0,
                slot: 0,
                param: 0,
            },
            engine::KnobTarget::Mix {
                track: 3,
                index: engine::MIX_PAN as u8,
            },
            engine::KnobTarget::Synth { track: 7, param: 1 },
        ]
        .into_iter()
        .enumerate()
        {
            for step in 0..60 {
                if step % 2 == 0 {
                    controller
                        .gesture(0, knob(target, true), (step % 50) as f32 / 50.0)
                        .unwrap();
                }
                engine.process(&mut out, 2);
            }
            if k == 1 {
                controller.gesture(0, None, 0.0).unwrap();
            }
        }
    });
    assert_eq!(n, 0, "reservas con el gesto");
    let mut batch = engine::Batch::new();
    batch.release_gestures(1);
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al retirar el gesto con el lote");

    // Arrancar en un compás cualquiera (con la rampa de tempo: cuenta sus
    // compases de antes).
    controller.stop().unwrap();
    controller.start_at(1000).unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al arrancar en un compás");

    // Límite de voces entre pistas (roba la más antigua de cualquiera, al
    // bajarlo y con notas nuevas), pánico puntual y en pausa (con pads,
    // notas, sintetizador, granos y preescucha que no entran) y reanudar.
    let held: Vec<f32> = (0..24_000).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
    let held = Arc::new(Sample::from_interleaved(&held, 1, RATE, RATE).unwrap());
    controller.set_voice_limit(3).unwrap();
    for key in 0..6u8 {
        controller
            .note_on(6, &held, 0..24_000, instrument, key as f32, 0.8, 30 + key)
            .unwrap();
        controller
            .synth_note_on(7, poly, key as f32, 0.8, 30 + key)
            .unwrap();
    }
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con el límite de voces");
    controller.panic(false).unwrap();
    controller.play_slice_on(2, &sample, &slices, 1).unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con el pánico");
    controller.panic(true).unwrap();
    controller.play_slice_on(2, &sample, &slices, 1).unwrap();
    controller
        .note_on(6, &held, 0..24_000, instrument, 0.0, 0.8, 40)
        .unwrap();
    controller.synth_note_on(7, poly, 0.0, 0.8, 40).unwrap();
    controller
        .grain_on(1, &sample, 0..sample.frames(), 0.0, 1.0, 40)
        .unwrap();
    controller.preview_slice(&sample, &slices, 0).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas en la pausa del pánico");
    assert_eq!(engine.sounding_voices(), 0);
    controller.resume().unwrap();
    controller
        .set_voice_limit(engine::DEFAULT_VOICE_LIMIT)
        .unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al reanudar");

    // Variantes de duración: recortar en ms y en figuras, estirar (con
    // `^` y con `%`), sostener con el tramo en bucle (también al revés y con
    // retrigger), lo del paso sobre lo del corte, modo gate y un pad.
    let long: Vec<f32> = (0..24_000).map(|i| (i as f32 * 0.03).sin() * 0.3).collect();
    let long = Arc::new(Sample::from_interleaved(&long, 1, RATE, RATE).unwrap());
    let thirds = Slices::grid(&long, 3);
    let lasting = |gate: bool| {
        let mut steps = [None; STEPS];
        for (k, slot) in steps.iter_mut().enumerate() {
            let step = match k % 4 {
                0 => Step::new(0),
                1 => Step::new(1).with_pitch(5.0),
                2 => Step::new(2).with_kept_pitch(-3.0).reversed(),
                _ => Step::new(k % 3).with_retrig(2).with_hit(engine::HitShape {
                    dur: Some(engine::Dur::Note { num: 1, den: 32 }),
                    fit: Some(engine::Fit::Stretch),
                    ..engine::HitShape::default()
                }),
            };
            *slot = Some(step);
        }
        Pattern::from_steps(long.clone(), &thirds, steps)
            .unwrap()
            .with_gate(gate)
            .with_shapes(&[
                engine::SliceShape {
                    dur: Some(engine::Dur::Note { num: 1, den: 8 }),
                    release_ms: 20.0,
                    ..engine::SliceShape::DEFAULT
                },
                engine::SliceShape {
                    dur: Some(engine::Dur::Ms(300.0)),
                    fit: engine::Fit::Stretch,
                    ..engine::SliceShape::DEFAULT
                },
                engine::SliceShape {
                    dur: Some(engine::Dur::Bars(1)),
                    fit: engine::Fit::Loop,
                    loop_start_ms: Some(20.0),
                    loop_end_ms: Some(90.0),
                    crossfade_ms: 10.0,
                    ..engine::SliceShape::DEFAULT
                },
            ])
            .unwrap()
    };
    controller
        .set_track_pattern(4, Some(lasting(false)))
        .unwrap();
    controller
        .set_track_pattern(5, Some(lasting(true)))
        .unwrap();
    let n = counted(|| {
        for _ in 0..600 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con variantes de duración");
    controller
        .play_slice_shaped(
            4,
            &long,
            &thirds,
            2,
            engine::SliceShape {
                dur: Some(engine::Dur::Ms(500.0)),
                fit: engine::Fit::Loop,
                ..engine::SliceShape::DEFAULT
            },
        )
        .unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con un pad con duración");

    // Un corte como instrumento: solo su rango, con la desafinación
    // corregida, acordes, bucle dentro del corte, `keep` y notas en vivo.
    let third = thirds.only(1).unwrap();
    let range = third.get(0).unwrap();
    let mut tuned = engine::Instrument::new(4);
    tuned.tune = 0.3;
    tuned.sustain_loop = Some((range.start + 1000, range.start + 5000));
    tuned.crossfade = 400;
    let chords: Vec<Option<Step>> = (0..STEPS)
        .map(|k| {
            Some(
                Step::new(0)
                    .with_pitch(k as f32 - 8.0)
                    .with_chord(&[k as f32 - 4.0, k as f32 - 1.0])
                    .with_hold(2),
            )
        })
        .collect();
    let slice_instrument = |keep: bool| {
        Pattern::from_steps(long.clone(), &third, chords.clone())
            .unwrap()
            .with_instrument(Some(engine::Instrument { keep, ..tuned }))
            .unwrap()
    };
    controller
        .set_track_pattern(4, Some(slice_instrument(false)))
        .unwrap();
    controller
        .set_track_pattern(5, Some(slice_instrument(true)))
        .unwrap();
    for key in 0..3u8 {
        controller
            .note_on(
                4,
                &long,
                range.clone(),
                tuned,
                key as f32 * 4.0,
                0.7,
                50 + key,
            )
            .unwrap();
    }
    let n = counted(|| {
        for _ in 0..600 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con un corte como instrumento");
    for key in 0..3u8 {
        controller.note_off(4, 50 + key).unwrap();
    }
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al soltar las notas del corte");

    // Deformaciones en tiempo real: bend que cae y que sube (fijo, con una
    // curva por golpe y en las llaves del paso), con `^`, en bucle, con
    // `fit = loop`, al revés (`rev` del corte y del paso, con `'`) y con
    // retrigger; y un pad con bend.
    let bending = |gate: bool| {
        let mut steps = [None; STEPS];
        for (k, slot) in steps.iter_mut().enumerate() {
            let step = match k % 4 {
                0 => Step::new(0).with_pitch(7.0),
                1 => Step::new(1).reversed().with_retrig(3),
                2 => Step::new(2).with_hit(engine::HitShape {
                    bend: Some(12.0),
                    bend_ms: Some(30.0),
                    reverse: Some(true),
                    ..engine::HitShape::default()
                }),
                _ => Step::new(0).with_pitch(-24.0),
            };
            *slot = Some(step);
        }
        let mut curved = engine::SliceShape {
            bend_ms: 80.0,
            ..engine::SliceShape::DEFAULT
        };
        curved.curves[engine::SHAPE_BEND] = Some(engine::Curve::Ramp {
            from: -24.0,
            to: 24.0,
            steps: 16.0,
        });
        Pattern::from_steps(long.clone(), &thirds, steps)
            .unwrap()
            .with_gate(gate)
            .with_shapes(&[
                curved,
                engine::SliceShape {
                    bend: -36.0,
                    bend_ms: 5.0,
                    reverse: true,
                    play: engine::PlayMode::PingPong,
                    ..engine::SliceShape::DEFAULT
                },
                engine::SliceShape {
                    bend: -12.0,
                    dur: Some(engine::Dur::Ms(400.0)),
                    fit: engine::Fit::Loop,
                    ..engine::SliceShape::DEFAULT
                },
            ])
            .unwrap()
    };
    controller
        .set_track_pattern(4, Some(bending(false)))
        .unwrap();
    controller
        .set_track_pattern(5, Some(bending(true)))
        .unwrap();
    let n = counted(|| {
        for _ in 0..600 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con bend y rev");
    controller
        .play_slice_shaped(
            4,
            &long,
            &thirds,
            0,
            engine::SliceShape {
                bend: -12.0,
                bend_ms: 200.0,
                reverse: true,
                ..engine::SliceShape::DEFAULT
            },
        )
        .unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con un pad con bend");

    // Deformaciones precalculadas (warp y smear, del corte y del paso) y
    // formant por corte: cambiar los buffers al compás con los golpes
    // sonando, pads de cortes precalculados y soltar los patrones viejos.
    let deformed = |warp: f32, smear: f32| {
        let mut steps = [None; STEPS];
        for (k, slot) in steps.iter_mut().enumerate() {
            let step = match k % 4 {
                0 => Step::new(0),
                1 => Step::new(1).with_kept_pitch(4.0),
                2 => Step::new(2).with_hit(engine::HitShape {
                    smear: Some(smear),
                    ..engine::HitShape::default()
                }),
                _ => Step::new(0).reversed().with_retrig(2),
            };
            *slot = Some(step);
        }
        let pattern = Pattern::from_steps(long.clone(), &thirds, steps)
            .unwrap()
            .with_shapes(&[
                engine::SliceShape {
                    warp: Some(engine::Warp::midpoint(warp).unwrap()),
                    dur: Some(engine::Dur::Ms(300.0)),
                    fit: engine::Fit::Stretch,
                    ..engine::SliceShape::DEFAULT
                },
                engine::SliceShape {
                    formant: Some(-4.0),
                    smear,
                    ..engine::SliceShape::DEFAULT
                },
                engine::SliceShape {
                    formant: Some(3.0),
                    ..engine::SliceShape::DEFAULT
                },
            ])
            .unwrap();
        // Lo que haría el script al cargar (fuera de lo que se cuenta).
        let rendered = pattern
            .render_keys()
            .into_iter()
            .map(|k| (k, Arc::new(engine::deform::render(&long, &k))))
            .collect();
        pattern.with_rendered(rendered).unwrap()
    };
    controller
        .set_track_pattern(4, Some(deformed(0.3, 0.4)))
        .unwrap();
    controller
        .set_track_pattern(5, Some(deformed(0.6, 0.8)))
        .unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con cortes precalculados");
    // Otros buffers en pleno sonido: entran al compás y los viejos se van
    // a la cola de basura.
    controller
        .set_track_pattern(4, Some(deformed(0.7, 0.2)))
        .unwrap();
    controller
        .set_track_pattern(5, Some(deformed(0.2, 0.5)))
        .unwrap();
    for i in 0..3 {
        controller
            .play_slice_shaped(4, &long, &thirds, i, engine::SliceShape::DEFAULT)
            .unwrap();
    }
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(
        n, 0,
        "reservas al cambiar los buffers precalculados sonando"
    );

    // Lanes de automatización: varias a la vez (el corte del filtro de una
    // pista, su volumen, el bend de un corte por golpe) con las cuatro
    // curvas, y la tabla entera cambiada al compás con todo sonando.
    let lane_table = |shift: f32| {
        let point = |at: f64, value: f32, curve| engine::LanePoint { at, value, curve };
        let mut lanes = engine::Lanes::new();
        let curves = [
            engine::LaneCurve::Linear,
            engine::LaneCurve::Exp,
            engine::LaneCurve::Smooth,
            engine::LaneCurve::Step,
        ];
        for (i, curve) in curves.into_iter().enumerate() {
            let lane = engine::Lane::new(
                &[
                    point(0.0, 300.0 + shift, curve),
                    point(12.0, 6000.0, curve),
                    point(40.0, 800.0, curve),
                ],
                48.0,
                i == 1,
            )
            .unwrap()
            .with_timing(
                [
                    engine::LaneMode::Loop,
                    engine::LaneMode::Once,
                    engine::LaneMode::Hold,
                ][i % 3],
                i as f64 * 3.5,
                1000.0,
            )
            .unwrap();
            lanes.set(i, Some(lane)).unwrap();
        }
        let level = engine::Lane::new(
            &[
                point(0.0, 0.3, engine::LaneCurve::Smooth),
                point(20.0, 1.0, engine::LaneCurve::Step),
            ],
            24.0,
            false,
        )
        .unwrap();
        lanes.set(10, Some(level)).unwrap();
        let bend = engine::Lane::new(
            &[
                point(0.0, -12.0, engine::LaneCurve::Linear),
                point(30.0, 7.0, engine::LaneCurve::Linear),
            ],
            32.0,
            false,
        )
        .unwrap();
        lanes.set(31, Some(bend)).unwrap();
        lanes
    };
    let laned = |slot: u8| {
        let lane = |index: u8, min: f32, max: f32| engine::Curve::Lane { index, min, max };
        let mut mix = [None; engine::MIX_PARAMS];
        mix[engine::MIX_GAIN] = Some(lane(10, 0.3, 1.0));
        let mut shape = engine::SliceShape::DEFAULT;
        shape.curves[engine::SHAPE_BEND] = Some(lane(31, -12.0, 7.0));
        Pattern::from_steps(long.clone(), &thirds, [Some(Step::new(0)); STEPS])
            .unwrap()
            .with_fx(&[Fx::lowpass(1000.0), Fx::highpass(100.0)])
            .unwrap()
            .with_automation(&[
                engine::Automation {
                    fx: 0,
                    param: 0,
                    curve: lane(slot, 300.0, 6000.0),
                },
                engine::Automation {
                    fx: 1,
                    param: 0,
                    curve: lane(slot + 1, 300.0, 6000.0),
                },
            ])
            .unwrap()
            .with_mix_automation(mix)
            .unwrap()
            .with_shapes(&[shape, shape, shape])
            .unwrap()
    };
    let mut batch = engine::Batch::new();
    batch
        .set_lanes(lane_table(0.0))
        .set_pattern(4, Some(laned(0)))
        .set_pattern(5, Some(laned(2)));
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con lanes sonando");
    // Y lo publicó (un atómico por lane, dentro de lo que se ha contado).
    let published = controller.status();
    assert!(published.lanes[10].is_some() && published.lanes[31].is_some());
    assert!(published.lanes[20].is_none());
    let mut batch = engine::Batch::new();
    batch
        .set_lanes(lane_table(50.0))
        .set_pattern(4, Some(laned(2)));
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..400 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al cambiar la tabla de lanes sonando");

    // Ajustar números en vivo: los valores de los puntos de las lanes y los
    // valores por golpe de un patrón entran ya (sin esperar al compás), a
    // 60 por segundo, con todo sonando.
    let mut tables: Vec<Box<engine::Lanes>> = (0..40)
        .map(|k| Box::new(lane_table(k as f32 * 10.0)))
        .collect();
    let mut patterns: Vec<Pattern> = (0..40).map(|k| laned((k % 2) as u8 * 2)).collect();
    // (Solo cuenta el motor: el hilo de control suelta las tablas y los
    // patrones viejos al recoger la basura.)
    let mut n = 0;
    for (table, pattern) in tables.drain(..).zip(patterns.drain(..)) {
        controller.set_lanes_now(table).unwrap();
        controller.set_pattern_now(4, pattern).unwrap();
        n += counted(|| {
            for _ in 0..2 {
                engine.process(&mut out, 2);
            }
        });
    }
    assert_eq!(n, 0, "reservas con lanes y patrones en vivo");

    // El gesto en varias ranuras a la vez (efecto, volumen, envío, bus y
    // sintetizador) por la cola que junta los valores, más deprisa que su
    // ritmo y con la cola de órdenes llena a ratos; una ranura quitada a
    // mitad, y el parámetro desapareciendo mientras se mueve (la pista 4
    // pasa a un patrón con un solo efecto y la 5 se queda sin patrón).
    let one_fx = Pattern::from_steps(long.clone(), &thirds, [Some(Step::new(0)); STEPS])
        .unwrap()
        .with_fx(&[Fx::lowpass(1000.0)])
        .unwrap();
    let mut one_fx = Some(one_fx);
    let live = |target| engine::KnobMap {
        target,
        min: 0.1,
        max: 1.0,
        curve: engine::KnobCurve::Log,
        latch: true,
    };
    let targets = [
        engine::KnobTarget::Fx {
            track: 4,
            slot: 1,
            param: 0,
        },
        engine::KnobTarget::Mix {
            track: 5,
            index: engine::MIX_GAIN as u8,
        },
        engine::KnobTarget::Mix {
            track: 4,
            index: (engine::MIX_SEND + 1) as u8,
        },
        engine::KnobTarget::Bus {
            param: engine::bus::DELAY_LEVEL as u8,
        },
        engine::KnobTarget::Synth { track: 7, param: 0 },
    ];
    let mut queue = engine::LiveQueue::default();
    let start = std::time::Instant::now();
    // (Solo cuenta el motor: mandar recoge la basura de antes en este hilo.)
    let mut n = 0;
    for k in 0..400u32 {
        // Un valor nuevo cada 4 ms en cada ranura (la cola los junta a 60
        // por segundo).
        let now = start + std::time::Duration::from_millis(4 * k as u64);
        for (slot, target) in targets.iter().enumerate() {
            if slot == 2 && k == 200 {
                queue.clear(slot);
            } else if slot != 2 || k < 200 {
                queue.set(
                    slot,
                    live(*target),
                    ((k as usize + 7 * slot) % 40) as f32 / 40.0,
                );
            }
        }
        if k % 50 == 10 {
            // La cola de órdenes, llena: lo del gesto espera.
            while controller.move_knob(9, 0.5).is_ok() {}
        }
        queue.flush(&mut controller, now, false);
        if k == 100 {
            controller.set_track_pattern(4, one_fx.take()).unwrap();
            controller.set_track_pattern(5, None).unwrap();
        }
        n += counted(|| engine.process(&mut out, 2));
    }
    for slot in 0..targets.len() {
        queue.clear(slot);
    }
    queue.flush(&mut controller, start, true);
    n += counted(|| {
        for _ in 0..50 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con el gesto en varias ranuras");
    assert!(queue.counts().0 > 0 && queue.counts().1 > 0);
    let mut batch = engine::Batch::new();
    batch
        .set_pattern(4, Some(laned(0)))
        .set_pattern(5, Some(laned(2)));
    controller.apply(batch).unwrap();

    // Visualizaciones: apagadas, el motor no escribe en sus colas; todas
    // encendidas (las 8 pistas y el master), sin vaciarlas (se llenan y
    // descartan) y vaciándolas desde aquí.
    let mut seen = Vec::new();
    for source in 0..engine::VIZ_SOURCES {
        controller.viz_samples(source, &mut seen);
    }
    assert!(seen.is_empty(), "con las visualizaciones apagadas, nada");
    let mut batch = engine::Batch::new();
    batch.set_viz([true; engine::VIZ_SOURCES]);
    controller.apply(batch).unwrap();
    let n = counted(|| {
        for _ in 0..600 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con las visualizaciones encendidas y llenas");
    let mut drained = Vec::with_capacity(engine::VIZ_CAPACITY);
    for _ in 0..20 {
        let n = counted(|| {
            for _ in 0..8 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con las visualizaciones vaciándose");
        drained.clear();
        controller.viz_samples(engine::VIZ_MASTER, &mut drained);
        assert!(!drained.is_empty());
    }

    // La cola estéreo del master (la ventana del espectro estéreo):
    // encendida y llena (sin vaciar), vaciándose desde aquí, y encendida y
    // apagada en pleno sonido (la ventana que se abre y se cierra), sin
    // reservas en el hilo de audio.
    controller.set_stereo_viz(true);
    let n = counted(|| {
        for _ in 0..600 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con la cola estéreo encendida y llena");
    let mut left = Vec::with_capacity(engine::STEREO_FRAMES);
    let mut right = Vec::with_capacity(engine::STEREO_FRAMES);
    controller.stereo_samples(&mut left, &mut right);
    assert_eq!(left.len(), engine::STEREO_FRAMES);
    for round in 0..40 {
        let n = counted(|| {
            for _ in 0..8 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con la cola estéreo vaciándose");
        left.clear();
        right.clear();
        controller.stereo_samples(&mut left, &mut right);
        assert!(!left.is_empty() && left.len() == right.len());
        // Cada pocas vueltas, la ventana se cierra y se vuelve a abrir.
        if round % 5 == 4 {
            controller.set_stereo_viz(false);
            let n = counted(|| {
                for _ in 0..8 {
                    engine.process(&mut out, 2);
                }
            });
            assert_eq!(n, 0, "reservas con la cola estéreo apagada");
            left.clear();
            controller.stereo_samples(&mut left, &mut right);
            assert!(left.is_empty(), "apagada, el motor no escribe");
            controller.set_stereo_viz(true);
        }
    }
    controller.set_stereo_viz(false);

    // Sidechain entre pistas: por patrón (la 3 con los golpes de la 6),
    // por audio antes del volumen con filtro del detector (la 4) y después
    // con banda (la 5), con el origen en mute y sin mute, y cambiando de
    // parámetros al compás; y las colas de las pistas (el panel de
    // choques) encendiéndose y apagándose en pleno sonido.
    let ducking = |fx: engine::DuckParams| {
        Pattern::from_bars(sample.clone(), &slices, &bars[..1])
            .unwrap()
            .with_fx(&[Fx::Duck(fx)])
            .unwrap()
    };
    let by_pattern = engine::DuckParams {
        depth_db: -12.0,
        curve: engine::DuckCurve::Smooth,
        ..engine::DuckParams::new(6)
    };
    let by_audio = engine::DuckParams {
        threshold_db: -50.0,
        filter_hz: 150.0,
        ..engine::DuckParams::new(6).audio()
    };
    let banded = engine::DuckParams {
        tap: engine::DuckTap::Post,
        band_hz: 200.0,
        ..by_audio
    };
    // La 6 dispara: el break de siempre, sin efectos.
    controller
        .set_track_pattern(
            6,
            Some(Pattern::from_bars(sample.clone(), &slices, &bars[..1]).unwrap()),
        )
        .unwrap();
    controller
        .set_track_pattern(3, Some(ducking(by_pattern)))
        .unwrap();
    controller
        .set_track_pattern(4, Some(ducking(by_audio)))
        .unwrap();
    controller
        .set_track_pattern(5, Some(ducking(banded)))
        .unwrap();
    let mut reduced = false;
    for round in 0..6 {
        let n = counted(|| {
            for _ in 0..200 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas con el sidechain (vuelta {round})");
        controller.set_mute(6, round % 2 == 0).unwrap();
        let mut batch = engine::Batch::new();
        let mut on = [false; engine::VIZ_SOURCES];
        if round % 3 != 2 {
            on[..engine::MAX_TRACKS].fill(true);
        }
        batch.set_viz(on).set_pattern(
            3,
            Some(ducking(engine::DuckParams {
                depth_db: -6.0 - round as f32,
                ..by_pattern
            })),
        );
        controller.apply(batch).unwrap();
        for source in 0..engine::MAX_TRACKS {
            drained.clear();
            controller.viz_samples(source, &mut drained);
        }
        let status = controller.status();
        assert!(status.running);
        reduced |= status.tracks[3..6].iter().any(|t| t.reduction[0] > 0.0);
    }
    assert!(reduced, "el sidechain baja y lo publica");
    controller.collect_garbage();
}

/// El callback de un dispositivo (`device::Renderer`): tomar el motor de su
/// ranura, los fundidos de salida y de entrada de un cambio de dispositivo
/// y el silencio mientras espera, sin reservas.
#[test]
fn the_device_callback_and_its_handoff_never_allocate() {
    use engine::AudioOutput;
    use engine::device::fake::FakeAudio;

    let mut mono = vec![0.0f32; 6000];
    mono[..800].fill(0.5);
    let sample = Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap());
    let slices = Slices::detect(&sample, 2);
    let steps = [Some(Step::new(0)); STEPS];
    let pattern = Pattern::from_bars(sample, &slices, &[steps]).unwrap();
    let (mut controller, engine) = new_engine(RATE);
    controller.set_pattern(pattern).unwrap();
    controller.start().unwrap();

    let fake = FakeAudio::default();
    fake.add("a", 2, &[RATE], true);
    fake.add("b", 2, &[RATE], false);
    let (mut output, _) = AudioOutput::open(fake.backend(), engine, None).unwrap();
    let mut out = vec![0.0f32; 512 * 2];
    let n = counted(|| {
        for _ in 0..50 {
            assert!(fake.pump_into("a", &mut out));
        }
    });
    assert_eq!(n, 0, "reservas al sonar");
    output.switch(Some("b")).unwrap();
    let n = counted(|| {
        // El nuevo espera en silencio y el viejo baja a cero.
        assert!(fake.pump_into("b", &mut out));
        assert!(fake.pump_into("a", &mut out));
        assert!(fake.pump_into("a", &mut out));
    });
    assert_eq!(n, 0, "reservas en el fundido de salida");
    assert_eq!(output.poll().len(), 1);
    let mut heard = false;
    let n = counted(|| {
        for _ in 0..50 {
            assert!(fake.pump_into("b", &mut out));
            heard |= out.iter().any(|&s| s != 0.0);
        }
    });
    assert_eq!(n, 0, "reservas en el fundido de entrada");
    assert!(heard, "suena por el nuevo");
}

#[test]
fn the_counter_sees_allocations() {
    let n = counted(|| {
        let v = std::hint::black_box(vec![1u8; 64]);
        drop(v);
    });
    assert!(n >= 2, "{n}");
}

/// Quitar y sustituir en vivo todo lo que lleva memoria propia (N6 de
/// `docs/AUDITORIA-2.md`): la tabla de lanes (también la última lane, que
/// deja la tabla vacía y antes se soltaba en el callback), dos tablas
/// seguidas antes del compás, patrones de samples y de sintetizador, un
/// arreglo, los grupos y la preescucha. Lo retirado vuelve por la cola de
/// basura y se libera aquí.
#[test]
fn removing_and_replacing_live_never_frees_in_the_callback() {
    let mut mono = vec![0.0f32; 6000];
    mono[..800].fill(0.5);
    mono[3000..3800].fill(0.25);
    let sample = Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap());
    let slices = Slices::detect(&sample, 2);
    let silence = Arc::new(Sample::silence(RATE));
    let one = Slices::detect(&silence, 1);
    let lane = |slot: u8| engine::Curve::Lane {
        index: slot,
        min: 300.0,
        max: 6000.0,
    };
    let laned = |slot: u8| {
        Pattern::from_steps(sample.clone(), &slices, [Some(Step::new(0)); STEPS])
            .unwrap()
            .with_fx(&[Fx::lowpass(1000.0)])
            .unwrap()
            .with_automation(&[engine::Automation {
                fx: 0,
                param: 0,
                curve: lane(slot),
            }])
            .unwrap()
    };
    let table = |lanes: &[usize]| {
        let point = |at: f64, value: f32| engine::LanePoint {
            at,
            value,
            curve: engine::LaneCurve::Linear,
        };
        let mut table = engine::Lanes::new();
        for &i in lanes {
            let lane =
                engine::Lane::new(&[point(0.0, 300.0), point(8.0, 5000.0)], 16.0, false).unwrap();
            table.set(i, Some(lane)).unwrap();
        }
        table
    };
    let synth = || {
        let steps: Vec<Option<Step>> = (0..STEPS)
            .map(|k| (k % 4 == 0).then(|| Step::new(0).with_pitch(k as f32)))
            .collect();
        Pattern::from_steps(silence.clone(), &one, steps)
            .unwrap()
            .with_synth(
                Some(engine::synth::acid::patch(36.0)),
                [None; engine::synth::PARAM_COUNT],
            )
            .unwrap()
    };

    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(170.0).unwrap();
    let mut out = vec![0.0f32; 512 * 2];
    let mut run = |controller: &mut engine::Controller, what: &str| {
        let n = counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas o liberaciones al {what}");
        controller.collect_garbage();
    };

    let mut batch = engine::Batch::new();
    batch
        .set_lanes(table(&[0, 1]))
        .set_pattern(0, Some(laned(0)))
        .set_pattern(1, Some(synth()));
    controller.apply(batch).unwrap();
    controller.start().unwrap();
    run(&mut controller, "empezar con lanes y un sintetizador");

    // Quitar la última lane: la tabla vacía es «ninguna».
    let mut batch = engine::Batch::new();
    batch.set_lanes(table(&[])).set_pattern(0, Some(laned(5)));
    controller.apply(batch).unwrap();
    run(&mut controller, "quitar la última lane");

    // Dos tablas seguidas antes del compás: la primera se sustituye sin
    // llegar a sonar.
    for lanes in [&[3][..], &[3, 4][..]] {
        let mut batch = engine::Batch::new();
        batch.set_lanes(table(lanes));
        controller.apply(batch).unwrap();
    }
    run(&mut controller, "sustituir una tabla de lanes pendiente");
    let mut batch = engine::Batch::new();
    batch.set_lanes(table(&[]));
    controller.apply(batch).unwrap();
    run(&mut controller, "quitar todas las lanes otra vez");

    // El sintetizador, sustituido por un patrón de samples y luego quitado.
    controller.set_track_pattern(1, Some(laned(3))).unwrap();
    run(&mut controller, "sustituir un sintetizador por samples");
    controller.set_track_pattern(1, None).unwrap();
    controller.set_track_pattern(0, None).unwrap();
    run(&mut controller, "quitar los patrones");

    // Un arreglo, sustituido y quitado.
    let arranged = |seed: u64| {
        let mut arrangement = engine::Arrangement::new();
        arrangement
            .add_section(seed, vec![(2, laned(0)), (3, synth())])
            .unwrap();
        arrangement.push(0, 2).unwrap();
        arrangement
    };
    for arrangement in [Some(arranged(1)), Some(arranged(2)), None] {
        let mut batch = engine::Batch::new();
        batch.set_arrangement(arrangement);
        controller.apply(batch).unwrap();
        run(&mut controller, "sustituir o quitar el arreglo");
    }

    // Grupos puestos y quitados.
    let mut groups = engine::Groups::new();
    groups.groups[0] = Some(
        engine::Group::new()
            .with_fx(&[Fx::lowpass(2000.0)])
            .unwrap(),
    );
    groups.member[2] = Some(0);
    let mut batch = engine::Batch::new();
    batch.set_groups(groups).set_pattern(2, Some(laned(0)));
    controller.apply(batch).unwrap();
    run(&mut controller, "poner un grupo");
    let mut batch = engine::Batch::new();
    batch.set_groups(engine::Groups::new());
    controller.apply(batch).unwrap();
    run(&mut controller, "quitar el grupo");

    // La preescucha, sustituida por otra y parada.
    controller.preview_slice(&sample, &slices, 0).unwrap();
    run(&mut controller, "preescuchar");
    controller.preview_slice(&sample, &slices, 1).unwrap();
    run(&mut controller, "sustituir la preescucha");
    controller.stop_preview().unwrap();
    run(&mut controller, "parar la preescucha");
}

#[test]
fn independent_slices_with_gaps_and_overlaps_never_allocate() {
    let mut mono = vec![0.0f32; 24_000];
    for (i, s) in mono.iter_mut().enumerate() {
        *s = ((i % 300) as f32 / 300.0 - 0.5) * 0.8;
    }
    let sample = Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap());
    // Cortes editados: el 1 y el 2 se solapan, entre el 2 y el 3 hay un
    // hueco, y el 3 es largo (sigue sonando al cambiar de compás).
    let edited = Slices::from_ranges(vec![0..5000, 3000..7000, 9000..23_000], 24_000, 48).unwrap();
    let other = Slices::from_ranges(vec![100..900, 50..20_000, 8000..8100], 24_000, 48).unwrap();
    let bar = |slices: usize| {
        let mut steps = [None; STEPS];
        for (k, slot) in steps.iter_mut().enumerate() {
            *slot = Some(Step::new(k % slices).with_retrig(if k % 5 == 4 { 2 } else { 1 }));
        }
        steps
    };
    let first = Pattern::from_bars(sample.clone(), &edited, &[bar(3)]).unwrap();
    let second = Pattern::from_bars(sample.clone(), &other, &[bar(3)]).unwrap();
    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(170.0).unwrap();
    controller.set_pattern(first).unwrap();
    controller.start().unwrap();
    let mut out = vec![0.0f32; 512 * 2];
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con cortes con huecos y solapes");
    // Los cortes cambian mientras suenan (entran al compás), y los pads y
    // la preescucha tocan los nuevos.
    controller.set_track_pattern(0, Some(second)).unwrap();
    controller.play_slice_on(1, &sample, &other, 1).unwrap();
    controller.preview_slice(&sample, &edited, 2).unwrap();
    let n = counted(|| {
        for _ in 0..300 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas al cambiar los cortes mientras suenan");
    assert!(out.iter().all(|s| s.is_finite()));
}

#[test]
fn modulation_effects_never_allocate() {
    let mut mono = vec![0.0f32; 12_000];
    for (i, s) in mono.iter_mut().enumerate() {
        *s = ((i % 220) as f32 / 220.0 - 0.5) * 0.8;
    }
    let sample = Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap());
    let slices = Slices::from_ranges(vec![0..6000, 6000..12_000], 12_000, 48).unwrap();
    let bar = || {
        let mut steps = [None; STEPS];
        for (k, slot) in steps.iter_mut().enumerate().step_by(2) {
            *slot = Some(Step::new(k / 2 % 2));
        }
        steps
    };
    let flanger = |feedback: f32, mix: f32| {
        let mut p = engine::FlangerParams::DEFAULT;
        p.feedback = feedback;
        p.mix = mix;
        Fx::Flanger(p)
    };
    let mut synced = engine::PhaserParams::DEFAULT;
    synced.lfo.sync = Some(engine::Sync { num: 3, den: 16 });
    synced.stages = 12;
    synced.feedback = -0.9;
    let chorus = Fx::Chorus(engine::ChorusParams {
        voices: 4,
        ..engine::ChorusParams::DEFAULT
    });
    // Los tres en la pista, con el ritmo, la mezcla y el centro movidos.
    let all = Pattern::from_bars(sample.clone(), &slices, &[bar()])
        .unwrap()
        .with_fx(&[flanger(0.9, 0.5), Fx::Phaser(synced), chorus])
        .unwrap()
        .with_automation(&[
            engine::Automation {
                fx: 0,
                param: 0,
                curve: engine::Curve::Lfo {
                    min: 0.1,
                    max: 8.0,
                    rate: engine::LfoRate::Hz(0.5),
                },
            },
            engine::Automation {
                fx: 1,
                param: 2,
                curve: engine::Curve::Ramp {
                    from: 200.0,
                    to: 4000.0,
                    steps: 16.0,
                },
            },
            engine::Automation {
                fx: 2,
                param: 3,
                curve: engine::Curve::Macro {
                    index: 0,
                    from: 0.0,
                    to: 1.0,
                },
            },
        ])
        .unwrap();
    // El phaser también por corte (en la voz de cada golpe).
    let per_slice = Pattern::from_bars(sample.clone(), &slices, &[bar()])
        .unwrap()
        .with_slice_fx(&[
            Some(engine::SliceFx::new(&[Fx::Phaser(engine::PhaserParams::DEFAULT)], &[]).unwrap()),
            None,
        ])
        .unwrap();
    let plain = Pattern::from_bars(sample.clone(), &slices, &[bar()]).unwrap();
    let other = || {
        Pattern::from_bars(sample.clone(), &slices, &[bar()])
            .unwrap()
            .with_fx(&[flanger(-0.5, 1.0), Fx::lowpass(2000.0)])
            .unwrap()
    };

    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(170.0).unwrap();
    controller.set_track_pattern(0, Some(all)).unwrap();
    controller.set_track_pattern(1, Some(per_slice)).unwrap();
    let mut groups = engine::Groups::new();
    groups.groups[0] = Some(
        engine::Group::new()
            .with_fx(&[flanger(0.7, 0.5), Fx::Phaser(engine::PhaserParams::DEFAULT)])
            .unwrap(),
    );
    groups.member[1] = Some(0);
    let mut batch = engine::Batch::new();
    batch.set_groups(groups);
    controller.apply(batch).unwrap();
    controller.start().unwrap();
    let mut out = vec![0.0f32; 512 * 2];
    let mut n = 0;
    for k in 0..20 {
        controller.set_macro(0, (k % 7) as f32 / 7.0).unwrap();
        n += counted(|| {
            for _ in 0..20 {
                engine.process(&mut out, 2);
            }
        });
    }
    assert_eq!(n, 0, "reservas con flanger, phaser y chorus");

    // Entran y salen en pleno sonido (al compás): otro flanger, sin
    // efectos y vuelta; la pista 1 se calla y su cola sigue.
    for next in [other(), plain, other()] {
        controller.set_track_pattern(0, Some(next)).unwrap();
        controller.set_track_pattern(1, None).unwrap();
        let n = counted(|| {
            for _ in 0..300 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas al cambiar los efectos sonando");
    }
    // El pánico apaga las colas en unos ms; el transporte sigue.
    controller.panic(false).unwrap();
    let n = counted(|| {
        for _ in 0..200 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con el pánico");
    assert!(out.iter().all(|x| x.is_finite()));
}

/// Un mod set con un dispositivo de cada clase en cada dominio (lo que hay
/// de momento), con parámetros movidos por curvas.
fn busy_mod_set(sustain: f32) -> engine::modulation::ModSet {
    use engine::modulation::*;
    let mut set = ModSet::default();
    for domain in 0..DOMAINS {
        let env = Device::new(DeviceKind::Ahdsr(Ahdsr {
            attack: ModValue::fixed(3.0),
            hold: ModValue::fixed(2.0),
            decay: ModValue {
                value: 40.0,
                curve: Some(engine::Curve::Macro {
                    index: 0,
                    from: 10.0,
                    to: 200.0,
                }),
            },
            sustain: ModValue::fixed(sustain),
            release: ModValue::fixed(30.0),
            curves: [0.2, 0.5, -0.5],
        }));
        let mut chain = Chain::new(domain).with_device(env).unwrap();
        chain = chain
            .with_device(Device {
                op: Some(Op::Add),
                bipolar: true,
                amount: ModValue {
                    value: 0.1,
                    curve: Some(engine::Curve::Lfo {
                        min: 0.0,
                        max: 0.2,
                        rate: engine::LfoRate::Hz(3.0),
                    }),
                },
                ..env
            })
            .unwrap();
        let waves = [
            ModWave::Sine,
            ModWave::Random,
            ModWave::Square,
            ModWave::Saw,
        ];
        chain = chain
            .with_device(Device {
                op: Some(Op::Add),
                bipolar: true,
                amount: ModValue::fixed(0.1),
                ..Device::new(DeviceKind::Lfo(ModLfo {
                    wave: waves[domain],
                    rate: ModValue {
                        value: 2.0,
                        curve: (domain == 0).then_some(engine::Curve::Macro {
                            index: 0,
                            from: 1.0,
                            to: 9.0,
                        }),
                    },
                    sync: (domain == 1).then_some(engine::Sync { num: 3, den: 16 }),
                    phase: 45.0,
                    delay: 20.0,
                    free: domain == 2,
                }))
            })
            .unwrap()
            .with_device(Device {
                op: Some(Op::Mul),
                ..Device::new(DeviceKind::Fader(Fader {
                    from: 1.0,
                    to: 0.5,
                    time: 80.0,
                    delay: 10.0,
                    scale: FaderScale::Exp,
                }))
            })
            .unwrap()
            .with_device(Device {
                op: Some(Op::Div),
                ..Device::new(DeviceKind::Operand(ModValue::fixed(1.25)))
            })
            .unwrap();
        chain = chain
            .with_device(Device {
                op: Some(Op::Mul),
                ..Device::new(DeviceKind::Points(PointEnv {
                    lane: (domain % 2) as u8,
                    length: if domain % 2 == 0 {
                        EnvLength::Ms(120.0)
                    } else {
                        EnvLength::Steps(3.0)
                    },
                    looping: if domain % 2 == 0 {
                        EnvLoop::Off
                    } else {
                        EnvLoop::PingPong
                    },
                    sustain: (domain % 2 == 0).then_some(1),
                }))
            })
            .unwrap();
        chain = chain
            .with_device(Device {
                op: Some(Op::Mul),
                ..Device::new(DeviceKind::Stepper(Stepper {
                    id: domain as u8,
                    first: (domain * 5) as u16,
                    len: 5,
                    advance: 3,
                    random: domain % 2 == 1,
                    seed: 7,
                    reset: (domain % 2) as u16,
                }))
            })
            .unwrap();
        // El octavo dispositivo (el máximo): velocidad o nota.
        let track = if domain % 2 == 0 {
            DeviceKind::Velocity(VelocityTrack {
                min: 0.5,
                max: 1.0,
                clamp: domain == 0,
            })
        } else {
            DeviceKind::Key(KeyTrack {
                min: 0.8,
                max: 1.2,
                low: 36.0,
                high: 96.0,
            })
        };
        chain = chain
            .with_device(Device {
                op: Some(Op::Mul),
                ..Device::new(track)
            })
            .unwrap();
        set.chains[domain] = Some(chain);
    }
    for (i, v) in set.steps.iter_mut().enumerate().take(20) {
        *v = 0.5 + (i % 5) as f32 / 10.0;
    }
    let pts = |v: f32| {
        [
            engine::LanePoint {
                at: 0.0,
                value: 1.0,
                curve: engine::LaneCurve::Exp,
            },
            engine::LanePoint {
                at: 0.3,
                value: v,
                curve: engine::LaneCurve::Smooth,
            },
            engine::LanePoint {
                at: 1.0,
                value: 1.0,
                curve: engine::LaneCurve::Step,
            },
        ]
    };
    set.envs[0] = Some(engine::Lane::new(&pts(0.4), 1.0, false).unwrap());
    set.envs[1] = Some(engine::Lane::new(&pts(0.8), 1.0, false).unwrap());
    set
}

#[test]
fn per_hit_modulation_never_allocates() {
    use engine::modulation::ModTable;
    let mut mono = vec![0.0f32; 24_000];
    for (i, s) in mono.iter_mut().enumerate() {
        *s = ((i % 150) as f32 / 150.0 - 0.5) * 0.8;
    }
    let sample = Arc::new(Sample::from_interleaved(&mono, 1, RATE, RATE).unwrap());
    let slices = Slices::from_ranges(vec![0..12_000, 12_000..24_000], 24_000, 48).unwrap();
    let steps = |set: Option<u8>| {
        let mut steps = [None; STEPS];
        for (k, slot) in steps.iter_mut().enumerate() {
            *slot = Some(
                Step::new(k % 2)
                    .with_retrig(if k % 4 == 3 { 2 } else { 1 })
                    .with_pitch(if k % 3 == 0 { 7.0 } else { 0.0 })
                    .with_mod(if k % 5 == 0 { set } else { None }),
            );
        }
        steps
    };
    let table = |sustain: f32| {
        let mut t = ModTable::new();
        t.set(0, Some(busy_mod_set(sustain))).unwrap();
        t.set(1, Some(busy_mod_set(1.0 - sustain))).unwrap();
        t
    };
    let slices_pattern = |set: u8| {
        Pattern::from_bars(sample.clone(), &slices, &[steps(Some(1 - set))])
            .unwrap()
            .with_mod_sets(Some(set), &[None, Some(1 - set)])
            .unwrap()
    };
    // Un sintetizador polifónico con acordes: todas sus voces modulan.
    let synth = |set: Option<u8>| {
        let mut poly = engine::synth::Patch::new();
        poly.voices = 8;
        let chord: Vec<Option<Step>> = (0..STEPS)
            .map(|k| {
                Some(
                    Step::new(0)
                        .with_pitch((k % 5) as f32)
                        .with_chord(&[3.0, 7.0, 10.0])
                        .with_hold(1),
                )
            })
            .collect();
        Pattern::from_steps(sample.clone(), &slices, chord)
            .unwrap()
            .with_synth(Some(poly), [None; engine::synth::PARAM_COUNT])
            .unwrap()
            .with_mod_sets(set, &[])
            .unwrap()
    };
    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(170.0).unwrap();
    let mut batch = engine::Batch::new();
    batch
        .set_pattern(0, Some(slices_pattern(0)))
        .set_pattern(1, Some(synth(Some(0))))
        .set_mod_sets(table(0.5));
    controller.apply(batch).unwrap();
    controller.start().unwrap();
    let mut out = vec![0.0f32; 512 * 2];
    let mut n = 0;
    for k in 0..20 {
        controller.set_macro(0, (k % 7) as f32 / 7.0).unwrap();
        n += counted(|| {
            for _ in 0..20 {
                engine.process(&mut out, 2);
            }
        });
    }
    assert_eq!(n, 0, "reservas con mod sets sonando");
    // Cambian los sets (tablas nuevas una tras otra, más de las que se
    // guardan) y se quitan, con golpes sonando: las tablas viejas vuelven
    // por la cola de basura.
    for round in 0..6 {
        let mut batch = engine::Batch::new();
        match round {
            4 => {
                batch
                    .set_pattern(0, Some(slices_pattern(1)))
                    .set_pattern(1, Some(synth(None)))
                    .set_mod_sets(ModTable::new());
            }
            _ => {
                batch
                    .set_pattern(0, Some(slices_pattern(round as u8 % 2)))
                    .set_mod_sets(table(round as f32 / 6.0));
            }
        }
        controller.apply(batch).unwrap();
        let n = counted(|| {
            for _ in 0..150 {
                engine.process(&mut out, 2);
            }
        });
        assert_eq!(n, 0, "reservas al cambiar los mod sets (vuelta {round})");
        controller.collect_garbage();
    }
    // Pads y notas en vivo con su modulación, y el pánico.
    controller.play_slice_on(0, &sample, &slices, 1).unwrap();
    let n = counted(|| {
        for _ in 0..100 {
            engine.process(&mut out, 2);
        }
    });
    assert_eq!(n, 0, "reservas con pads modulados");
    assert!(out.iter().all(|x| x.is_finite()));
}
