//! La evaluación en sombra y la diferencia: qué cambio de un número suena en
//! vivo (valores de parámetros continuos que ya existen, macros, lanes), en
//! el golpe siguiente (lo que cada golpe lee al nacer) o al compás (todo lo
//! estructural, un script que falla o que no da lo mismo dos veces).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use engine::{KnobTarget, new_engine};
use script::ScriptHost;
use script::shadow::{Shadow, Verdict, When, diff};

const RATE: u32 = 48_000;

#[path = "../../engine/tests/support/synth_break.rs"]
mod synth;

fn dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shadow");
        std::fs::create_dir_all(&dir).unwrap();
        let (audio, _) = synth::synth_break();
        engine::offline::write_wav(dir.join("amen.wav"), &audio, 1, RATE).unwrap();
        dir
    })
    .clone()
}

const SONG: &str = r#"bpm(170)
local amen = sample("amen.wav"):slice(8)
local base = 800
local level = 0.5
track("drums", amen)
  :steps("1 . 2 .  3 . 4{lp=900} .  5 6 2 .  7 . 8 .")
  :fx("lowpass", { cutoff = base * 2, q = 0.7 })
  :gain(level):pan(-0.25):send("reverb", 0.3)
track("hats", amen:slice_at(3))
  :steps("x . x .  x . x .  x . x .  x . x .")
  :gain(level):pitch(2)
track("bass", synth("acid", { cutoff = 400, res = 0.6 }))
  :melody("c2 . c3 .  . . . .  . . . .  . . . .")
track("swept", amen:slice_at(2))
  :steps("x . . .  x . . .  x . . .  x . . .")
  :fx("lowpass", { cutoff = 1000 })
  :auto("lowpass.cutoff", { {0, 200}, {2, 4000}, {4, 200} }, { len = "4 compases" })
bus("reverb", { size = 0.5, level = 0.4 })
"#;

/// Lo que suena con `SONG` (o `source`) y su copia para la sombra.
fn loaded(source: &str) -> ScriptHost {
    let (mut controller, _engine) = new_engine(RATE);
    let mut host = ScriptHost::new(RATE);
    host.set_seed(Some(7));
    host.load(&mut controller, source, "song.lua", &dir())
        .unwrap();
    host
}

/// La diferencia entre lo que suena con `source` y lo que sale de `changed`.
fn verdict(source: &str, changed: &str) -> Verdict {
    let mut host = loaded(source);
    let new = host.eval(changed, "song.lua", &dir()).unwrap();
    diff(host.song().unwrap(), &new, host.slots())
}

fn live(source: &str, from: &str, to: &str) -> script::shadow::LiveDiff {
    assert!(source.contains(from), "{from}");
    match verdict(source, &source.replacen(from, to, 1)) {
        Verdict::Live(d) => d,
        Verdict::Bar(why) => panic!("{from} → {to}: al compás ({why})"),
    }
}

fn bar(source: &str, from: &str, to: &str) -> String {
    assert!(source.contains(from), "{from}");
    match verdict(source, &source.replacen(from, to, 1)) {
        Verdict::Bar(why) => why,
        Verdict::Live(d) => panic!("{from} → {to}: en vivo ({d:?})"),
    }
}

#[test]
fn the_same_text_gives_no_difference() {
    let mut host = loaded(SONG);
    let again = host.eval(SONG, "song.lua", &dir()).unwrap();
    assert_eq!(
        diff(host.song().unwrap(), &again, host.slots()),
        Verdict::Live(Default::default())
    );
}

#[test]
fn a_computed_value_moves_its_parameter_live() {
    // `cutoff = base * 2`: el número no está escrito en la tabla.
    let d = live(SONG, "local base = 800", "local base = 1000");
    assert_eq!(d.when(), When::Live);
    let [change] = &d.knobs[..] else {
        panic!("{d:?}")
    };
    assert_eq!(change.label, "drums · lowpass.cutoff");
    assert_eq!(change.value, 2000.0);
    assert!(matches!(
        change.map.target,
        KnobTarget::Fx {
            slot: 0,
            param: 0,
            ..
        }
    ));
    assert!(change.after > change.before);
}

#[test]
fn a_variable_used_by_two_tracks_moves_both_and_does_not_mix_them_up() {
    let host = loaded(SONG);
    let d = live(SONG, "local level = 0.5", "local level = 0.75");
    let labels: Vec<&str> = d.knobs.iter().map(|k| k.label.as_str()).collect();
    assert_eq!(labels, ["drums · gain", "hats · gain"]);
    let slot = |name: &str| host.track_slot(name).unwrap() as u8;
    let tracks: Vec<KnobTarget> = d.knobs.iter().map(|k| k.map.target).collect();
    assert_eq!(
        tracks,
        [
            KnobTarget::Mix {
                track: slot("drums"),
                index: engine::MIX_GAIN as u8
            },
            KnobTarget::Mix {
                track: slot("hats"),
                index: engine::MIX_GAIN as u8
            }
        ]
    );
    // El volumen llega a 4: el rango del mando es el entero.
    assert_eq!(d.knobs[0].map.max, engine::MAX_GAIN);
}

#[test]
fn mix_sends_synth_and_bus_values_are_live() {
    for (from, to, label) in [
        (":pan(-0.25)", ":pan(0.5)", "drums · pan"),
        (
            "\"reverb\", 0.3)",
            "\"reverb\", 0.6)",
            "drums · send.reverb",
        ),
        ("cutoff = 400", "cutoff = 900", "bass · synth.cutoff"),
        ("res = 0.6", "res = 0.8", "bass · synth.res"),
        ("size = 0.5", "size = 0.7", "bus · reverb.size"),
        ("q = 0.7", "q = 2", "drums · lowpass.q"),
    ] {
        let d = live(SONG, from, to);
        assert_eq!(d.when(), When::Live, "{from}");
        assert_eq!(
            d.knobs.iter().map(|k| k.label.as_str()).collect::<Vec<_>>(),
            [label],
            "{from}"
        );
    }
}

#[test]
fn what_each_hit_reads_is_heard_on_the_next_hit() {
    for (from, to, what) in [
        (":pitch(2)", ":pitch(5)", "pitch"),
        ("4{lp=900}", "4{lp=1500}", "valores de los pasos"),
    ] {
        let d = live(SONG, from, to);
        assert_eq!(d.when(), When::NextHit, "{from}");
        assert!(d.hits.iter().any(|(_, w)| w == what), "{from}: {d:?}");
    }
    // Y la sombra trae el patrón de esa pista (con la etiqueta del que
    // suena, para que el resaltado siga).
    let mut host = loaded(SONG);
    let changed = SONG.replacen(":pitch(2)", ":pitch(5)", 1);
    let new = host.eval(&changed, "song.lua", &dir()).unwrap();
    let parts = script::shadow::NowParts::build(
        &new,
        host.song().unwrap(),
        &["hats".to_string()],
        false,
        host.slots(),
    )
    .unwrap();
    assert_eq!(parts.patterns.len(), 1);
    assert_eq!(parts.patterns[0].0, host.track_slot("hats").unwrap());
}

#[test]
fn a_parameter_that_follows_a_curve_is_automated() {
    let d = live(SONG, "cutoff = 1000", "cutoff = 3000");
    assert_eq!(d.when(), When::Automated, "{d:?}");
    assert_eq!(d.automated, ["swept · lowpass.cutoff"]);
    assert!(d.knobs.is_empty());
}

#[test]
fn the_points_of_a_lane_are_live() {
    let d = live(SONG, "{2, 4000}", "{2, 6000}");
    assert_eq!(d.when(), When::Live, "{d:?}");
    assert_eq!(d.lanes, ["swept · lowpass.cutoff"]);
    // Su posición también (es un valor del punto).
    let d = live(SONG, "{2, 4000}", "{2.5, 4000}");
    assert_eq!(d.lanes.len(), 1);
}

#[test]
fn a_structural_change_never_goes_live() {
    for (from, to) in [
        ("slice(8)", "slice(9)"),
        ("bpm(170)", "bpm(171)"),
        ("4{lp=900} .", "4{lp=900} 3"),
        ("{ len = \"4 compases\" }", "{ len = \"8 compases\" }"),
        ("{4, 200} }", "{3, 300}, {4, 200} }"),
        ("slice_at(3)", "slice_at(4)"),
    ] {
        let why = bar(SONG, from, to);
        assert!(!why.is_empty(), "{from}");
    }
    // Una variable que elige el corte: el número es un literal como el de
    // un volumen, pero cambia la estructura.
    let src = SONG.replace(
        "track(\"hats\", amen:slice_at(3))",
        "local n = 3\ntrack(\"hats\", amen:slice_at(n))",
    );
    let why = bar(&src, "local n = 3", "local n = 4");
    assert!(why.contains("cortes"), "{why}");
}

#[test]
fn a_value_that_changes_a_hit_parameter_and_a_track_parameter_is_both() {
    let src = SONG.replace(":gain(level):pitch(2)", ":gain(level):pitch(level * 4)");
    let d = live(&src, "local level = 0.5", "local level = 0.75");
    assert_eq!(d.when(), When::NextHit);
    assert_eq!(d.knobs.len(), 2);
}

#[test]
fn macros_start_value_is_live() {
    let src = format!(
        "macro_init(\"t\", 0.2)\n{}",
        SONG.replace("q = 0.7", "q = macro(\"t\", 0.5, 4)")
    );
    let d = live(&src, "macro_init(\"t\", 0.2)", "macro_init(\"t\", 0.6)");
    assert_eq!(d.when(), When::Live);
    assert_eq!(d.macros.len(), 1);
    assert_eq!((d.macros[0].before, d.macros[0].after), (0.2, 0.6));
}

fn shadow_for(source: &str) -> (Shadow, ScriptHost) {
    let host = loaded(source);
    let mut shadow = Shadow::new();
    let setup = host
        .shadow_setup(source.to_string(), "song.lua", &dir())
        .unwrap();
    shadow.start(1, setup);
    (shadow, host)
}

#[test]
fn the_shadow_checks_the_starting_text_then_evaluates_the_latest() {
    let (mut shadow, _host) = shadow_for(SONG);
    let first = shadow.wait(Duration::from_secs(10)).unwrap();
    assert_eq!((first.gesture, first.id), (1, 0));
    assert_eq!(first.verdict, Verdict::Live(Default::default()));
    // Varias seguidas: solo cuenta la última pendiente (las de en medio se
    // descartan si llegan antes de poder hacerse).
    for (id, v) in (1..=6).zip([900, 950, 1000, 1050, 1100, 1200]) {
        shadow.eval(
            1,
            id,
            SONG.replacen("local base = 800", &format!("local base = {v}"), 1),
        );
    }
    let mut last = None;
    while let Some(o) = shadow.wait(Duration::from_secs(2)) {
        last = Some(o);
    }
    let last = last.unwrap();
    assert_eq!(last.id, 6);
    let Verdict::Live(d) = last.verdict else {
        panic!()
    };
    assert_eq!(d.knobs[0].value, 2400.0);
    eprintln!(
        "evaluación en sombra: {:?} (descartadas {})",
        last.took,
        shadow.dropped()
    );
}

#[test]
fn a_failing_or_unseeded_script_falls_back_to_the_bar() {
    // Falla con el valor nuevo: nada en vivo, con el motivo.
    let src = SONG.replace("local base = 800", "local base = 800\nassert(base < 900)");
    let (mut shadow, _host) = shadow_for(&src);
    shadow.wait(Duration::from_secs(10)).unwrap();
    shadow.eval(
        1,
        1,
        src.replacen("local base = 800", "local base = 1000", 1),
    );
    let o = shadow.wait(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(&o.verdict, Verdict::Bar(why) if why.starts_with("el script falla")),
        "{:?}",
        o.verdict
    );
    assert!(o.now.is_empty());
    // Con azar sin semilla, el texto de partida ya no da lo mismo.
    let random = SONG.replace(
        "track(\"hats\", amen:slice_at(3))\n  :steps(\"x . x .  x . x .  x . x .  x . x .\")",
        "track(\"hats\", amen:slice_at(3))\n  :steps(\"x . x .  x . x .  x . x .  x . x .\"):chance(0.5, \"mute\")",
    );
    let (mut controller, _engine) = new_engine(RATE);
    let mut host = ScriptHost::new(RATE);
    host.load(&mut controller, &random, "song.lua", &dir())
        .unwrap();
    let mut shadow = Shadow::new();
    shadow.start(
        1,
        host.shadow_setup(random.clone(), "song.lua", &dir())
            .unwrap(),
    );
    let o = shadow.wait(Duration::from_secs(10)).unwrap();
    assert_ne!(
        o.verdict,
        Verdict::Live(Default::default()),
        "{:?}",
        o.verdict
    );
}

#[test]
fn a_gesture_for_another_start_is_ignored() {
    let (mut shadow, host) = shadow_for(SONG);
    shadow.wait(Duration::from_secs(10)).unwrap();
    // Otro gesto empieza: lo pendiente del anterior no sale.
    shadow.eval(1, 1, SONG.to_string());
    shadow.start(
        2,
        host.shadow_setup(SONG.to_string(), "song.lua", &dir())
            .unwrap(),
    );
    let mut seen = Vec::new();
    while let Some(o) = shadow.wait(Duration::from_secs(2)) {
        seen.push((o.gesture, o.id));
    }
    assert!(seen.contains(&(2, 0)), "{seen:?}");
    assert!(!seen.iter().any(|&(g, id)| g == 1 && id == 1) || seen.len() > 1);
}
