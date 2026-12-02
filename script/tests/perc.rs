//! `snare{...}`, `hat{...}`, `clap{...}` y `tom{...}` en Lua: suenan como
//! el motor con lo mismo, también lo que cada paso cambia de su golpe
//! (`{snap=1}`, `{open}`, `{decay=...}`, `{lp=...}`, `{hp=...}`); los sonidos
//! de partida y las claves con nombre; sus continuos admiten curvas; y los
//! errores dicen qué vale en cada instrumento.

use std::path::Path;

use engine::synth::{self, clap, hat, perc, snare, tom};
use engine::{Pattern, Sample, Slices, new_engine, offline};
use script::{ScriptHost, Song};

const RATE: u32 = 48_000;

fn song(source: &str) -> Result<Song, String> {
    let (mut controller, _engine) = new_engine(RATE);
    let mut host = ScriptHost::new(RATE);
    let source = format!("bpm(120)\n{source}");
    host.load(&mut controller, &source, "song.lua", Path::new("."))
        .cloned()
        .map_err(|e| e.to_string())
}

fn song_ok(source: &str) -> Song {
    song(source).unwrap_or_else(|e| panic!("{source}: {e}"))
}

fn error(source: &str) -> String {
    match song(source) {
        Ok(_) => panic!("{source}: tendría que fallar"),
        Err(e) => e,
    }
}

/// Renderiza `steps` con `patch` directamente en el motor (un compás).
fn direct(patch: synth::Patch, steps: Vec<Option<engine::Step>>) -> Vec<f32> {
    let silence = std::sync::Arc::new(Sample::silence(RATE));
    let slices = Slices::grid(&silence, 1);
    let pattern = Pattern::from_steps(silence, &slices, steps)
        .unwrap()
        .with_synth(Some(patch), [None; synth::PARAM_COUNT])
        .unwrap();
    let (mut controller, mut engine) = new_engine(RATE);
    controller.set_bpm(120.0).unwrap();
    controller.set_track_pattern(0, Some(pattern)).unwrap();
    controller.start().unwrap();
    let frames = 2 * engine::bar_frames(120.0, RATE) as usize;
    offline::render(&mut engine, frames, 2)
}

#[test]
fn the_snare_script_sounds_like_the_engine() {
    let scripted = song_ok(
        "local sd = snare{\n\
           root = \"E3\", caida = 5, caida_t = 30, cuerpo = 0.6, cuerpo_decay = 90, ratio = 2,\n\
           cuerpo2 = 0.4, snap = 0.9, snap_decay = 80, snap_filtro = 3000, snap_q = 0.3,\n\
           snap_tipo = \"bp\", ruido = 0.6, tono_ruido = 0.5, drive = 0.3, cutoff = 12000,\n\
           level = 0.8, pan = 0.2, choke = 2, quality = 1, variacion = 0.5, seed = 7,\n\
         }\n\
         track(\"caja\", sd)\n  \
           :steps(\"x . . x!  x . . .  x{snap=1,snap_decay=40} . . .  x{lp=800} . x@0.5 x^3\")",
    );
    let other = song_ok(
        "local sd = synth(\"snare\", {\n\
           root = 52, caida = 5, caida_t = 30, cuerpo = 0.6, cuerpo_decay = 90, ratio = 2,\n\
           cuerpo2 = 0.4, snap = 0.9, snap_decay = 80, snap_filtro = 3000, snap_q = 0.3,\n\
           snap_tipo = \"bp\", ruido = 0.6, tono_ruido = 0.5, drive = 0.3, cutoff = 12000,\n\
           level = 0.8, pan = 0.2, choke = 2, quality = 1, variacion = 0.5, seed = 7,\n\
         })\n\
         track(\"caja\", sd)\n  \
           :steps(\"x . . x!  x . . .  x{snap_decay=40,snap=1} . . .  x{cutoff=800} . x@0.5 x^3\")",
    );
    let def = scripted.tracks[0].instrument.unwrap();
    assert_eq!(def.root, 52);
    let mut patch = snare::patch(52.0);
    for (name, value) in [
        ("caida", 5.0),
        ("caida_t", 30.0),
        ("cuerpo", 0.6),
        ("cuerpo_decay", 90.0),
        ("ratio", 2.0),
        ("cuerpo2", 0.4),
        ("snap", 0.9),
        ("snap_decay", 80.0),
        ("snap_filtro", 3000.0),
        ("snap_q", 0.3),
        ("ruido", 0.6),
        ("tono_ruido", 0.5),
        ("drive", 0.3),
        ("cutoff", 12_000.0),
        ("level", 0.8),
        ("pan", 0.2),
        ("choke", 2.0),
        ("quality", 1.0),
        ("variacion", 0.5),
    ] {
        snare::param_named(name).unwrap().set(&mut patch, value);
    }
    patch.drum.as_mut().unwrap().snap = perc::SnapFilter::Bandpass;
    patch.seed = 7;
    assert_eq!(def.synth.unwrap().patch, patch);
    let mut steps =
        engine::notation::parse_steps("1 . . 1!  1 . . .  1 . . .  1 . 1@0.5 1^3").unwrap();
    let mut a = perc::DrumNote::default();
    a.put(synth::CLICK, 1.0).unwrap();
    a.put(synth::SNAP_DECAY, 40.0).unwrap();
    steps[8].as_mut().unwrap().drum = Some(a);
    let mut b = perc::DrumNote::default();
    b.put(synth::CUTOFF, 800.0).unwrap();
    steps[12].as_mut().unwrap().drum = Some(b);
    let direct = direct(patch, steps.to_vec());
    assert!(direct.iter().any(|v| v.abs() > 0.1), "no suena");
    // Las claves de un paso, en otro orden, dan el mismo golpe (el orden
    // de la tabla del paso no cambia nada).
    let x = scripted.render(RATE, 2).unwrap();
    let y = other.render(RATE, 2).unwrap();
    assert!(x == y, "synth(\"snare\") suena distinto");
    let close = x.iter().zip(&direct).all(|(p, q)| (p - q).abs() < 1e-6);
    assert!(close, "el script no suena como el motor");
}

#[test]
fn the_hat_opens_and_chokes_from_its_steps() {
    let scripted = song_ok(
        "track(\"hat\", hat{ decay = 30, decay_abierto = 600, metal = 1.2, fuente = \"mezcla\", seed = 3 })\n  \
           :steps(\"x x x{open} x  x{open,decay_abierto=200} . x{hp=9000} .  x{decay=10} . . .  . . . .\")",
    );
    let mut patch = hat::patch(60.0);
    for (name, value) in [("decay", 30.0), ("decay_abierto", 600.0), ("metal", 1.2)] {
        hat::param_named(name).unwrap().set(&mut patch, value);
    }
    patch.drum.as_mut().unwrap().source = perc::Source::Mix;
    patch.seed = 3;
    assert_eq!(
        scripted.tracks[0].instrument.unwrap().synth.unwrap().patch,
        patch
    );
    let mut steps = engine::notation::parse_steps("1 1 1 1  1 . 1 .  1 . . .  . . . .").unwrap();
    let open = perc::DrumNote {
        open: true,
        ..Default::default()
    };
    steps[2].as_mut().unwrap().drum = Some(open);
    let mut short_open = open;
    short_open.put(synth::OPEN_DECAY, 200.0).unwrap();
    steps[4].as_mut().unwrap().drum = Some(short_open);
    let mut hp = perc::DrumNote::default();
    hp.put(synth::HP, 9000.0).unwrap();
    steps[6].as_mut().unwrap().drum = Some(hp);
    let mut short = perc::DrumNote::default();
    short.put(synth::KICK_DECAY, 10.0).unwrap();
    steps[8].as_mut().unwrap().drum = Some(short);
    let direct = direct(patch, steps.to_vec());
    let x = scripted.render(RATE, 2).unwrap();
    assert!(direct.iter().any(|v| v.abs() > 0.05), "no suena");
    let close = x.iter().zip(&direct).all(|(p, q)| (p - q).abs() < 1e-6);
    assert!(close, "el script no suena como el motor");
}

#[test]
fn every_sound_loads_and_the_table_overrides_it() {
    for (name, sounds) in [
        ("snare", &snare::SOUNDS[..]),
        ("hat", &hat::SOUNDS[..]),
        ("clap", &clap::SOUNDS[..]),
        ("tom", &tom::SOUNDS[..]),
    ] {
        for s in sounds {
            let song = song_ok(&format!(
                "track(\"p\", {name}{{ preset = \"{}\", level = 0.5 }}):steps(\"x . x .  x . x .  x . x .  x . x .\")",
                s.name
            ));
            let def = song.tracks[0].instrument.unwrap();
            assert_eq!(def.root, s.root, "{name}.{}", s.name);
            let patch = def.synth.unwrap().patch;
            assert_eq!(patch.params[synth::LEVEL], 0.5, "{name}.{}", s.name);
            let a = song.render(RATE, 1).unwrap();
            assert!(
                a.iter().any(|v| v.abs() > 0.02),
                "{name}.{} no suena",
                s.name
            );
        }
    }
    // El charles «glitch» es de ruido; lo escrito manda.
    let glitch = song_ok(
        "track(\"h\", hat{ preset = \"glitch\" }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
    );
    let drum = glitch.tracks[0]
        .instrument
        .unwrap()
        .synth
        .unwrap()
        .patch
        .drum;
    assert_eq!(drum.unwrap().source, perc::Source::Noise);
    let metal = song_ok(
        "track(\"h\", hat{ preset = \"glitch\", fuente = \"metal\" }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
    );
    let drum = metal.tracks[0]
        .instrument
        .unwrap()
        .synth
        .unwrap()
        .patch
        .drum;
    assert_eq!(drum.unwrap().source, perc::Source::Metal);
}

#[test]
fn the_tom_is_the_kick_voice_with_tom_defaults() {
    let song = song_ok(
        "track(\"t\", tom{ preset = \"agudo\" }):steps(\"x . x{decay=100} .  . . . .  . . . .  . . . .\")",
    );
    let patch = song.tracks[0].instrument.unwrap().synth.unwrap().patch;
    assert!(patch.kick.is_some() && patch.drum.is_none());
    assert_eq!(patch.params[synth::SWEEP], 300.0);
    assert_eq!(patch.root, 52.0);
}

#[test]
fn continuous_parameters_take_curves() {
    let song = song_ok(
        "track(\"sd\", snare{\n\
           snap_decay = ramp(40, 400, \"2 compases\"), caida = lfo(0.5, 0, 12),\n\
           snap_filtro = ramp(800, 6000, \"1 compás\"), ruido = lfo(1, 0.2, 0.8),\n\
           caida_t = ramp(5, 80, \"1 compás\"),\n\
         }):steps(\"x . x .  x . x .  x . x .  x . x .\")\n\
         track(\"hh\", hat{ metal = lfo(0.25, 0.5, 2), decay = ramp(10, 200, \"1 compás\"), hp = ramp(2000, 12000, \"2 compases\") })\n  \
           :steps(\"x x x x  x x x x  x x x x  x x x x\")\n\
         track(\"cp\", clap{ rafagas = ramp(1, 8, \"1 compás\"), separacion = lfo(0.5, 4, 20) }):steps(\"x . . .  x . . .  x . . .  x . . .\")",
    );
    let curves = |t: usize| song.tracks[t].instrument.unwrap().synth.unwrap().curves;
    for k in [
        synth::SNAP_DECAY,
        synth::DROP,
        synth::CLICK_TONE,
        synth::NOISE_MIX,
        synth::SWEEP_TIME,
    ] {
        assert!(curves(0)[k].is_some(), "caja: {}", synth::PARAMS[k].name);
    }
    for k in [synth::METAL, synth::KICK_DECAY, synth::HP] {
        assert!(curves(1)[k].is_some(), "charles: {}", synth::PARAMS[k].name);
    }
    for k in [synth::BURSTS, synth::SPACING] {
        assert!(curves(2)[k].is_some(), "palmas: {}", synth::PARAMS[k].name);
    }
    let out = song.render(RATE, 4).unwrap();
    assert!(out.iter().all(|v| v.is_finite()));
    // Lo que se fija al cargar no admite curvas.
    for (who, key) in [
        ("snare", "choke"),
        ("hat", "quality"),
        ("clap", "variacion"),
    ] {
        let e = error(&format!(
            "track(\"p\", {who}{{ {key} = ramp(1, 2, \"1 compás\") }}):steps(\"x . . .  . . . .  . . . .  . . . .\")"
        ));
        assert!(e.contains(key), "{who}.{key}: {e}");
    }
}

#[test]
fn errors_say_what_each_instrument_takes() {
    let cases = [
        (
            "track(\"s\", snare{ snap = 2 }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
            "snap = 2 fuera de rango",
        ),
        (
            "track(\"s\", snare{ metal = 1 }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
            "clave desconocida \"metal\"",
        ),
        (
            "track(\"s\", snare{ snap_tipo = \"lp\" }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
            "snap_tipo es",
        ),
        (
            "track(\"h\", hat{ fuente = \"agua\" }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
            "fuente es",
        ),
        (
            "track(\"c\", clap{ rafagas = 2.5 }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
            "rafagas es un entero",
        ),
        (
            "track(\"s\", snare{ preset = \"jazz\" }):steps(\"x . . .  . . . .  . . . .  . . . .\")",
            "preset es",
        ),
        (
            "track(\"s\", snare()):steps(\"x{open} . . .  . . . .  . . . .  . . . .\")",
            "{open} es del charles",
        ),
        (
            "track(\"h\", hat()):steps(\"x{snap=1} . . .  . . . .  . . . .  . . . .\")",
            "no es de \"h\"",
        ),
        (
            "track(\"h\", hat()):steps(\"x{sweep=300} . . .  . . . .  . . . .  . . . .\")",
            "es del bombo",
        ),
        (
            "track(\"h\", hat()):steps(\"x{crush=4} . . .  . . . .  . . . .  . . . .\")",
            "en sus llaves van {open}",
        ),
        (
            "track(\"c\", clap()):steps(\"x{hp=3000} . . .  . . . .  . . . .  . . . .\")",
            "en sus llaves van",
        ),
        (
            "track(\"h\", hat()):steps(\"x{decay=5000} . . .  . . . .  . . . .  . . . .\")",
            "fuera de rango",
        ),
        (
            "track(\"b\", kick()):steps(\"x{snap=1} . . .  . . . .  . . . .  . . . .\")",
            "son de la percusión",
        ),
        (
            "track(\"h\", hat()):steps(\"x{sub=0.5} . . .  . . . .  . . . .  . . . .\")",
            "no tiene bloque sub",
        ),
    ];
    for (source, expected) in cases {
        let e = error(source);
        assert!(e.contains(expected), "{source}: {e}");
    }
}

#[test]
fn a_step_change_only_touches_its_hit() {
    let plain =
        song_ok("track(\"sd\", snare{ seed = 1 }):steps(\"x . . .  x . . .  . . . .  . . . .\")");
    let changed = song_ok(
        "track(\"sd\", snare{ seed = 1 }):steps(\"x . . .  x{snap_decay=20,cuerpo_decay=20} . . .  . . . .  . . . .\")",
    );
    let a = plain.render(RATE, 1).unwrap();
    let b = changed.render(RATE, 1).unwrap();
    let second = 2 * 4 * 6000;
    assert_eq!(a[..second], b[..second], "antes del golpe cambiado, igual");
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    let tail = second + 2 * 2000;
    assert!(
        energy(&b[tail..tail + 2 * 4000]) < 0.01 * energy(&a[tail..tail + 2 * 4000]),
        "con los decays a 20 ms se calla antes"
    );
}

#[test]
fn ratchets_with_ramps_in_the_notation() {
    use engine::ratchet::RampTarget;
    let song = song_ok(
        "track(\"hh\", hat()):steps(\"x . . .  xr8{vol=0.3..1,pitch=0..+7,decay=10..80} . . .  x{open}r4{decay_abierto=50..400} . . .  . . . .\")\n\
         track(\"bd\", kick()):steps(\"x . . .  . . . .  xr4{decay=40..400,sweep=100..600} . . .  . . . .\")\n\
         track(\"sd\", snare()):steps(\". . . .  xr3{snap_decay=20..200,lp=1000..8000} . . .  . . . .  xr16{vol=1..0.2} . . .\")",
    );
    let step = |t: usize, i: usize| song.tracks[t].steps[i].unwrap();
    let r = step(0, 4).ramp.unwrap();
    assert_eq!(step(0, 4).retrig, 8);
    assert_eq!((r.gain, r.semitones), (Some((0.3, 1.0)), Some((0.0, 7.0))));
    assert_eq!(r.target, RampTarget::Drum);
    assert_eq!(r.values(), &[(synth::KICK_DECAY as u8, 10.0, 80.0)]);
    let open = step(0, 8);
    assert!(open.drum.unwrap().open);
    assert_eq!(
        open.ramp.unwrap().values(),
        &[(synth::OPEN_DECAY as u8, 50.0, 400.0)]
    );
    let k = step(1, 8).ramp.unwrap();
    assert_eq!(k.target, RampTarget::Kick);
    assert_eq!(k.len, 2);
    let s = step(2, 4).ramp.unwrap();
    assert_eq!(
        s.values(),
        &[
            (synth::SNAP_DECAY as u8, 20.0, 200.0),
            (synth::CUTOFF as u8, 1000.0, 8000.0)
        ]
    );
    let out = song.render(RATE, 2).unwrap();
    assert!(out.iter().all(|v| v.is_finite()));
    // En una pista de cortes, vol y pitch.
    let sliced = song_ok(
        "local s = sample(\"no-existe.wav\"):slice(1)\n\
         track(\"d\", s):steps(\"1r4{vol=0.25..1,pitch=-12..0} . . .  . . . .  . . . .  . . . .\")",
    );
    let r = sliced.tracks[0].steps[0].unwrap().ramp.unwrap();
    assert_eq!(r.target, RampTarget::None);
    assert_eq!(r.semitones, Some((-12.0, 0.0)));
    let errors = [
        (
            "track(\"h\", hat()):steps(\"x{vol=0..1} . . .  . . . .  . . . .  . . . .\")",
            "va en un paso con r2 a r16",
        ),
        (
            "track(\"h\", hat()):steps(\"xr4{snap=0..1} . . .  . . . .  . . . .  . . . .\")",
            "no es de \"h\"",
        ),
        (
            "track(\"h\", hat()):steps(\"xr4{decay=1..90} . . .  . . . .  . . . .  . . . .\")",
            "fuera de rango",
        ),
        (
            "track(\"b\", kick()):steps(\"xr4{snap=0..1} . . .  . . . .  . . . .  . . . .\")",
            "un redoble recorre vol y pitch y sweep",
        ),
        (
            "track(\"h\", hat()):steps(\"xr4{crush=2..8} . . .  . . . .  . . . .  . . . .\")",
            "a lo largo de un redoble van vol, pitch",
        ),
        (
            "track(\"h\", hat()):steps(\"xr4{vol=0..x} . . .  . . . .  . . . .  . . . .\")",
            "desde..hasta",
        ),
        (
            "track(\"h\", hat()):steps(\"xr4{vol=0..9} . . .  . . . .  . . . .  . . . .\")",
            "vol del redoble fuera de rango",
        ),
    ];
    for (source, expected) in errors {
        let e = error(source);
        assert!(e.contains(expected), "{source}: {e}");
    }
}
