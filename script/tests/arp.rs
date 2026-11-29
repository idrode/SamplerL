//! `arp(notas, opciones)`: lo que devuelve, los errores con la línea (y lo
//! anterior sigue sonando) y que el registro dice lo mismo que el módulo.

use std::path::Path;

use engine::new_engine;
use script::{ScriptHost, Song, api, arp};

const RATE: u32 = 48_000;

fn host_load(host: &mut ScriptHost, source: &str) -> Result<Song, String> {
    let (mut controller, _engine) = new_engine(RATE);
    let source = format!("bpm(120)\n{source}");
    host.load(&mut controller, &source, "song.lua", Path::new("."))
        .cloned()
        .map_err(|e| e.to_string())
}

fn song(source: &str) -> Result<Song, String> {
    host_load(&mut ScriptHost::new(RATE), source)
}

/// El texto que da `tostring(arp(...))`, por el error que lo enseña.
fn text(call: &str) -> String {
    let Err(err) = song(&format!("error(\"<\" .. tostring({call}) .. \">\")")) else {
        panic!("{call}: tenía que dar el error con el texto");
    };
    let start = err.find('<').expect("el texto entre < >") + 1;
    let end = err.rfind('>').unwrap();
    err[start..end].to_string()
}

#[test]
fn tostring_gives_the_melody_text() {
    assert_eq!(
        text("arp(\"c3 eb3 g3\")"),
        "c3 d#3 g3 c3  d#3 g3 c3 d#3  g3 c3 d#3 g3  c3 d#3 g3 c3"
    );
    assert_eq!(
        text("arp({ \"g3\", 48, \"eb3\" }, { modo = \"orden\", largo = 4 })"),
        "g3 c3 d#3 g3"
    );
    assert_eq!(
        text(
            "arp(\"c3+eb3+g3\", { modo = \"baja\", oct = 2, div = \"1/8\", largo = \"1 compás\" })"
        ),
        "g4 _ d#4 _  c4 _ g3 _  d#3 _ c3 _  g4 _ d#4 _"
    );
    assert_eq!(
        text("arp(\"c3 eb3 g3\", { gate = \"legato\", div = 2, largo = 8, acento = \"x .\" })"),
        "c3! _ d#3/ _  g3!/ _ c3/ _"
    );
}

#[test]
fn errors_say_the_line_and_the_old_song_keeps_playing() {
    let cases = [
        ("arp(\"\")", "la entrada no tiene notas"),
        ("arp({})", "la entrada no tiene notas"),
        ("arp(\"c3 h3\")", "\"h3\" no es una nota con octava"),
        ("arp(\"c eb g\")", "\"c\" necesita su octava"),
        ("arp(string.rep(\"c3 \", 33))", "como mucho 32"),
        ("arp({ 200 })", "números MIDI (0 a 127)"),
        ("arp(42)", "las notas van en un texto"),
        (
            "arp(\"c3\", { modo = \"arriba\" })",
            "no es un modo (hay: sube, baja",
        ),
        ("arp(\"c3\", { oct = 5 })", "oct = 5 es un entero de 1 a 4"),
        (
            "arp(\"c3\", { oct = 1.5 })",
            "oct = 1.5 es un entero de 1 a 4",
        ),
        (
            "arp(\"c3\", { oct_modo = \"todas\" })",
            "es \"ciclo\" o \"nota\"",
        ),
        (
            "arp(\"c3\", { div = \"1/12\" })",
            "sin tresillos): prueba \"1/16\"",
        ),
        ("arp(\"c3\", { div = \"1/6\" })", "prueba \"3/16\""),
        ("arp(\"c3\", { div = 0 })", "div = 0 es un entero de 1 a 64"),
        ("arp(\"c3\", { gate = 0 })", "gate = 0: de 0.05 a 1"),
        ("arp(\"c3\", { gate = \"corto\" })", "o \"legato\""),
        (
            "arp(\"c3\", { swing = 90 })",
            "swing = 90: de 50 (recto) a 75",
        ),
        (
            "arp(\"c3\", { acento = \"x o\" })",
            "cada posición es x o .",
        ),
        (
            "arp(\"c3\", { acento_vol = 0.5 })",
            "acento_vol necesita acento",
        ),
        ("arp(\"c3\", { largo = 65 })", "es un entero de 1 a 64"),
        (
            "arp(\"c3\", { largo = \"8 compases\" })",
            "el patrón va de 1 a 64 pasos",
        ),
        ("arp(\"c3\", { largo = \"mucho\" })", "es \"N compases\""),
        ("arp(\"c3\", { modo = \"azar\" })", "necesita su semilla"),
        ("arp(\"g9\", { oct = 2 })", "se sale de MIDI"),
        (
            "arp(\"c3\", { velocidad = 2 })",
            "clave desconocida \"velocidad\"",
        ),
        (
            "arp(\"c3\", { oct = ramp(1, 4, \"1 compás\") })",
            "oct no admite ramp() ni lfo()",
        ),
        (
            "arp(\"c3\", { por_paso = { \"@0.5 r2\" } })",
            "lleva espacios",
        ),
        ("arp(\"c3\", { unicas = 1 })", "es true o false"),
    ];
    for (line, expected) in cases {
        let mut host = ScriptHost::new(RATE);
        let ok = host_load(
            &mut host,
            "track(\"b\", synth(\"acid\")):melody(\"c . . .  . . . .  . . . .  . . . .\")",
        )
        .unwrap();
        let source = format!(
            "local x = 1\nlocal a = {line}\ntrack(\"b\", synth(\"acid\")):melody(\"c . . .  . . . .  . . . .  . . . .\")"
        );
        let Err(err) = host_load(&mut host, &source) else {
            panic!("{line}: debería fallar");
        };
        assert!(err.contains("song.lua:3:"), "{line}: {err}");
        assert!(err.contains(expected), "{line}: {err}");
        // Sigue sonando lo anterior: la canción cargada es la de antes.
        assert_eq!(
            host.song().map(|s| s.tracks.len()),
            Some(ok.tracks.len()),
            "{line}"
        );
    }
}

#[test]
fn the_registry_says_what_the_module_does() {
    let modes: Vec<&str> = arp::MODES.iter().map(|(n, _)| *n).collect();
    let registry: Vec<&str> = api::ARP_MODES.iter().map(|(n, _)| *n).collect();
    assert_eq!(modes, registry);
    let param = api::ARP_PARAMS.iter().find(|p| p.name == "modo").unwrap();
    assert_eq!(param.values, modes.as_slice());
    let oct_modes: Vec<&str> = arp::OCT_MODES.iter().map(|(n, _)| *n).collect();
    let param = api::ARP_PARAMS
        .iter()
        .find(|p| p.name == "oct_modo")
        .unwrap();
    assert_eq!(param.values, oct_modes.as_slice());
    assert!(api::call_table("arp", 1, &[]).is_some());
    // Todas sus claves, con sus plantillas, cargan.
    song("local a = arp(\"c3 eb3 g3\", { modo = \"azar\", semilla = 1, oct = 2, oct_modo = \"nota\",\n  \
          div = \"1/8\", gate = 0.5, swing = 58, acento = \"x . . x\", acento_vol = 0.6,\n  \
          silencios = \"x x . x\", por_paso = { \"\", \"r2\" }, largo = 32, inicio = 1, unicas = true })")
        .unwrap();
}

#[path = "../../engine/tests/support/synth_break.rs"]
mod synth_break;

/// Una carpeta con `amen.wav` (el break sintético), para los cortes.
fn samples() -> std::path::PathBuf {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("arp_samples");
        std::fs::create_dir_all(&dir).unwrap();
        let (audio, _) = synth_break::synth_break();
        engine::offline::write_wav(dir.join("amen.wav"), &audio, 1, synth_break::RATE).unwrap();
        dir
    })
    .clone()
}

fn render(source: &str, bars: u64) -> Vec<f32> {
    let (mut controller, _engine) = new_engine(RATE);
    let mut host = ScriptHost::new(RATE);
    host.set_seed(Some(3));
    let source = format!("bpm(124)\n{source}");
    let song = host
        .load(&mut controller, &source, "song.lua", &samples())
        .unwrap_or_else(|e| panic!("{source}\n→ {e}"))
        .clone();
    song.render(RATE, bars).unwrap()
}

/// Lo mismo escrito a mano: el texto que da `tostring` sobre `steps` pasos.
fn by_hand(call: &str, steps: usize) -> String {
    let call = if steps == 16 || call.contains("largo") {
        call.to_string()
    } else {
        call.replacen(" })", &format!(", largo = {steps} }})"), 1)
    };
    text(&call)
}

#[test]
fn it_sounds_like_writing_it_by_hand_on_every_kind_of_track() {
    let instruments = [
        (
            "sh101{ cutoff = 900, glide = 60, glide_mode = \"auto\" }",
            16,
        ),
        ("synth(\"sub\", { tone = 300, root = \"C2\" })", 16),
        (
            "subharm{ o1 = { div = 1, rdiv = 4 }, s1 = { div = 2, rdiv = 2, level = 0.6 } }",
            16,
        ),
        ("synth(\"acid\", { cutoff = 500, res = 0.7 })", 16),
        ("sample(\"amen.wav\"):instrument({ root = \"C3\" })", 16),
        // Una pista de cortes: C4 es el corte 1 tal cual.
        ("sample(\"amen.wav\"):slice(8)", 16),
        // Una pista de 32 pasos sin `largo`: el arpegio llena los 32.
        ("sh101{}", 32),
    ];
    let calls = [
        "arp(\"c3 eb3 g3\", { modo = \"sube_baja\", oct = 2 })",
        "arp(\"c3 eb3 g3 bb3\", { modo = \"converge\", div = \"1/8\", gate = 0.5 })",
        "arp(\"c4 eb4 g4\", { modo = \"azar\", semilla = 7, silencios = \"x x . x\", acento = \"x . . x\", acento_vol = 0.6 })",
    ];
    for (instrument, steps) in instruments {
        let slices = instrument.ends_with(":slice(8)");
        let length = if steps == 16 {
            String::new()
        } else {
            format!(":length({steps})")
        };
        for call in calls {
            // En cortes, las notas cerca de C4 (el corte 1 tal cual).
            let call = if slices {
                call.replace("c3 eb3 g3", "c4 eb4 g4").replace("bb3", "bb4")
            } else {
                call.to_string()
            };
            let a = render(
                &format!("track(\"t\", {instrument}){length}:melody({call})"),
                2,
            );
            let b = render(
                &format!(
                    "track(\"t\", {instrument}){length}:melody(\"{}\")",
                    by_hand(&call, steps)
                ),
                2,
            );
            assert!(
                a.iter().any(|v| v.abs() > 0.01),
                "{instrument}: {call}: no suena"
            );
            assert!(a == b, "{instrument}: {call}: no suena como a mano");
        }
    }
}

#[test]
fn legato_and_accents_work_on_the_synths() {
    for instrument in [
        "sh101{ glide = 80, glide_mode = \"auto\" }",
        "synth(\"acid\")",
        "synth(\"sub\")",
    ] {
        let call = "arp(\"c3 eb3 g3\", { gate = \"legato\", div = \"1/8\", acento = \"x . . x\" })";
        let a = render(&format!("track(\"t\", {instrument}):melody({call})"), 1);
        let b = render(
            &format!(
                "track(\"t\", {instrument}):melody(\"{}\")",
                by_hand(call, 16)
            ),
            1,
        );
        assert!(a == b, "{instrument}");
    }
    // En los cortes, ! y / no valen: el error de melody, con la línea.
    let Err(err) = song(
        "local x = 1\ntrack(\"t\", sample(\"x.wav\"):slice(1)):melody(arp(\"c4\", { acento = \"x\" }))",
    ) else {
        panic!("el acento en cortes");
    };
    assert!(
        err.contains("song.lua:3:") && err.contains("sintetizadores"),
        "{err}"
    );
}

#[test]
fn the_swing_of_arp_is_the_swing_of_the_track() {
    // Con semicorcheas, swing en las notas pares = pista:swing.
    let call = "arp(\"c3 eb3 g3\", { modo = \"sube\", swing = 62 })";
    let a = render(&format!("track(\"t\", sh101{{}}):melody({call})"), 2);
    let b = render(
        &format!(
            "track(\"t\", sh101{{}}):melody(\"{}\"):swing(62)",
            by_hand("arp(\"c3 eb3 g3\", { modo = \"sube\" })", 16)
        ),
        2,
    );
    assert!(a == b, "el swing de arp no es el de la pista");
    // Con corcheas, mueve las notas pares (pasos 3, 7, 11, 15) y nada más.
    let mut host = ScriptHost::new(RATE);
    let song = host_load(
        &mut host,
        "track(\"t\", sh101{}):melody(arp(\"c3 eb3 g3\", { div = \"1/8\", swing = 60 }))",
    )
    .unwrap();
    let steps = &song.tracks[0].steps;
    for (i, slot) in steps.iter().enumerate() {
        let delay = slot.map_or(0.0, |s| s.delay);
        let want = if i % 4 == 2 { 0.4 } else { 0.0 };
        assert!((delay - want).abs() < 1e-5, "paso {}: {delay}", i + 1);
    }
}

#[test]
fn it_works_inside_every_and_needs_nothing_to_be_the_same() {
    let a = render(
        "track(\"t\", sh101{}):melody(\"c3 . . .  . . . .  . . . .  . . . .\")\n  \
         :every(2, function(b) b:melody(arp(\"c3 eb3 g3\", { modo = \"baja\" })) end)",
        2,
    );
    let b = render(
        &format!(
            "track(\"t\", sh101{{}}):melody(\"c3 . . .  . . . .  . . . .  . . . .\")\n  \
             :every(2, function(b) b:melody(\"{}\") end)",
            by_hand("arp(\"c3 eb3 g3\", { modo = \"baja\" })", 16)
        ),
        2,
    );
    assert!(a == b);
    // Un largo que no es el de la pista: el error de melody.
    let Err(err) = song("track(\"t\", sh101{}):melody(arp(\"c3\", { largo = 8 }))") else {
        panic!("largo distinto de la pista");
    };
    assert!(err.contains("8"), "{err}");
}

/// Tiempo de carga con arpegios grandes (ignorado; con `--release
/// --nocapture`): 8 pistas de 64 pasos con 32 notas, 2 octavas y todas las
/// opciones, frente a las mismas pistas escritas a mano.
#[test]
#[ignore]
fn load_time_with_big_arpeggios() {
    let notes: Vec<String> = (0..32).map(|i| arp::melody_note(48 + i)).collect();
    let call = format!(
        "arp(\"{}\", {{ modo = \"sube_baja\", oct = 2, div = 1, gate = \"legato\", swing = 58, \
         acento = \"x . . x . x\", silencios = \"x x x . x\", por_paso = {{ \"\", \"@0.8\" }}, inicio = 3 }})",
        notes.join(" ")
    );
    let with_arp: String = (0..8)
        .map(|i| format!("track(\"t{i}\", sh101{{ root = \"A#4\" }}):length(64):melody({call})\n"))
        .collect();
    let text = by_hand(&call, 64);
    let by_hand_song: String = (0..8)
        .map(|i| {
            format!("track(\"t{i}\", sh101{{ root = \"A#4\" }}):length(64):melody(\"{text}\")\n")
        })
        .collect();
    let time = |source: &str| {
        let mut host = ScriptHost::new(RATE);
        let start = std::time::Instant::now();
        for _ in 0..20 {
            host_load(&mut host, source).unwrap();
        }
        start.elapsed().as_secs_f64() / 20.0 * 1e3
    };
    println!(
        "carga: con arp {:.2} ms, escrito a mano {:.2} ms",
        time(&with_arp),
        time(&by_hand_song)
    );
}
