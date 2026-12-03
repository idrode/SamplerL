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
            // Las excepciones documentadas, con su mínimo.
            let min = Class::ALL
                .iter()
                .find(|c| c.key() == name)
                .and_then(|class| palette.exceptions.iter().find(|(c, _)| c == class))
                .map_or(palette.min_contrast, |(_, min)| *min);
            // En truecolor y en 256 colores (degradado).
            for c in [color(rgb), theme::downgrade(color(rgb))] {
                let ratio = theme::contrast(c, bg).unwrap();
                assert!(
                    ratio >= min,
                    "{}: {name} {c:?} tiene {ratio:.2}:1 (mínimo {min})",
                    palette.name,
                );
            }
        }
        // Una excepción lo es de verdad (en truecolor o en 256 no llega) y
        // nunca baja de 2:1.
        for (class, min) in palette.exceptions {
            let rgb = color(palette.colors[class.index()].rgb.unwrap());
            let ratio = theme::contrast(rgb, bg)
                .unwrap()
                .min(theme::contrast(theme::downgrade(rgb), bg).unwrap());
            assert!(
                ratio < palette.min_contrast,
                "{}: {class:?} {ratio:.2}",
                palette.name
            );
            assert!(*min >= 2.0, "{}: {class:?}", palette.name);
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
    // Una configuración antigua, sin nada de sintaxis ni de tema: arranca
    // con darkvoid, y el editor sigue a su paleta.
    let old = "[colores]\nacento = \"magenta\"\n[editor]\npareja = false\n";
    let config = Config::parse(old, false, "c");
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    assert_eq!(config.theme.accent, Color::Magenta);
    assert_eq!(
        config.theme.syntax,
        SyntaxTheme::build_with(
            &SyntaxConfig::default(),
            palette("darkvoid").unwrap(),
            Depth::Colors256
        )
    );
    // Con `sampler`, la de siempre.
    let config = Config::parse(&format!("[tema]\nnombre = \"sampler\"\n{old}"), false, "c");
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
    assert_eq!(
        config.theme.syntax,
        Config::parse("", false, "c").theme.syntax
    );
    let config = Config::parse("[colores]\nsintaxis = 3\n", false, "c");
    assert_eq!(
        config.warnings,
        ["[colores] sintaxis: tendría que ser una sección [colores.sintaxis]"]
    );
    // NO_COLOR: sin colores de sintaxis.
    let mut config = Config::parse("[tema]\nnombre = \"sampler\"\n", false, "c");
    config.resolve_syntax(false, Some("xterm-256color"), true);
    assert!(!config.theme.syntax.on);
    // Una terminal de 16 colores.
    config.resolve_syntax(false, Some("linux"), false);
    assert_eq!(
        config.theme.syntax.style(Class::Api).fg,
        Some(Color::LightCyan)
    );
}

/// Las clases de código que tienen que llegar a 4,5:1 si la paleta puede
/// (las excepciones de Latte, documentadas, aparte).
const CODE: [Class; 9] = [
    Class::Keyword,
    Class::String,
    Class::Number,
    Class::Api,
    Class::Function,
    Class::Param,
    Class::Note,
    Class::Invalid,
    Class::Comment,
];

/// La tabla de la especificación de Catppuccin, copiada aparte: los hex de
/// las paletas tienen que ser estos.
const CATPPUCCIN_TABLE: [(&str, u32, u32); 26] = [
    ("rosewater", 0xdc8a78, 0xf2d5cf),
    ("flamingo", 0xdd7878, 0xeebebe),
    ("pink", 0xea76cb, 0xf4b8e4),
    ("mauve", 0x8839ef, 0xca9ee6),
    ("red", 0xd20f39, 0xe78284),
    ("maroon", 0xe64553, 0xea999c),
    ("peach", 0xfe640b, 0xef9f76),
    ("yellow", 0xdf8e1d, 0xe5c890),
    ("green", 0x40a02b, 0xa6d189),
    ("teal", 0x179299, 0x81c8be),
    ("sky", 0x04a5e5, 0x99d1db),
    ("sapphire", 0x209fb5, 0x85c1dc),
    ("blue", 0x1e66f5, 0x8caaee),
    ("lavender", 0x7287fd, 0xbabbf1),
    ("text", 0x4c4f69, 0xc6d0f5),
    ("subtext1", 0x5c5f77, 0xb5bfe2),
    ("subtext0", 0x6c6f85, 0xa5adce),
    ("overlay2", 0x7c7f93, 0x949cbb),
    ("overlay1", 0x8c8fa1, 0x838ba7),
    ("overlay0", 0x9ca0b0, 0x737994),
    ("surface2", 0xacb0be, 0x626880),
    ("surface1", 0xbcc0cc, 0x51576d),
    ("surface0", 0xccd0da, 0x414559),
    ("base", 0xeff1f5, 0x303446),
    ("mantle", 0xe6e9ef, 0x292c3c),
    ("crust", 0xdce0e8, 0x232634),
];

fn catppuccin_palettes() -> [(&'static Palette, &'static catppuccin::Flavor); 2] {
    [
        (palette("catppuccin-latte").unwrap(), &catppuccin::LATTE),
        (palette("catppuccin-frappe").unwrap(), &catppuccin::FRAPPE),
    ]
}

fn hex(rgb: (u8, u8, u8)) -> u32 {
    (rgb.0 as u32) << 16 | (rgb.1 as u32) << 8 | rgb.2 as u32
}

#[test]
fn the_catppuccin_colors_are_the_official_ones() {
    let latte = catppuccin::LATTE.named();
    let frappe = catppuccin::FRAPPE.named();
    for (i, (name, l, f)) in CATPPUCCIN_TABLE.iter().enumerate() {
        assert_eq!(latte[i], (*name, *l));
        assert_eq!(frappe[i], (*name, *f));
    }
    // Cada color de las dos paletas (clases, fondo, texto y editor) es uno
    // oficial de su sabor: no hay hex inventados.
    for (p, flavor) in catppuccin_palettes() {
        assert_eq!(hex(p.background.unwrap()), flavor.base);
        assert_eq!(p.reference, p.background.unwrap());
        assert_eq!(hex(p.text.unwrap()), flavor.text);
        let e = p.editor.unwrap();
        let editor = [
            e.line_number,
            e.line_number_current,
            e.current_line,
            e.cursor,
            e.cursor_text,
            e.selection,
            e.search,
            e.search_text,
            e.error,
            e.warning,
            e.hint,
        ];
        for paint in p.colors.iter().chain(&editor) {
            if let Some(rgb) = paint.rgb {
                assert!(
                    flavor.name_of(hex(rgb)).is_some(),
                    "{}: {rgb:?} no es de Catppuccin",
                    p.name
                );
            }
        }
        // La asignación pedida.
        let name = |class: Class| flavor.name_of(hex(p.colors[class.index()].rgb.unwrap()));
        assert_eq!(name(Class::Keyword), Some("mauve"));
        assert_eq!(name(Class::Constant), Some("peach"));
        assert_eq!(name(Class::String), Some("green"));
        assert_eq!(name(Class::Number), Some("peach"));
        assert_eq!(name(Class::Operator), Some("sky"));
        assert_eq!(name(Class::Bracket), Some("overlay2"));
        assert_eq!(name(Class::Api), Some("blue"));
        assert_eq!(name(Class::Function), Some("text"));
        assert_eq!(name(Class::Param), Some("lavender"));
        assert_eq!(name(Class::Note), Some("yellow"));
        assert_eq!(name(Class::Rest), Some("overlay1"));
        assert_eq!(name(Class::Accent), Some("red"));
        assert_eq!(name(Class::Legato), Some("teal"));
        assert_eq!(name(Class::StepFx), Some("sapphire"));
        assert_eq!(name(Class::Invalid), Some("red"));
        assert_eq!(
            flavor.name_of(hex(e.cursor.rgb.unwrap())),
            Some("rosewater")
        );
        assert_eq!(
            flavor.name_of(hex(e.selection.rgb.unwrap())),
            Some("surface2")
        );
        assert_eq!(
            flavor.name_of(hex(e.current_line.rgb.unwrap())),
            Some("surface0")
        );
        // Todas las clases tienen color (menos las variables, el texto) y
        // equivalente de 16 colores.
        for (i, paint) in p.colors.iter().enumerate() {
            if Class::ALL[i] == Class::Variable {
                assert_eq!(paint.rgb, None);
            } else {
                assert!(
                    paint.rgb.is_some() && paint.ansi.is_some(),
                    "{:?}",
                    Class::ALL[i]
                );
            }
        }
    }
}

#[test]
fn catppuccin_comments_and_line_numbers_follow_the_contrast_rule() {
    for (p, flavor) in catppuccin_palettes() {
        let bg = color(p.reference);
        let ratio = |rgb: u32| theme::contrast(color(catppuccin::rgb(rgb)), bg).unwrap();
        let official: Vec<(&str, u32)> = flavor.named().to_vec();
        // Comentarios: `overlay2` si llega a 4,5:1; si no, el oficial más
        // cercano en luminancia que llegue, de los neutros (los de texto y
        // superposición: un comentario no va en un color de acento; y
        // alguno llega: `text`).
        let comment = hex(p.colors[Class::Comment.index()].rgb.unwrap());
        if ratio(flavor.overlay2) >= 4.5 {
            assert_eq!(comment, flavor.overlay2, "{}", p.name);
        } else {
            let target = theme::luminance(color(catppuccin::rgb(flavor.overlay2))).unwrap();
            let neutral = [
                "text", "subtext1", "subtext0", "overlay2", "overlay1", "overlay0",
            ];
            let nearest = official
                .iter()
                .filter(|(n, c)| neutral.contains(n) && ratio(*c) >= 4.5)
                .min_by(|a, b| {
                    let d = |c: u32| {
                        (theme::luminance(color(catppuccin::rgb(c))).unwrap() - target).abs()
                    };
                    d(a.1).total_cmp(&d(b.1))
                })
                .unwrap();
            assert_eq!(comment, nearest.1, "{}: {}", p.name, nearest.0);
        }
        assert!(ratio(comment) >= 4.5, "{}", p.name);
        // Números de línea: `overlay1` si llega a 3:1; si no, `overlay2`;
        // y nunca menos de 3:1.
        let numbers = hex(p.editor.unwrap().line_number.rgb.unwrap());
        let expected = if ratio(flavor.overlay1) >= 3.0 {
            flavor.overlay1
        } else {
            flavor.overlay2
        };
        assert_eq!(numbers, expected, "{}", p.name);
        assert!(ratio(numbers) >= 3.0, "{}", p.name);
    }
}

#[test]
fn catppuccin_code_classes_reach_4_5_or_are_documented() {
    for (p, _) in catppuccin_palettes() {
        let bg = color(p.reference);
        for class in CODE {
            let rgb = p.colors[class.index()].rgb.unwrap();
            let ratio = theme::contrast(color(rgb), bg).unwrap();
            let documented = p.exceptions.iter().any(|(c, _)| *c == class);
            assert!(
                ratio >= 4.5 || documented,
                "{}: {class:?} {ratio:.2}:1 sin documentar",
                p.name
            );
        }
    }
    // Frappé llega en todas las de código.
    let frappe = palette("catppuccin-frappe").unwrap();
    assert!(
        CODE.iter()
            .all(|c| !frappe.exceptions.iter().any(|(e, _)| e == c))
    );
}

/// Los contrastes medidos de cada clase de las dos paletas de Catppuccin
/// (para `docs/ESTADO.md` y el informe).
#[test]
#[ignore = "solo para ver las cifras: cargo test -p tui contraste_catppuccin -- --ignored --nocapture"]
fn contraste_catppuccin() {
    for (p, flavor) in catppuccin_palettes() {
        let bg = color(p.reference);
        println!("{}", p.name);
        for (i, class) in Class::ALL.iter().enumerate() {
            let Some(rgb) = p.colors[i].rgb else { continue };
            let c = color(rgb);
            println!(
                "  {:14} {:10} {:5.2}  (256: {:5.2})",
                class.key(),
                flavor.name_of(hex(rgb)).unwrap_or("?"),
                theme::contrast(c, bg).unwrap(),
                theme::contrast(theme::downgrade(c), bg).unwrap()
            );
        }
        let e = p.editor.unwrap();
        for (name, paint) in [
            ("numeros", e.line_number),
            (
                "texto",
                Paint {
                    rgb: p.text,
                    ansi: None,
                },
            ),
        ] {
            let c = color(paint.rgb.unwrap());
            println!(
                "  {name:14} {:10} {:5.2}",
                flavor.name_of(hex(paint.rgb.unwrap())).unwrap_or("?"),
                theme::contrast(c, bg).unwrap()
            );
        }
    }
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

#[test]
fn the_background_setting_and_the_latte_warning() {
    use crate::config::Config;
    // Las dos paletas nuevas, por nombre, con su fondo por defecto.
    for (name, base) in [
        ("catppuccin-latte", catppuccin::LATTE.base),
        ("catppuccin-frappe", catppuccin::FRAPPE.base),
    ] {
        let c = Config::parse(
            &format!("[editor]\npaleta = \"{name}\"\nsintaxis_colores = \"truecolor\"\n"),
            true,
            "c",
        );
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        let (r, g, b) = catppuccin::rgb(base);
        assert_eq!(c.theme.syntax.base.bg, Some(Color::Rgb(r, g, b)));
        assert!(c.theme.syntax.ui.is_some());
    }
    // `fondo = "terminal"`: sin el fondo; con Latte, además, un aviso.
    let c = Config::parse(
        "[editor]\npaleta = \"catppuccin-latte\"\nfondo = \"terminal\"\n",
        true,
        "c",
    );
    assert_eq!(c.theme.syntax.base.bg, None);
    assert_eq!(c.warnings.len(), 1, "{:?}", c.warnings);
    assert!(
        c.warnings[0].contains("catppuccin-latte"),
        "{:?}",
        c.warnings
    );
    let c = Config::parse(
        "[editor]\npaleta = \"catppuccin-frappe\"\nfondo = \"terminal\"\n",
        true,
        "c",
    );
    assert!(c.warnings.is_empty() && c.theme.syntax.base.bg.is_none());
    // Un valor que no existe avisa y deja el de por defecto.
    let c = Config::parse("[editor]\nfondo = \"negro\"\n", true, "c");
    assert_eq!(c.syntax.fill, Fill::Palette);
    assert_eq!(c.warnings.len(), 1);
    // Las demás paletas, como siempre.
    let c = Config::parse("[editor]\npaleta = \"oscura\"\n", true, "c");
    assert!(c.theme.syntax.ui.is_none() && c.theme.syntax.base == Style::new());
}
