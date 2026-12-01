use super::*;

/// Los trozos de un texto como (texto, clase), línea a línea seguidas.
fn pieces(text: &str) -> Vec<(String, Class)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let all = spans(&lines);
    let mut out = Vec::new();
    for (line, spans) in lines.iter().zip(all) {
        let chars: Vec<char> = line.chars().collect();
        for s in spans {
            out.push((chars[s.cols.clone()].iter().collect(), s.class));
        }
    }
    out
}

fn class_of(text: &str, piece: &str) -> Option<Class> {
    pieces(text)
        .into_iter()
        .find(|(p, _)| p == piece)
        .map(|(_, c)| c)
}

fn all_of(text: &str, class: Class) -> Vec<String> {
    pieces(text)
        .into_iter()
        .filter(|(_, c)| *c == class)
        .map(|(p, _)| p)
        .collect()
}

/// Los trozos de cada línea están ordenados, no se pisan, no están vacíos y
/// caben en la línea.
fn well_formed(lines: &[&str]) {
    for (line, spans) in lines.iter().zip(spans(lines)) {
        let len = line.chars().count().min(MAX_COLS);
        let mut end = 0;
        for s in &spans {
            assert!(!s.cols.is_empty(), "{line:?}: {spans:?}");
            assert!(s.cols.start >= end, "{line:?}: {spans:?}");
            assert!(s.cols.end <= len, "{line:?}: {spans:?}");
            end = s.cols.end;
        }
    }
}

#[test]
fn keywords_constants_and_names() {
    let text = "local x = nil\nif true then return false end\nfor i, v in ipairs(t) do end";
    assert_eq!(class_of(text, "local"), Some(Class::Keyword));
    assert_eq!(class_of(text, "nil"), Some(Class::Constant));
    assert_eq!(class_of(text, "true"), Some(Class::Constant));
    assert_eq!(class_of(text, "then"), Some(Class::Keyword));
    assert_eq!(class_of(text, "x"), Some(Class::Definition));
    assert_eq!(all_of(text, Class::Definition), ["x", "i", "v"]);
    assert_eq!(class_of(text, "ipairs"), Some(Class::Builtin));
    assert_eq!(class_of(text, "t"), Some(Class::Variable));
    // `and`, `or` y `not` son palabras clave.
    assert_eq!(class_of("a = b and not c", "and"), Some(Class::Keyword));
    assert_eq!(class_of("a = b and not c", "not"), Some(Class::Keyword));
    // Un nombre que empieza como una palabra clave no lo es.
    assert_eq!(class_of("local endx = 1", "endx"), Some(Class::Definition));
    assert_eq!(class_of("print(ending)", "ending"), Some(Class::Variable));
}

#[test]
fn functions_and_their_parameters_are_definitions() {
    let text = "local function crea(a, b, ...)\n  return a\nend\nfunction M.x:y(c) end\nevery(4, function(t) end)";
    assert_eq!(
        all_of(text, Class::Definition),
        ["crea", "a", "b", "M", "x", "y", "c", "t"]
    );
    assert_eq!(class_of(text, "..."), Some(Class::Operator));
}

#[test]
fn comments_line_and_block_with_levels() {
    assert_eq!(
        pieces("bpm(1) -- hola"),
        pieces_of(&[
            ("bpm", Class::Api),
            ("(", Class::Bracket),
            ("1", Class::Number),
            (")", Class::Bracket),
            ("-- hola", Class::Comment)
        ])
    );
    // De bloque en una línea, y lo que sigue es código.
    assert_eq!(
        class_of("--[[ a ]] x = 1", "--[[ a ]]"),
        Some(Class::Comment)
    );
    assert_eq!(class_of("--[[ a ]] x = 1", "1"), Some(Class::Number));
    // De varias líneas y con nivel: `]]` no lo cierra.
    let text = "--[==[ uno\n]] dos ]=]\ntres ]==] bpm(2)";
    assert_eq!(
        all_of(text, Class::Comment),
        ["--[==[ uno", "]] dos ]=]", "tres ]==]"]
    );
    assert_eq!(class_of(text, "bpm"), Some(Class::Api));
    // `-- [[` (con espacio) es de línea.
    let text = "-- [[ no\nbpm(1)";
    assert_eq!(class_of(text, "bpm"), Some(Class::Api));
    // Sin cerrar: hasta el final del texto.
    let text = "--[[ sin cerrar\nbpm(1)\n";
    assert_eq!(all_of(text, Class::Comment), ["--[[ sin cerrar", "bpm(1)"]);
}

fn pieces_of(list: &[(&str, Class)]) -> Vec<(String, Class)> {
    list.iter().map(|(p, c)| (p.to_string(), *c)).collect()
}

#[test]
fn strings_quotes_escapes_and_long_ones() {
    assert_eq!(
        class_of(r#"x = "a \" b""#, r#""a \" b""#),
        Some(Class::String)
    );
    assert_eq!(class_of(r"x = 'it\'s'", r"'it\'s'"), Some(Class::String));
    // Una comilla de la otra clase no cierra.
    assert_eq!(class_of(r#"x = "it's""#, r#""it's""#), Some(Class::String));
    // Sin cerrar: solo hasta el final de la línea (la siguiente, código).
    let text = "x = \"abc\nbpm(1)";
    assert_eq!(class_of(text, "\"abc"), Some(Class::String));
    assert_eq!(class_of(text, "bpm"), Some(Class::Api));
    // Con `\` al final, sigue en la siguiente.
    let text = "x = \"abc\\\ndef\" bpm(1)";
    assert_eq!(all_of(text, Class::String), ["\"abc\\", "def\""]);
    assert_eq!(class_of(text, "bpm"), Some(Class::Api));
    // Largas, con niveles y anidadas en apariencia.
    let text = "x = [==[ a ]] [[ b ]=]\nc ]==] .. y";
    assert_eq!(
        all_of(text, Class::String),
        ["[==[ a ]] [[ b ]=]", "c ]==]"]
    );
    assert_eq!(class_of(text, ".."), Some(Class::Operator));
    assert_eq!(class_of(text, "y"), Some(Class::Variable));
    // `[` sin el segundo es un corchete.
    assert_eq!(class_of("t[1]", "["), Some(Class::Bracket));
    assert_eq!(class_of("t[ [[x]] ]", "[[x]]"), Some(Class::String));
}

#[test]
fn numbers_good_and_bad() {
    for good in [
        "0", "120", "3.", ".5", "0.25", "1e3", "1E+10", "2.5e-3", "0xff", "0XA", "0x1p4",
        "0xA.8p0", "0x.1P-2",
    ] {
        assert_eq!(pieces(good), pieces_of(&[(good, Class::Number)]), "{good}");
    }
    for bad in ["3..4", "1e", "0x", "3abc", "1.2.3", "0xg", "1e+"] {
        assert_eq!(pieces(bad), pieces_of(&[(bad, Class::Invalid)]), "{bad}");
    }
    // Un número y la concatenación con espacios: bien.
    assert_eq!(all_of("x = 3 .. 4", Class::Number), ["3", "4"]);
}

#[test]
fn operators_separators_and_brackets() {
    let text = "a = b // 2 == c ~= d <= e >= f .. g << 1 >> 2 # t ; h:i() j.k ::l::";
    for op in ["=", "//", "==", "~=", "<=", ">=", "..", "<<", ">>", "#"] {
        assert_eq!(class_of(text, op), Some(Class::Operator), "{op}");
    }
    for sep in [";", ":", ".", "::"] {
        assert_eq!(class_of(text, sep), Some(Class::Separator), "{sep}");
    }
    assert_eq!(class_of(text, "("), Some(Class::Bracket));
    // Caracteres que Lua no entiende.
    assert_eq!(class_of("a = $b", "$"), Some(Class::Invalid));
    assert_eq!(class_of("a = ¿b", "¿"), Some(Class::Invalid));
}

#[test]
fn api_from_the_registry_and_not_own_functions() {
    let text = "bpm(170)\nlocal amen = sample(\"amen.wav\"):slice(8)\ntrack(\"d\", amen):steps(\"1 . 3 .\"):fx(\"filter\", { cutoff = 3000, mio = 2 })\nmia(1)\nprint(math.floor(2), string.format(\"%d\", 1))";
    for api in ["bpm", "sample", "slice", "track", "steps", "fx"] {
        assert_eq!(class_of(text, api), Some(Class::Api), "{api}");
    }
    assert_eq!(class_of(text, "mia"), Some(Class::Function));
    assert_eq!(class_of(text, "cutoff"), Some(Class::Param));
    assert_eq!(class_of(text, "mio"), Some(Class::Key));
    for b in ["print", "math", "floor", "string", "format"] {
        assert_eq!(class_of(text, b), Some(Class::Builtin), "{b}");
    }
    // Una función propia que se llama como un método de la API no es de
    // la API: `steps` solo es de la API como método (`:steps`).
    let text = "local function steps(x) return x end\nprint(steps(\"1 . . .\"))\nobj.steps(1)";
    assert_eq!(all_of(text, Class::Api), Vec::<String>::new());
    assert_eq!(all_of(text, Class::Function), ["steps", "steps"]);
    assert_eq!(class_of(text, "\"1 . . .\""), Some(Class::String));
    // Y un método propio con un nombre que no es de la API.
    assert_eq!(class_of("t:mio(1)", "mio"), Some(Class::Function));
    // Una asignación fuera de una tabla no es una clave.
    assert_eq!(class_of("cutoff = 3", "cutoff"), Some(Class::Variable));
    // En una tabla de varias líneas, sí.
    let text = "sh101{\n  cutoff = 800,\n  res = 0.5,\n  x == 1,\n}";
    assert_eq!(class_of(text, "cutoff"), Some(Class::Param));
    assert_eq!(class_of(text, "x"), Some(Class::Variable));
    assert_eq!(class_of(text, "sh101"), Some(Class::Api));
}

#[test]
fn notation_in_steps_and_melody_strings() {
    let text = "track(\"d\", amen):steps(\"1 . 3'@0.5 kick!/ _ x{lp=800,q=4} 0 2r4 ~\")";
    let p = pieces(text);
    let find = |piece: &str| p.iter().find(|(t, _)| t == piece).map(|(_, c)| *c);
    assert_eq!(find("1"), Some(Class::Slice));
    assert_eq!(find("."), Some(Class::Rest));
    assert_eq!(find("3"), Some(Class::Slice));
    assert_eq!(find("'"), Some(Class::Modifier));
    assert_eq!(find("@0.5"), Some(Class::Modifier));
    assert_eq!(find("kick"), Some(Class::Slice));
    assert_eq!(find("!"), Some(Class::Accent));
    assert_eq!(find("/"), Some(Class::Legato));
    assert_eq!(find("_"), Some(Class::Legato));
    assert_eq!(find("x"), Some(Class::Slice));
    assert_eq!(find("lp"), Some(Class::StepFx));
    assert_eq!(find("800"), Some(Class::Number));
    assert_eq!(find("q"), Some(Class::Param));
    assert_eq!(find("{"), Some(Class::StepFx));
    assert_eq!(find("r4"), Some(Class::Modifier));
    // Lo que el lector no acepta (el corte 0, `~` sin número), de cadena.
    assert_eq!(find("0"), Some(Class::String));
    assert_eq!(find("~"), Some(Class::String));
    assert_eq!(find("\""), Some(Class::String));

    let text = "track(\"b\", sh101{}):melody(\"c3 eb2! . c+e+g _ 5 h2\")";
    let p = pieces(text);
    let find = |piece: &str| p.iter().find(|(t, _)| t == piece).map(|(_, c)| *c);
    assert_eq!(find("c3"), Some(Class::Note));
    assert_eq!(find("eb2"), Some(Class::Note));
    assert_eq!(find("!"), Some(Class::Accent));
    assert_eq!(find("+"), Some(Class::Modifier));
    assert_eq!(find("g"), Some(Class::Note));
    assert_eq!(find("5"), Some(Class::Note));
    // `h2` no es una nota.
    assert_eq!(find("h2"), Some(Class::String));

    // Una cadena que no es notación es una cadena entera.
    assert_eq!(
        class_of("sample(\"1 . 3 .\")", "\"1 . 3 .\""),
        Some(Class::String)
    );
    // También con la llamada partida entre líneas y en `every`.
    let text = "t:steps(\n  \"1 . . .\")";
    assert_eq!(class_of(text, "1"), Some(Class::Slice));
    let text = "every(4, function(c) c:steps \"x . . .\" end)";
    assert_eq!(class_of(text, "x"), Some(Class::Slice));
    // Generadores con notación.
    assert_eq!(class_of("rotate(\"1 . 2 .\", 1)", "2"), Some(Class::Slice));
    assert_eq!(class_of("arp(\"c3 e3 g3\")", "e3"), Some(Class::Note));
}

#[test]
fn state_crosses_lines() {
    let lines = ["x = [[", "dentro", "]] y = 1"];
    let mut state = State::default();
    state = line(lines[0], state, None);
    assert_eq!(state.long, Long::String(0));
    state = line(lines[1], state, None);
    assert_eq!(state.long, Long::String(0));
    state = line(lines[2], state, None);
    assert_eq!(state.long, Long::None);
    // Los corchetes abiertos.
    let state = line("track(\"a\"):fx(\"f\", {", State::default(), None);
    assert_eq!(state.brackets.depth(), 2);
    assert_eq!(state.brackets.top(), Some('{'));
    // Muchos: la cuenta sigue aunque no se sepa el tipo.
    let deep = "(".repeat(40);
    let state = line(&deep, State::default(), None);
    assert_eq!(state.brackets.depth(), 40);
    assert_eq!(state.brackets.top(), None);
    let state = line(&")".repeat(40), state, None);
    assert_eq!(state.brackets.depth(), 0);
}

#[test]
fn odd_input_never_breaks() {
    let odd = [
        "",
        "\"",
        "'\\",
        "--[",
        "--[=",
        "[==",
        "[=[",
        "]]",
        "0x",
        ".",
        "...",
        "a\tb\t\"c\td\"",
        "x = 1\r",
        "\u{200b}\u{200d}x",
        "ｘ = \"漢字🎵\" -- 漢字",
        "t:steps(\"1{\")",
        "t:steps(\"1{lp=}\")",
        "t:steps(\"{}{}{\")",
        "t:melody(\"c+\")",
        "t:steps(\"\\",
        "local function",
        "function(",
        "for",
        "{ = }",
        "\u{fffd}\u{fffd}",
    ];
    well_formed(&odd);
    // Una línea larguísima: solo se lee hasta el tope.
    let long = "a".repeat(MAX_COLS * 3);
    let all = spans(&[long.as_str()]);
    assert_eq!(
        all[0],
        [Span {
            cols: 0..MAX_COLS,
            class: Class::Variable
        }]
    );
    // Algo que abre una cadena larga más allá del tope no se ve.
    let far = format!("{}[[", " ".repeat(MAX_COLS));
    assert_eq!(line(&far, State::default(), None).long, Long::None);
}

/// Un generador sencillo (sin dependencias) para el fuzz.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const ALPHABET: &[&str] = &[
    "a",
    "x",
    "_",
    "1",
    "0x",
    "e",
    ".",
    "..",
    "-",
    "--",
    "[",
    "]",
    "[[",
    "]]",
    "[=[",
    "]=]",
    "=",
    "\"",
    "'",
    "\\",
    "{",
    "}",
    "(",
    ")",
    ":",
    ",",
    " ",
    "\t",
    "\r",
    "local",
    "function",
    "end",
    "steps",
    "melody",
    ":steps(\"",
    "1{lp=",
    "c3",
    "!",
    "/",
    "~",
    "^",
    "@",
    "%",
    "r4",
    "漢",
    "🎵",
    "\u{200b}",
    "\u{fffd}",
    "#",
    "~=",
];

fn random_line(rng: &mut Rng) -> String {
    (0..rng.below(24))
        .map(|_| ALPHABET[rng.below(ALPHABET.len())])
        .collect()
}

#[test]
fn fuzz_random_lines_never_panic_and_stay_well_formed() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let started = std::time::Instant::now();
    let mut rounds = 0;
    // Acotado: unas miles de rondas o un par de segundos.
    while rounds < 4000 && started.elapsed() < std::time::Duration::from_secs(2) {
        let lines: Vec<String> = (0..1 + rng.below(8))
            .map(|_| random_line(&mut rng))
            .collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        well_formed(&refs);
        rounds += 1;
    }
    assert!(rounds > 100);
}

#[test]
fn the_param_tables_list_every_table_of_the_registry() {
    // Cada `pub const X: &[FxParam]` del registro está en PARAM_TABLES o
    // en las listas de efectos, buses, sintetizadores o modulación.
    let source = include_str!("../api.rs");
    let listed = source
        .split("pub const PARAM_TABLES")
        .nth(1)
        .and_then(|s| s.split("];").next())
        .unwrap();
    for line in source.lines() {
        let Some(rest) = line.strip_prefix("pub const ") else {
            continue;
        };
        let Some((name, ty)) = rest.split_once(':') else {
            continue;
        };
        if ty.trim_start().starts_with("&[FxParam]") {
            assert!(
                listed.contains(&format!("{name},")),
                "falta {name} en PARAM_TABLES"
            );
        }
    }
    assert!(is_api_param("cutoff"));
    assert!(is_api_param("ratio"));
    assert!(!is_api_param("cosa_que_no_existe"));
}

#[test]
fn the_index_is_the_position_in_all() {
    for (i, class) in Class::ALL.iter().enumerate() {
        assert_eq!(class.index(), i);
    }
}
