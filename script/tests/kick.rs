//! `kick{...}` (y `synth("kick", {...})`): suena igual que el motor con lo
//! mismo, también con lo que cada paso cambia de su golpe (`{decay=...}`,
//! `{lp=...}`); sus continuos admiten curvas y los de cada golpe también;
//! los errores dicen la línea; y sus mandos solo están en su pista.

use std::path::Path;

use engine::synth::{self, KickNote, kick};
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

#[test]
fn the_script_sounds_like_the_engine() {
    let scripted = song_ok(
        "local bd = kick{\n\
           root = \"C1\", sweep = 250, sweep_t = 40, sweep_curve = 0.5, decay = 320,\n\
           tail = 20, click = 0.4, click_t = 2, click_tone = 5000, body = 0.2, drive = 0.4,\n\
           cutoff = 9000, level = 0.9, pan = -0.2, glide = 30, phase = 10, choke = 2,\n\
           quality = 1, seed = 5,\n\
         }\n\
         track(\"bombo\", bd)\n  \
           :steps(\"x . . x!  x . x/ .  x{decay=120,sweep=400} . . .  x{lp=800} . x@0.5 x^7\")",
    );
    // Lo mismo con `synth("kick", ...)` y `{cutoff=...}` en vez de `{lp=...}`.
    let other = song_ok(
        "local bd = synth(\"kick\", {\n\
           root = \"C1\", sweep = 250, sweep_t = 40, sweep_curve = 0.5, decay = 320,\n\
           tail = 20, click = 0.4, click_t = 2, click_tone = 5000, body = 0.2, drive = 0.4,\n\
           cutoff = 9000, level = 0.9, pan = -0.2, glide = 30, phase = 10, choke = 2,\n\
           quality = 1, seed = 5,\n\
         })\n\
         track(\"bombo\", bd)\n  \
           :steps(\"x . . x!  x . x/ .  x{sweep=400,decay=120} . . .  x{cutoff=800} . x@0.5 x^7\")",
    );
    let def = scripted.tracks[0].instrument.unwrap();
    assert_eq!(def.root, 24);
    let mut patch = kick::patch(24.0);
    for (name, value) in [
        ("sweep", 250.0),
        ("sweep_t", 40.0),
        ("sweep_curve", 0.5),
        ("decay", 320.0),
        ("tail", 20.0),
        ("click", 0.4),
        ("click_t", 2.0),
        ("click_tone", 5000.0),
        ("body", 0.2),
        ("drive", 0.4),
        ("cutoff", 9000.0),
        ("level", 0.9),
        ("pan", -0.2),
        ("glide", 30.0),
        ("phase", 10.0),
        ("choke", 2.0),
        ("quality", 1.0),
    ] {
        kick::param(name).unwrap().set(&mut patch, value);
    }
    patch.seed = 5;
    assert_eq!(def.synth.unwrap().patch, patch);
    let mut steps =
        engine::notation::parse_steps("1 . . 1!  1 . 1/ .  1 . . .  1 . 1@0.5 1^7").unwrap();
    steps[8].as_mut().unwrap().kick = Some(KickNote {
        decay: Some(120.0),
        sweep: Some(400.0),
        ..KickNote::default()
    });
    steps[12].as_mut().unwrap().kick = Some(KickNote {
        cutoff: Some(800.0),
        ..KickNote::default()
    });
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
    let direct = offline::render(&mut engine, frames, 2);
    let a = scripted.render(RATE, 2).unwrap();
    let b = other.render(RATE, 2).unwrap();
    assert!(direct.iter().any(|v| v.abs() > 0.1), "no suena");
    assert!(a == direct, "el script no suena como el motor");
    assert!(b == direct, "synth(\"kick\") y {{cutoff}} suenan distinto");
}

#[test]
fn a_step_change_only_touches_its_hit() {
    let plain =
        song_ok("track(\"bd\", kick{ seed = 1 }):steps(\"x . . .  x . . .  . . . .  . . . .\")");
    let changed = song_ok(
        "track(\"bd\", kick{ seed = 1 }):steps(\"x . . .  x{decay=40} . . .  . . . .  . . . .\")",
    );
    let a = plain.render(RATE, 1).unwrap();
    let b = changed.render(RATE, 1).unwrap();
    // 120 BPM: 6000 frames por paso; el segundo golpe, en el paso 5.
    let second = 2 * 4 * 6000;
    assert_eq!(a[..second], b[..second], "antes del golpe cambiado, igual");
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    let tail = second + 2 * 3000;
    assert!(
        energy(&b[tail..tail + 2 * 6000]) < 0.01 * energy(&a[tail..tail + 2 * 6000]),
        "con decay 40 se calla antes"
    );
}

#[test]
fn its_continuous_parameters_take_curves() {
    let song = song_ok(
        "track(\"bd\", kick{\n\
           sweep = ramp(100, 600, \"2 compases\"), sweep_t = lfo(0.5, 10, 200),\n\
           decay = ramp(80, 900, \"1 compás\"), click = lfo(0.5, 0, 1), drive = ramp(0, 1, \"4 compases\"),\n\
           cutoff = ramp(200, 12000, \"2 compases\"), tail = ramp(0, 100, \"1 compás\"),\n\
         }):steps(\"x . x .  x . x .  x . x .  x . x .\")",
    );
    let def = song.tracks[0].instrument.unwrap().synth.unwrap();
    for k in [
        synth::SWEEP,
        synth::SWEEP_TIME,
        synth::KICK_DECAY,
        synth::CLICK,
        synth::DRIVE,
        synth::CUTOFF,
        synth::TAIL,
    ] {
        assert!(def.curves[k].is_some(), "{}", synth::PARAMS[k].name);
    }
    let audio = song.render(RATE, 2).unwrap();
    assert!(audio.iter().all(|v| v.is_finite()));
    assert!(audio.iter().any(|v| v.abs() > 0.1));
}

#[test]
fn kick_errors_say_the_line() {
    let cases = [
        ("kick{ sweep = 5 }", "sweep = 5 fuera de rango (20 a 2000)"),
        ("kick{ decay = 0 }", "decay = 0 fuera de rango (10 a 5000)"),
        ("kick{ click_t = 9 }", "click_t = 9 fuera de rango (1 a 8)"),
        (
            "kick{ phase = 400 }",
            "phase = 400 fuera de rango (0 a 360)",
        ),
        (
            "kick{ choke = 0.1 }",
            "choke = 0.1 fuera de rango (0.5 a 20)",
        ),
        ("kick{ quality = 1.5 }", "quality es un entero (1 a 2)"),
        ("kick{ quality = 3 }", "quality = 3 fuera de rango (1 a 2)"),
        (
            "kick{ phase = ramp(0, 90, \"1 compás\") }",
            "phase no admite ramp() ni lfo()",
        ),
        (
            "kick{ choke = lfo(1, 2, 1) }",
            "choke no admite ramp() ni lfo()",
        ),
        ("kick{ res = 0.5 }", "clave desconocida \"res\""),
        ("kick{ wave = \"saw\" }", "clave desconocida \"wave\""),
        ("kick{ root = \"H2\" }", "no es una nota"),
        (
            "track(\"b\", kick{}):steps(\"x^0^7 . . .  . . . .  . . . .  . . . .\")",
            "es un sintetizador monofónico",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{crush=6} . . .  . . . .  . . . .  . . . .\")",
            "es un bombo: en sus llaves van",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{lp=800,q=4} . . .  . . . .  . . . .  . . . .\")",
            "es un bombo: en sus llaves van",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{lp=200>800} . . .  . . . .  . . . .  . . . .\")",
            "es un bombo: en sus llaves van",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{sub=0.5} . . .  . . . .  . . . .  . . . .\")",
            "es un bombo: no tiene bloque sub",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{decay=5} . . .  . . . .  . . . .  . . . .\")",
            "decay va de 10 a 5000",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{decay=10>200} . . .  . . . .  . . . .  . . . .\")",
            "decay no admite rampas",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{decay=100,crush=4} . . .  . . . .  . . . .  . . . .\")",
            "el golpe de un bombo va en sus propias llaves",
        ),
        (
            "track(\"b\", kick{}):steps(\"x{decay=100}{decay=200} . . .  . . . .  . . . .  . . . .\")",
            "decay repetido",
        ),
        (
            "track(\"b\", synth(\"acid\")):steps(\"1{decay=100} . . .  . . . .  . . . .  . . . .\")",
            "es del bombo",
        ),
        (
            "track(\"b\", sample(\"x.wav\"):slice(1)):steps(\"1{sweep=300} . . .  . . . .  . . . .  . . . .\")",
            "es del bombo",
        ),
    ];
    for (line, expected) in cases {
        let Err(err) = song(&format!("local x = 1\n{line}")) else {
            panic!("{line}: debería fallar");
        };
        assert!(err.contains("song.lua:3:"), "{line}: {err}");
        assert!(err.contains(expected), "{line}: {err}");
    }
}

#[test]
fn its_knobs_are_only_on_its_track() {
    let song = song_ok(
        "track(\"bd\", kick{}):steps(\"x . . .  x . . .  x . . .  x . . .\")\n\
         track(\"acid\", synth(\"acid\")):melody(\"c . . .  . . . .  . . . .  . . . .\")",
    );
    let learnable = script::learn::learnable(&song);
    let has = |track: &str, param: &str| {
        learnable
            .iter()
            .any(|l| l.track == track && l.param == format!("synth.{param}"))
    };
    for param in [
        "sweep",
        "decay",
        "click",
        "click_tone",
        "drive",
        "cutoff",
        "pan",
    ] {
        assert!(has("bd", param), "bd: {param}");
    }
    // Los del acid no están en el bombo, ni los del bombo en el acid.
    assert!(!has("bd", "resonance"));
    for param in ["sweep", "decay", "click", "pan"] {
        assert!(!has("acid", param), "acid: {param}");
    }
    assert!(has("acid", "cutoff"));
}

#[test]
fn a_preset_is_a_starting_point() {
    for sound in kick::SOUNDS {
        let one = song_ok(&format!(
            "track(\"bd\", kick{{ preset = \"{}\" }}):steps(\"x . . .  . . . .  . . . .  . . . .\")",
            sound.name
        ));
        let def = one.tracks[0].instrument.unwrap();
        let mut patch = kick::patch(sound.root as f32);
        sound.apply(&mut patch);
        let got = def.synth.unwrap().patch;
        assert_eq!(def.root, sound.root, "{}", sound.name);
        assert_eq!(got.params, patch.params, "{}", sound.name);
        assert_eq!(got.kick, patch.kick, "{}", sound.name);
    }
    // Lo demás de la tabla manda, esté antes o después.
    let mixed = song_ok(
        "track(\"bd\", kick{ decay = 90, preset = \"sub\", root = \"A1\" })\n  \
         :steps(\"x . . .  . . . .  . . . .  . . . .\")",
    );
    let def = mixed.tracks[0].instrument.unwrap();
    let patch = def.synth.unwrap().patch;
    assert_eq!(def.root, 33);
    assert_eq!(patch.params[synth::KICK_DECAY], 90.0);
    assert_eq!(
        patch.params[synth::TAIL],
        120.0,
        "lo del sub que no se cambia"
    );
    let Err(err) = song("local x = 1\nkick{ preset = \"trap\" }") else {
        panic!("un sonido que no existe");
    };
    assert!(err.contains("song.lua:3:"), "{err}");
    assert!(
        err.contains("preset es \"techno\", \"sub\", \"break\" o \"dist\""),
        "{err}"
    );
}
