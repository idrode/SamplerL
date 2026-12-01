use super::*;

fn color(rgb: (u8, u8, u8)) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

#[test]
fn every_palette_color_reads_on_its_background() {
    for palette in &PALETTES {
        let bg = color(palette.reference);
        let mut colors: Vec<(String, (u8, u8, u8))> = Class::ALL
            .iter()
            .zip(palette.colors)
            .filter_map(|(c, p)| Some((c.key().to_string(), p.rgb?)))
            .collect();
        if let Some(text) = palette.text {
            colors.push(("texto".into(), text));
        }
        for (name, rgb) in colors {
            // En truecolor y en 256 colores (degradado).
            for c in [color(rgb), theme::downgrade(color(rgb))] {
                let ratio = theme::contrast(c, bg).unwrap();
                assert!(
                    ratio >= palette.min_contrast,
                    "{}: {name} {c:?} tiene {ratio:.2}:1 (mínimo {})",
                    palette.name,
                    palette.min_contrast
                );
            }
        }
        // El fondo que pinta es aquel contra el que se mide.
        if let Some(background) = palette.background {
            assert_eq!(background, palette.reference, "{}", palette.name);
        }
    }
    assert!(PALETTES[0].min_contrast >= 4.5);
}

#[test]
fn the_important_classes_stay_apart_in_16_colors() {
    let important = [
        Class::Keyword,
        Class::Comment,
        Class::String,
        Class::Number,
        Class::Api,
        Class::Note,
    ];
    for palette in &PALETTES {
        let config = SyntaxConfig {
            palette,
            ..SyntaxConfig::default()
        };
        let theme = SyntaxTheme::build(&config, Depth::Colors16);
        let looks: Vec<Style> = important.iter().map(|c| theme.style(*c)).collect();
        for (i, a) in looks.iter().enumerate() {
            assert!(
                a.fg.is_some(),
                "{}: {:?} sin color",
                palette.name,
                important[i]
            );
            for (j, b) in looks.iter().enumerate().skip(i + 1) {
                assert_ne!(
                    a, b,
                    "{}: {:?} y {:?} se ven igual",
                    palette.name, important[i], important[j]
                );
            }
        }
        // Todo de los 16 básicos.
        for style in theme.styles {
            assert!(
                !matches!(style.fg, Some(Color::Rgb(..) | Color::Indexed(_))),
                "{style:?}"
            );
        }
    }
}

#[test]
fn depth_degrades_and_styles_can_be_turned_off() {
    let config = SyntaxConfig::default();
    let true_color = SyntaxTheme::build(&config, Depth::TrueColor);
    assert_eq!(
        true_color.style(Class::Api).fg,
        Some(Color::Rgb(0x5f, 0xd7, 0xff))
    );
    let c256 = SyntaxTheme::build(&config, Depth::Colors256);
    assert_eq!(c256.style(Class::Api).fg, Some(Color::Indexed(81)));
    assert!(
        c256.style(Class::Keyword)
            .add_modifier
            .contains(Modifier::BOLD)
    );
    assert!(
        c256.style(Class::Comment)
            .add_modifier
            .contains(Modifier::ITALIC)
    );
    // Las variables, sin color.
    assert_eq!(c256.style(Class::Variable), Style::new());
    let plain = SyntaxTheme::build(
        &SyntaxConfig {
            bold: false,
            italic: false,
            ..SyntaxConfig::default()
        },
        Depth::Colors256,
    );
    assert!(
        plain
            .styles
            .iter()
            .all(|s| !s.add_modifier.intersects(Modifier::BOLD | Modifier::ITALIC))
    );
    assert!(!SyntaxTheme::off().on);
    // La oscura no pinta fondo; la clara, sí.
    assert_eq!(c256.base, Style::new());
    let light = SyntaxTheme::build(
        &SyntaxConfig {
            palette: palette("clara").unwrap(),
            ..SyntaxConfig::default()
        },
        Depth::TrueColor,
    );
    assert_eq!(light.base.bg, Some(Color::Rgb(0xfa, 0xfa, 0xfa)));
    assert_eq!(
        Depth::detect(false, Some("xterm-256color")),
        Depth::Colors256
    );
    assert_eq!(
        Depth::detect(false, Some("tmux-256color")),
        Depth::Colors256
    );
    assert_eq!(Depth::detect(false, Some("linux")), Depth::Colors16);
    assert_eq!(Depth::detect(false, Some("vt220")), Depth::Colors16);
    assert_eq!(Depth::detect(false, Some("xterm")), Depth::Colors256);
    assert_eq!(Depth::detect(true, Some("linux")), Depth::TrueColor);
    assert_eq!(theme::downgrade16(Color::Rgb(250, 0, 0)), Color::LightRed);
}

#[test]
fn config_picks_the_palette_and_loose_colors() {
    use crate::config::Config;
    // Una configuración antigua, sin nada de sintaxis: como siempre y con
    // la paleta por defecto.
    let old = "[colores]\nacento = \"magenta\"\n[editor]\npareja = false\n";
    let config = Config::parse(old, false, "c");
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    assert_eq!(config.theme.accent, Color::Magenta);
    assert_eq!(config.theme.syntax, SyntaxTheme::default());
    // Paleta y colores sueltos, en cualquier orden (los colores antes que
    // la paleta).
    let text = "[colores.sintaxis]\ncomentario = \"#00ff00\"\nnumero = \"lightred\"\nfondo = \"#101010\"\n\
                [colores]\nacento = \"cyan\"\n\
                [editor]\npaleta = \"contraste\"\nsintaxis_colores = \"truecolor\"\nsintaxis_cursiva = false\n";
    let config = Config::parse(text, false, "c");
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    let syntax = config.theme.syntax;
    assert_eq!(syntax.style(Class::Comment).fg, Some(Color::Rgb(0, 255, 0)));
    assert!(
        !syntax
            .style(Class::Comment)
            .add_modifier
            .contains(Modifier::ITALIC)
    );
    assert_eq!(syntax.style(Class::Number).fg, Some(Color::LightRed));
    // Lo demás, de la de contraste.
    assert_eq!(
        syntax.style(Class::Keyword).fg,
        Some(Color::Rgb(255, 255, 0))
    );
    assert_eq!(syntax.base.bg, Some(Color::Rgb(16, 16, 16)));
    assert_eq!(syntax.base.fg, Some(Color::Rgb(255, 255, 255)));
    // En 256 colores, el color suelto también se degrada.
    let config = Config::parse(
        "[colores.sintaxis]\ncomentario = \"#00ff00\"\n[editor]\nsintaxis_colores = \"256\"\n",
        true,
        "c",
    );
    assert_eq!(
        config.theme.syntax.style(Class::Comment).fg,
        Some(Color::Indexed(46))
    );
    // Apagada.
    let config = Config::parse("[editor]\nsintaxis = false\n", true, "c");
    assert!(!config.theme.syntax.on);
    // Errores, con aviso, y lo demás igual.
    let config = Config::parse(
        "[colores.sintaxis]\nbrillo = \"red\"\ncadena = \"rosa\"\n\
         [editor]\npaleta = \"neón\"\nsintaxis_colores = \"64\"\nsintaxis_negrita = 1\n",
        false,
        "c",
    );
    assert_eq!(config.warnings.len(), 5, "{:#?}", config.warnings);
    assert!(config.warnings[0].contains("«brillo» no existe (hay: palabra_clave"));
    assert_eq!(config.theme.syntax, SyntaxTheme::default());
    let config = Config::parse("[colores]\nsintaxis = 3\n", false, "c");
    assert_eq!(
        config.warnings,
        ["[colores] sintaxis: tendría que ser una sección [colores.sintaxis]"]
    );
    // NO_COLOR: sin colores de sintaxis.
    let mut config = Config::parse("", false, "c");
    config.resolve_syntax(false, Some("xterm-256color"), true);
    assert!(!config.theme.syntax.on);
    // Una terminal de 16 colores.
    config.resolve_syntax(false, Some("linux"), false);
    assert_eq!(
        config.theme.syntax.style(Class::Api).fg,
        Some(Color::LightCyan)
    );
}

// ---------------------------------------------------------------------
// Caché

fn full(lines: &[String]) -> Vec<Vec<Span>> {
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    syntax::spans(&refs)
}

fn strings(text: &str) -> Vec<String> {
    text.split('\n').map(String::from).collect()
}

#[test]
fn the_cache_reads_only_what_changed() {
    let mut lines = strings(
        "bpm(120)\nlocal x = [[\nlargo\n]]\ntrack(\"a\"):steps(\"1 . . .\")\n-- fin\nprint(x)",
    );
    let mut cache = Cache::default();
    assert_eq!(cache.update(&lines, 0..100), 7);
    // Sin cambios: nada.
    assert_eq!(cache.update(&lines, 0..100), 0);
    // Una línea que no cambia el estado: solo ella.
    lines[4] = "track(\"b\"):steps(\"x . x .\")".into();
    assert_eq!(cache.update(&lines, 0..100), 1);
    // Abrir un comentario de bloque: desde ahí hasta que el estado vuelve
    // a ser el de antes (el `]]` de la cadena larga lo cierra).
    lines[0] = "bpm(120) --[[".into();
    assert_eq!(cache.update(&lines, 0..100), 4);
    for (row, spans) in full(&lines).iter().enumerate() {
        assert_eq!(cache.spans(row).unwrap(), spans.as_slice(), "{row}");
    }
    // Insertar una línea: solo esa (las demás se reconocen).
    lines[0] = "bpm(120)".into();
    cache.update(&lines, 0..100);
    lines.insert(2, "  más".into());
    assert_eq!(cache.update(&lines, 0..100), 1);
    // Solo lo que se pide: arriba, el estado; abajo, nada.
    let big: Vec<String> = (0..5000)
        .map(|i| format!("local v{i} = {i} -- {i}"))
        .collect();
    let mut cache = Cache::default();
    assert_eq!(cache.update(&big, 0..40), 40);
    assert!(cache.spans(39).is_some() && cache.spans(40).is_none());
    assert_eq!(cache.update(&big, 4960..5000), 5000 - 40);
    assert!(cache.spans(100).is_none() && cache.spans(4999).is_some());
}

/// Un generador sencillo para las ediciones al azar.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

const PIECES: &[&str] = &[
    "a",
    " ",
    "--",
    "[[",
    "]]",
    "[==[",
    "]==]",
    "\"",
    "\\",
    "'",
    "{",
    "}",
    "(",
    ")",
    "=",
    "x",
    ":steps(\"",
    "1 . 3",
    "local ",
    "end",
    "\n",
    "\n",
    "-- c",
    "track(",
    "漢",
    "\t",
];

#[test]
fn incremental_reading_equals_reading_everything_again() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let started = std::time::Instant::now();
    let mut rounds = 0;
    while rounds < 300 && started.elapsed() < std::time::Duration::from_secs(3) {
        let mut text: String = (0..rng.below(60))
            .map(|_| PIECES[rng.below(PIECES.len())])
            .collect();
        let mut cache = Cache::default();
        for _ in 0..20 {
            // Una edición: insertar, borrar o cambiar un trozo.
            let chars: Vec<char> = text.chars().collect();
            let at = rng.below(chars.len() + 1);
            let edited: String = match rng.below(3) {
                0 => {
                    let mut c = chars.clone();
                    for (k, ch) in PIECES[rng.below(PIECES.len())].chars().enumerate() {
                        c.insert(at + k, ch);
                    }
                    c.into_iter().collect()
                }
                1 if !chars.is_empty() => {
                    let to = (at + rng.below(6)).min(chars.len());
                    chars[..at.min(to)].iter().chain(&chars[to..]).collect()
                }
                _ => {
                    let to = (at + rng.below(4)).min(chars.len());
                    let piece = PIECES[rng.below(PIECES.len())];
                    chars[..at.min(to)]
                        .iter()
                        .copied()
                        .chain(piece.chars())
                        .chain(chars[to..].iter().copied())
                        .collect()
                }
            };
            text = edited;
            let lines = strings(&text);
            // Una ventana al azar (a veces todo).
            let top = rng.below(lines.len());
            let want = top..top + 1 + rng.below(lines.len() + 4);
            cache.update(&lines, want.clone());
            let expected = full(&lines);
            let rows = want.start..want.end.min(lines.len());
            for (row, spans) in expected.iter().enumerate().take(rows.end).skip(rows.start) {
                assert_eq!(
                    cache.spans(row).unwrap(),
                    spans.as_slice(),
                    "fila {row} de {text:?}"
                );
            }
        }
        rounds += 1;
    }
    assert!(rounds > 20);
}

#[test]
fn columns_follow_wide_characters_and_tabs() {
    // «漢» ocupa dos celdas; el tabulador llega al siguiente múltiplo de 4.
    assert_eq!(
        columns("a漢\tb", 4, 100),
        vec![(0, 1), (1, 2), (3, 1), (4, 1)]
    );
    // Un carácter de anchura cero no ocupa nada.
    assert_eq!(columns("a\u{200b}b", 4, 100), vec![(0, 1), (1, 0), (1, 1)]);
    let view = TextView {
        area: Rect::new(10, 5, 20, 3),
        top: 0,
        left: 0,
        numbers: 3,
        tab: 4,
    };
    let lines = strings("漢字 = 1");
    // El «=» (columna 3) está en la pantalla en la 3 + 5 = 8.
    assert_eq!(view.cells(&lines, 0, &(3..4)), Some(Rect::new(18, 5, 1, 1)));
    // Fuera de la vista, nada.
    assert_eq!(view.cells(&lines, 3, &(0..1)), None);
    // Desplazado de lado: lo que queda a la izquierda no se ve.
    let view = TextView { left: 6, ..view };
    assert_eq!(view.cells(&lines, 0, &(0..1)), None);
    assert_eq!(view.cells(&lines, 0, &(3..4)), Some(Rect::new(12, 5, 1, 1)));
}

/// Lo que cuesta el resaltado: poner la caché al día y pintar una vista de
/// 200×50 tras una pulsación, en reposo (nada cambia), en frío y con un
/// archivo grande. Solo con `--release`:
/// `cargo test --release -p tui medida_del_resaltado -- --ignored --nocapture`.
#[test]
#[ignore]
fn medida_del_resaltado() {
    use std::time::Instant;
    let song = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../scripts/consumo/larga.lua"
    ))
    .unwrap();
    let base: Vec<String> = song.lines().map(String::from).collect();
    let syntax = SyntaxTheme::build(&SyntaxConfig::default(), Depth::TrueColor);
    let view = |top: usize| TextView {
        area: Rect::new(0, 0, 200, 50),
        top,
        left: 0,
        numbers: 5,
        tab: 4,
    };
    let above = Above::default();
    // Mediana en µs de `runs` vueltas de `f`.
    let median = |runs: usize, f: &mut dyn FnMut()| {
        let mut times: Vec<f64> = (0..runs)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[runs / 2]
    };
    let mut buf = Buffer::empty(Rect::new(0, 0, 200, 50));
    let mut frame = |cache: &mut Cache, lines: &[String], top: usize| {
        let v = view(top);
        cache.update(lines, top..top + 50 + 16);
        paint(&mut buf, &v, lines, cache, &above, &syntax);
        std::hint::black_box(&buf);
    };
    let mut report = Vec::new();
    for (name, lines, top) in [
        ("canción de 120 líneas", base.clone(), 40usize),
        ("5000 líneas, arriba", repeat(&base, 5000), 0),
        ("5000 líneas, abajo", repeat(&base, 5000), 4950),
    ] {
        // En frío: la primera vez (con todo lo de arriba sin leer).
        let cold = median(9, &mut || {
            let mut cache = Cache::default();
            frame(&mut cache, &lines, top);
        });
        let mut cache = Cache::default();
        frame(&mut cache, &lines, top);
        // En reposo: nada cambia (lo que cuesta un cuadro mientras suena).
        let idle = median(201, &mut || frame(&mut cache, &lines, top));
        // Una pulsación: una letra más en una línea a la vista.
        let row = top + 20;
        let mut edited = lines.clone();
        let mut n = 0;
        let key = median(201, &mut || {
            n += 1;
            edited[row].push(if n % 2 == 0 { 'a' } else { ' ' });
            frame(&mut cache, &edited, top);
        });
        // Abrir un comentario de bloque arriba de la vista: todo lo que se
        // ve cambia de estado.
        let mut opened = lines.clone();
        let mut toggle = false;
        let block = median(51, &mut || {
            toggle = !toggle;
            opened[top] = if toggle {
                format!("{} --[[", lines[top])
            } else {
                lines[top].clone()
            };
            frame(&mut cache, &opened, top);
        });
        report.push(format!(
            "{name}: en frío {cold:.0} µs, en reposo {idle:.1} µs, pulsación {key:.1} µs, abrir un comentario de bloque {block:.0} µs"
        ));
    }
    // Por separado, en la canción: poner al día sin cambios y pintar.
    let mut cache = Cache::default();
    cache.update(&base, 40..106);
    let update = median(201, &mut || {
        std::hint::black_box(cache.update(&base, 40..106));
    });
    let mut buf2 = Buffer::empty(Rect::new(0, 0, 200, 50));
    let painted = median(201, &mut || {
        paint(&mut buf2, &view(40), &base, &cache, &above, &syntax);
    });
    report.push(format!(
        "canción, por separado: poner al día sin cambios {update:.1} µs, pintar 50 líneas {painted:.1} µs"
    ));
    // Una línea de 1 MB a la vista.
    let mut huge = base.clone();
    huge[10] = format!("local x = \"{}\"", "a ".repeat(500_000));
    let mut cache = Cache::default();
    let cold = median(5, &mut || {
        cache = Cache::default();
        frame(&mut cache, &huge, 0);
    });
    let key = median(51, &mut || {
        huge[12].push('x');
        frame(&mut cache, &huge, 0);
    });
    report.push(format!(
        "una línea de 1 MB: en frío {cold:.0} µs, pulsación en otra línea {key:.1} µs"
    ));
    println!("{}", report.join("\n"));
}

/// `base` repetido hasta `rows` líneas.
fn repeat(base: &[String], rows: usize) -> Vec<String> {
    base.iter().cycle().take(rows).cloned().collect()
}

#[test]
fn the_guide_lists_the_syntax_palettes() {
    const BEGIN: &str = "<!-- sintaxis:inicio (generado desde tui/src/syntax.rs) -->";
    const END: &str = "<!-- sintaxis:fin -->";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/GUIA.md");
    let guide = std::fs::read_to_string(path).unwrap();
    let begin = guide
        .find(BEGIN)
        .expect("faltan las marcas sintaxis:inicio/fin")
        + BEGIN.len();
    let end = guide[begin..].find(END).unwrap() + begin;
    let updated = format!(
        "{}\n\n{}\n{}",
        &guide[..begin],
        guide_table(),
        &guide[end..]
    );
    if std::env::var_os("ACTUALIZAR_GUIA").is_some() {
        std::fs::write(path, &updated).unwrap();
        return;
    }
    assert!(
        updated == guide,
        "docs/GUIA.md no coincide con tui/src/syntax.rs: \
         ACTUALIZAR_GUIA=1 cargo test -p tui the_guide_lists_the_syntax_palettes"
    );
}
