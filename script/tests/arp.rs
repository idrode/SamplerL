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
