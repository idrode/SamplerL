//! `fm{...}` (y `synth("fm", {...})`): suena igual que el motor con lo
//! mismo (los operadores en `ops` o planos), los sonidos de partida, las
//! curvas del índice, el fino y la realimentación, el paso bajo por nota,
//! los errores con la línea y los mandos en su pista.

use std::path::Path;

use engine::synth::{self, KickNote, fm};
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
    let with_ops = song_ok(
        "local e = fm{\n\
           root = \"C3\", fb = 0.2, cutoff = 9000, level = 0.8, pan = 0.1, voices = 6, glide = 20,\n\
           vib_hz = 5, vib_prof = 0.1, vib_ret = 200,\n\
           ops = {\n\
             { ratio = 1, nivel = 1, a = 1, d = 1500, s = 0.3, r = 400, vel = 0.8, tecla = 0.2 },\n\
             { ratio = 14, fino = 5, nivel = 0.3, a = 1, d = 300, s = 0, r = 200, vel = 1 },\n\
           },\n\
         }\n\
         track(\"p\", e):steps(\"1^0^3^7 . . .  1^5@0.5 . . .  1^7! . 1^12{lp=900} .  1^0/ . . .\")",
    );
    let flat = song_ok(
        "local e = synth(\"fm\", {\n\
           root = \"C3\", fb = 0.2, cutoff = 9000, level = 0.8, pan = 0.1, voices = 6, glide = 20,\n\
           vib_hz = 5, vib_prof = 0.1, vib_ret = 200,\n\
           ratio1 = 1, nivel1 = 1, a1 = 1, d1 = 1500, s1 = 0.3, r1 = 400, vel1 = 0.8, tecla1 = 0.2,\n\
           ratio2 = 14, fino2 = 5, nivel2 = 0.3, a2 = 1, d2 = 300, s2 = 0, r2 = 200, vel2 = 1,\n\
         })\n\
         track(\"p\", e):steps(\"1^0^3^7 . . .  1^5@0.5 . . .  1^7! . 1^12{cutoff=900} .  1^0/ . . .\")",
    );
    let def = with_ops.tracks[0].instrument.unwrap();
    assert_eq!(def.root, 48);
    let mut patch = fm::patch(48.0);
    for (name, value) in [
        ("fb", 0.2),
        ("cutoff", 9000.0),
        ("level", 0.8),
        ("pan", 0.1),
        ("voices", 6.0),
        ("glide", 20.0),
        ("vib_hz", 5.0),
        ("vib_prof", 0.1),
        ("vib_ret", 200.0),
        ("ratio1", 1.0),
        ("nivel1", 1.0),
        ("a1", 1.0),
        ("d1", 1500.0),
        ("s1", 0.3),
        ("r1", 400.0),
        ("vel1", 0.8),
        ("tecla1", 0.2),
        ("ratio2", 14.0),
        ("fino2", 5.0),
        ("nivel2", 0.3),
        ("a2", 1.0),
        ("d2", 300.0),
        ("s2", 0.0),
        ("r2", 200.0),
        ("vel2", 1.0),
    ] {
        fm::param(name).unwrap().set(&mut patch, value);
    }
    let got = def.synth.unwrap();
    patch.seed = got.patch.seed;
    assert_eq!(got.patch, patch);
    let mut steps =
        engine::notation::parse_steps("1^0^3^7 . . .  1^5@0.5 . . .  1^7! . 1^12 .  1^0/ . . .")
            .unwrap();
    steps[10].as_mut().unwrap().kick = Some(KickNote {
        cutoff: Some(900.0),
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
    let a = with_ops.render(RATE, 2).unwrap();
    let b = flat.render(RATE, 2).unwrap();
    assert!(direct.iter().any(|v| v.abs() > 0.05), "no suena");
    assert!(a == direct, "el script no suena como el motor");
    assert!(b == direct, "los planos y synth(\"fm\") suenan distinto");
}

#[test]
fn a_preset_is_a_starting_point_and_the_table_wins() {
    for sound in fm::SOUNDS {
        let one = song_ok(&format!(
            "track(\"p\", fm{{ preset = \"{}\" }}):melody(\"c . . .  . . . .  . . . .  . . . .\")",
            sound.name
        ));
        let def = one.tracks[0].instrument.unwrap();
        let mut patch = fm::patch(sound.root as f32);
        sound.apply(&mut patch);
        assert_eq!(def.root, sound.root, "{}", sound.name);
        assert_eq!(
            def.synth.unwrap().patch.params,
            patch.params,
            "{}",
            sound.name
        );
        assert_eq!(def.synth.unwrap().patch.fm, patch.fm, "{}", sound.name);
        let audio = one.render(RATE, 1).unwrap();
        assert!(
            audio.iter().any(|v| v.abs() > 0.02),
            "{}: no suena",
            sound.name
        );
    }
    let mixed = song_ok(
        "track(\"p\", fm{ ops = { { d = 90 } }, preset = \"campana\", nivel2 = 0.1 })\n  \
         :melody(\"c . . .  . . . .  . . . .  . . . .\")",
    );
    let patch = mixed.tracks[0].instrument.unwrap().synth.unwrap().patch;
    let f = patch.fm.unwrap();
    assert_eq!(f.ops[0].env.decay_ms, 90.0);
    assert_eq!(f.ops[1].ratio, 3.5, "lo de la campana que no se cambia");
    assert_eq!(patch.params[synth::OP_LEVEL[1]], 0.1);
}

#[test]
fn the_index_the_fine_tune_and_the_feedback_take_curves() {
    let song = song_ok(
        "track(\"p\", fm{\n\
           nivel2 = ramp(0, 1, \"2 compases\"), fino1 = lfo(0.5, -20, 20), fb = ramp(0, 0.8, \"1 compás\"),\n\
           ops = { {}, { fino = ramp(0, 30, \"1 compás\") } }, cutoff = lfo(1, 500, 8000),\n\
         }):melody(\"c . e .  g . e .  c . e .  g . e .\")",
    );
    let def = song.tracks[0].instrument.unwrap().synth.unwrap();
    for k in [
        synth::OP_LEVEL[1],
        synth::OP_FINE[0],
        synth::OP_FINE[1],
        synth::FEEDBACK,
        synth::CUTOFF,
    ] {
        assert!(def.curves[k].is_some(), "{}", synth::PARAMS[k].name);
    }
    let audio = song.render(RATE, 2).unwrap();
    assert!(audio.iter().all(|v| v.is_finite()) && audio.iter().any(|v| v.abs() > 0.05));
}

#[test]
fn fm_errors_say_the_line() {
    let cases = [
        ("fm{ fb = 2 }", "fb = 2 fuera de rango (0 a 1)"),
        (
            "fm{ ratio1 = 0 }",
            "ratio1 = 0 fuera de rango (0.0625 a 32)",
        ),
        ("fm{ ratio2 = 40 }", "ratio2 = 40 fuera de rango"),
        ("fm{ fijo1 = 0.5 }", "la frecuencia fija va de 1 a 20000 Hz"),
        ("fm{ fijo1 = 30000 }", "fijo1 = 30000 fuera de rango"),
        ("fm{ voices = 9 }", "voices = 9 fuera de rango (1 a 8)"),
        ("fm{ voices = 2.5 }", "voices es un entero"),
        ("fm{ algoritmo = 99 }", "algoritmo = 99 fuera de rango"),
        ("fm{ ops = 3 }", "ops es una tabla de operadores"),
        ("fm{ ops = { 1 } }", "el operador 1 de ops es una tabla"),
        (
            "fm{ ops = { { radio = 1 } } }",
            "operador 1: clave desconocida \"radio\"",
        ),
        (
            "fm{ ops = { {}, {}, {}, {}, {} } }",
            "como mucho 4 operadores",
        ),
        (
            "fm{ ops = { {}, {}, {} } }",
            "ops tiene 3 operadores y el algoritmo 1 usa 2",
        ),
        (
            "fm{ ops = { { ratio = ramp(1, 2, \"1 compás\") } } }",
            "ratio no admite ramp() ni lfo()",
        ),
        ("fm{ a1 = lfo(1, 0, 10) }", "a1 no admite ramp() ni lfo()"),
        (
            "fm{ preset = \"organo\" }",
            "preset es \"piano_e\", \"campana\", \"metal\", \"marimba\", \"bajo\" o \"pad\"",
        ),
        ("fm{ wave = \"saw\" }", "clave desconocida \"wave\""),
        (
            "track(\"p\", fm{}):steps(\"1{crush=6} . . .  . . . .  . . . .  . . . .\")",
            "es un FM: en sus llaves van {cutoff=...} o {lp=...}",
        ),
        (
            "track(\"p\", fm{}):steps(\"1{decay=100} . . .  . . . .  . . . .  . . . .\")",
            "es un FM: por paso solo su paso bajo",
        ),
        (
            "track(\"p\", fm{}):steps(\"1{sub=0.5} . . .  . . . .  . . . .  . . . .\")",
            "es un FM: no tiene bloque sub",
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
        "track(\"p\", fm{}):melody(\"c . . .  . . . .  . . . .  . . . .\")\n\
         track(\"bd\", kick{}):steps(\"x . . .  . . . .  . . . .  . . . .\")",
    );
    let learnable = script::learn::learnable(&song);
    let has = |track: &str, param: &str| {
        learnable
            .iter()
            .any(|l| l.track == track && l.param == format!("synth.{param}"))
    };
    for param in ["nivel1", "nivel2", "fino1", "fb", "cutoff", "level", "pan"] {
        assert!(has("p", param), "fm: {param}");
    }
    assert!(!has("p", "sweep") && !has("bd", "nivel2"));
}

#[test]
fn four_operators_need_a_four_operator_algorithm() {
    let four = "ops = { { ratio = 1, nivel = 1 }, { ratio = 2, nivel = 0.3 }, { ratio = 3, nivel = 0.5 }, { ratio = 7, nivel = 0.2 } }";
    for algo in 2..=7 {
        let song = song_ok(&format!(
            "track(\"p\", fm{{ algoritmo = {algo}, {four} }}):melody(\"c . . .  . . . .  . . . .  . . . .\")"
        ));
        let patch = song.tracks[0].instrument.unwrap().synth.unwrap().patch;
        assert_eq!(patch.fm.unwrap().algorithm as usize, algo - 1);
        assert!(
            song.render(RATE, 1).unwrap().iter().any(|v| v.abs() > 0.02),
            "algoritmo {algo}"
        );
    }
    let Err(err) = song(&format!("local x = 1\nfm{{ {four} }}")) else {
        panic!("cuatro operadores con el algoritmo 1");
    };
    assert!(
        err.contains("song.lua:3:")
            && err.contains("ops tiene 4 operadores y el algoritmo 1 usa 2"),
        "{err}"
    );
}
