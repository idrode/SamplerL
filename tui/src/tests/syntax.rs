//! El resaltado de sintaxis en el editor dibujado: los colores de cada
//! clase, la paleta, las capas de encima y la degradación.

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use script::syntax::Class;

use super::*;
use crate::syntax::{Depth, SyntaxConfig, SyntaxTheme};
use crate::theme;

/// Pone en el hilo un tema con la sintaxis resuelta con `config` y `depth`.
fn with_syntax(config: &SyntaxConfig, depth: Depth) -> SyntaxTheme {
    let syntax = SyntaxTheme::build(config, depth);
    theme::set(crate::theme::Theme {
        syntax,
        ..crate::theme::Theme::default()
    });
    syntax
}

/// La celda del carácter `nth` de `needle` en la pantalla.
fn cell<'a>(buffer: &'a Buffer, needle: &str, nth: u16) -> &'a ratatui::buffer::Cell {
    let (x, y) = find(buffer, needle).unwrap_or_else(|| panic!("no está «{needle}»"));
    &buffer[(x + nth, y)]
}

#[test]
fn the_editor_paints_each_class_with_the_palette() {
    let syntax = with_syntax(&SyntaxConfig::default(), Depth::Colors256);
    let song = "bpm(120) -- tempo\nlocal amen = sample(\"break.wav\"):slice(2)\ntrack(\"d\", amen):fx(\"filter\", { cutoff = 800 })\n";
    let (_, mut app, _engine) = open("syntax_paint", Some(song));
    app.editor.move_cursor(ratatui_textarea::CursorMove::Bottom);
    let buffer = draw(&mut app, 120, 40);
    let fg = |needle: &str, nth: u16| cell(&buffer, needle, nth).fg;
    let color = |class: Class| syntax.style(class).fg.unwrap();
    assert_eq!(fg("bpm(120)", 0), color(Class::Api));
    assert_eq!(fg("bpm(120)", 3), color(Class::Bracket));
    assert_eq!(fg("bpm(120)", 4), color(Class::Number));
    assert_eq!(fg("-- tempo", 0), color(Class::Comment));
    assert!(
        cell(&buffer, "-- tempo", 3)
            .modifier
            .contains(Modifier::ITALIC)
    );
    assert_eq!(fg("local amen", 0), color(Class::Keyword));
    assert!(
        cell(&buffer, "local amen", 0)
            .modifier
            .contains(Modifier::BOLD)
    );
    assert_eq!(fg("local amen", 6), color(Class::Definition));
    assert_eq!(fg("\"break.wav\"", 1), color(Class::String));
    assert_eq!(fg(":slice", 1), color(Class::Api));
    assert_eq!(fg(":slice", 0), color(Class::Separator));
    assert_eq!(fg("cutoff", 0), color(Class::Param));
    assert_eq!(fg("= 800", 0), color(Class::Operator));
    // Una variable, sin color.
    assert_eq!(fg("amen):fx", 0), Color::Reset);
    theme::set(crate::theme::Theme::default());
}

#[test]
fn notation_inside_strings_is_painted_as_the_reader_says() {
    let syntax = with_syntax(&SyntaxConfig::default(), Depth::TrueColor);
    let song = "bpm(120)\nlocal amen = sample(\"break.wav\"):slice(2)\ntrack(\"d\", amen):steps(\"1 . 2! 0  1{lp=800} . 2 .  1 . 2 .  1 . 2 .\")\n";
    let (_, mut app, _engine) = open("syntax_notation", Some(song));
    app.editor.move_cursor(ratatui_textarea::CursorMove::Top);
    let buffer = draw(&mut app, 120, 40);
    let color = |class: Class| syntax.style(class).fg.unwrap();
    let (x, y) = find(&buffer, "\"1 . 2! 0").unwrap();
    let fg = |dx: u16| buffer[(x + dx, y)].fg;
    assert_eq!(fg(0), color(Class::String));
    assert_eq!(fg(1), color(Class::Slice));
    assert_eq!(fg(3), color(Class::Rest));
    assert_eq!(fg(5), color(Class::Slice));
    assert_eq!(fg(6), color(Class::Accent));
    // El corte 0 no existe: no es de notación, y el diagnóstico en vivo
    // lo subraya con su color, encima del de sintaxis.
    assert_ne!(fg(8), color(Class::Slice));
    assert!(buffer[(x + 8, y)].modifier.contains(Modifier::UNDERLINED));
    let (x, y) = find(&buffer, "{lp=800}").unwrap();
    assert_eq!(buffer[(x, y)].fg, color(Class::StepFx));
    assert_eq!(buffer[(x + 4, y)].fg, color(Class::Number));
    // La de `sample(...)` no es notación.
    let (x, y) = find(&buffer, "\"break.wav\"").unwrap();
    assert_eq!(buffer[(x + 1, y)].fg, color(Class::String));
    theme::set(crate::theme::Theme::default());
}

#[test]
fn layers_above_the_syntax_color_win() {
    let syntax = with_syntax(&SyntaxConfig::default(), Depth::TrueColor);
    let color = |class: Class| syntax.style(class).fg.unwrap();
    let (_, mut app, mut engine) = open("syntax_layers", Some(SONG));
    // Lo que suena: el «1» de drums y la «x» de kick en el paso 0.
    offline::render(&mut engine, 100, 2);
    app.tick();
    // La selección cubre `bpm(120)` y el principio de la línea de drums.
    app.editor.move_cursor(ratatui_textarea::CursorMove::Top);
    app.editor.start_selection();
    app.editor
        .move_cursor(ratatui_textarea::CursorMove::Jump(2, 30));
    let buffer = draw(&mut app, 120, 40);
    let selection_bg = app.editor.selection_style().bg.unwrap();
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    // El fondo de la selección; el color del texto, si se lee sobre él
    // (el amarillo del número, sí; el celeste de la API, no).
    assert_eq!(buffer[(x, y)].bg, selection_bg);
    assert_eq!(buffer[(x + 4, y)].fg, color(Class::Number));
    assert_ne!(buffer[(x, y)].fg, color(Class::Api));
    // El «1» de drums suena, pero está seleccionado: manda la selección.
    let (dx, dy) = find(&buffer, "steps(\"1").unwrap();
    let one = (dx + 7, dy);
    assert_eq!(buffer[one].bg, selection_bg);
    // La «x» de kick suena y no está seleccionada: su color de pista, con
    // el texto en negro (la pista seleccionada es la primera; esta, apagada
    // y con el color de sintaxis).
    let (kx, ky) = find(&buffer, "steps(\"x").unwrap();
    let x_cell = &buffer[(kx + 7, ky)];
    assert_eq!(x_cell.bg, theme::get().highlight_dim[1]);
    assert_eq!(x_cell.fg, color(Class::Slice));
    // El cursor, invertido y sin color de sintaxis.
    let cursor = app.editor.cursor();
    assert_eq!(cursor, (2, 30));

    // La búsqueda: negro sobre su fondo, sin color de sintaxis.
    app.editor.cancel_selection();
    app.editor.set_search_pattern("amen").unwrap();
    let buffer = draw(&mut app, 120, 40);
    let (x, y) = find(&buffer, "local amen").unwrap();
    assert_eq!(buffer[(x + 6, y)].fg, Color::Black);
    assert_eq!(buffer[(x + 6, y)].bg, crate::ui::warning_color());
    // Lo de al lado, con el suyo.
    assert_eq!(buffer[(x, y)].fg, color(Class::Keyword));
    theme::set(crate::theme::Theme::default());
}

#[test]
fn vim_search_shows_over_the_syntax_colors() {
    with_syntax(&SyntaxConfig::default(), Depth::Colors256);
    let (_, mut app, _engine) = open("syntax_vim", Some(SONG));
    app.set_config(&{
        let mut c = crate::config::Config::parse("[editor]\nmodo = \"vim\"\n", false, "c.toml");
        c.theme = theme::get();
        c
    });
    for c in "/slice\n".chars() {
        let input = if c == '\n' {
            Input {
                key: Key::Enter,
                ..Input::default()
            }
        } else {
            key(c)
        };
        app.handle(input);
    }
    let buffer = draw(&mut app, 120, 40);
    let (x, y) = find(&buffer, "slice(2)").unwrap();
    // El primero es el cursor (invertido); los demás, de la búsqueda.
    assert!(buffer[(x, y)].modifier.contains(Modifier::REVERSED));
    assert_eq!(buffer[(x + 1, y)].fg, Color::Black);
    assert_eq!(buffer[(x + 1, y)].bg, crate::ui::warning_color());
    // El resto del texto, con sus colores.
    let (bx, by) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(buffer[(bx, by)].fg, Color::Indexed(81));
    theme::set(crate::theme::Theme::default());
}

#[test]
fn every_color_depth_and_ascii() {
    let song = "bpm(120) -- tempo\nbpm(121)\n";
    for (depth, api, comment) in [
        (
            Depth::TrueColor,
            Color::Rgb(0x5f, 0xd7, 0xff),
            Color::Rgb(0x8a, 0x8a, 0x8a),
        ),
        (Depth::Colors256, Color::Indexed(81), Color::Indexed(245)),
        (Depth::Colors16, Color::LightCyan, Color::DarkGray),
    ] {
        with_syntax(&SyntaxConfig::default(), depth);
        let (_, mut app, _engine) = open("syntax_depth", Some(song));
        app.editor.move_cursor(ratatui_textarea::CursorMove::Bottom);
        let buffer = draw(&mut app, 120, 40);
        let (x, y) = find(&buffer, "bpm(120)").unwrap();
        assert_eq!(buffer[(x, y)].fg, api, "{depth:?}");
        assert_eq!(buffer[(x + 9, y)].fg, comment, "{depth:?}");
        // En 16 colores, la API en negrita (se distingue de las demás
        // funciones aunque el color se parezca).
        assert_eq!(
            buffer[(x, y)].modifier.contains(Modifier::BOLD),
            depth == Depth::Colors16
        );
    }
    // En ASCII: sin colores de sintaxis, y lo demás igual.
    with_syntax(&SyntaxConfig::default(), Depth::Colors256);
    theme::set_ascii(true);
    let (_, mut app, _engine) = open("syntax_ascii", Some(song));
    app.editor.move_cursor(ratatui_textarea::CursorMove::Bottom);
    let buffer = draw(&mut app, 120, 40);
    theme::set_ascii(false);
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(buffer[(x, y)].fg, Color::Reset);
    assert_eq!(buffer[(x + 4, y)].fg, Color::Reset);
    // La paleta clara pinta su fondo en el editor.
    let light = SyntaxConfig {
        palette: crate::syntax::palette("clara").unwrap(),
        ..SyntaxConfig::default()
    };
    with_syntax(&light, Depth::TrueColor);
    let (_, mut app, _engine) = open("syntax_light", Some(song));
    let buffer = draw(&mut app, 120, 40);
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(buffer[(x + 12, y)].bg, Color::Rgb(0xfa, 0xfa, 0xfa));
    assert_eq!(buffer[(x + 12, y)].fg, Color::Rgb(0x6c, 0x6c, 0x6c));
    theme::set(crate::theme::Theme::default());
}

#[test]
fn a_panic_while_painting_turns_the_syntax_off_and_nothing_else() {
    with_syntax(&SyntaxConfig::default(), Depth::Colors256);
    let (_, mut app, _engine) = open("syntax_panic", Some(SONG));
    app.syntax.broken = Some("prueba".into());
    let buffer = draw(&mut app, 120, 40);
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(buffer[(x, y)].fg, Color::Reset);
    theme::set(crate::theme::Theme::default());
}

#[test]
fn wide_characters_and_tabs_keep_the_colors_in_place() {
    with_syntax(&SyntaxConfig::default(), Depth::Colors256);
    let song = "local s = \"漢字🎵\" -- ok\n\tbpm(120)\n";
    let (_, mut app, _engine) = open("syntax_wide", Some(song));
    app.editor.move_cursor(ratatui_textarea::CursorMove::Bottom);
    let buffer = draw(&mut app, 120, 40);
    let syntax = theme::get().syntax;
    let (x, y) = find(&buffer, "-- ok").unwrap();
    assert_eq!(buffer[(x, y)].fg, syntax.style(Class::Comment).fg.unwrap());
    assert_eq!(
        buffer[(x + 4, y)].fg,
        syntax.style(Class::Comment).fg.unwrap()
    );
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(buffer[(x, y)].fg, Color::Indexed(81));
    assert_eq!(
        buffer[(x + 4, y)].fg,
        syntax.style(Class::Number).fg.unwrap()
    );
    theme::set(crate::theme::Theme::default());
}

/// Los colores de cada carácter de las líneas de `song` en una pantalla
/// (sin la celda del cursor).
fn line_colors(buffer: &Buffer, song: &str) -> Vec<Vec<(Color, Modifier)>> {
    song.lines()
        .filter(|l| !l.is_empty())
        .map(|line| {
            let (x, y) = find(buffer, line).unwrap_or_else(|| panic!("no está «{line}»"));
            (0..line.chars().count() as u16)
                .map(|dx| &buffer[(x + dx, y)])
                .filter(|c| !c.modifier.contains(Modifier::REVERSED))
                .map(|c| (c.fg, c.modifier))
                .collect()
        })
        .collect()
}

#[test]
fn the_editor_window_paints_the_same_as_the_main_one() {
    use super::split::{editor_window, main_window, pump_until, ui_editor};
    let song = "bpm(120) -- tempo\nlocal amen = sample(\"break.wav\"):slice(2)\ntrack(\"d\", amen):steps(\"1 . 2! .  1 . 2 .  1 . 2 .  1 . 2 .\"):fx(\"filter\", { cutoff = 800 })\n";
    with_syntax(&SyntaxConfig::default(), Depth::Colors256);
    // El editor en la principal.
    let (_, mut app, _engine) = open("syntax_same_main", Some(song));
    app.editor.move_cursor(ratatui_textarea::CursorMove::Bottom);
    let in_main = line_colors(&draw(&mut app, 140, 40), song);
    // El mismo texto en la ventana aparte (otro `App`, con su propio tema:
    // la principal no le manda colores).
    let path = fixture("syntax_same_window", Some(song));
    let (mut main, _engine) = main_window(&path, None);
    let (mut editor, _idle) = editor_window(&path);
    pump_until(&mut main, &mut editor, |_, e| e.text_for_test() == song);
    editor
        .editor
        .move_cursor(ratatui_textarea::CursorMove::Bottom);
    let in_window = line_colors(&ui_editor(&mut editor, 140, 30), song);
    assert_eq!(in_main, in_window);
    // Y hay color de verdad.
    assert!(in_window[0].iter().any(|(c, _)| *c == Color::Indexed(81)));
    theme::set(crate::theme::Theme::default());
}

// --- Catppuccin: fondo, capas y profundidades ---

const CTP_SONG: &str = "-- un comentario\nbpm(120)\nlocal amen = sample(\"break.wav\"):slice(2)\ntrack(\"d\", amen):steps(\"1 . 2 .  1 . 2 .  1 . 2 .  1 . 2 .\"):gain(0.8)\n\n\n";

fn ctp(name: &str) -> SyntaxConfig {
    SyntaxConfig {
        palette: crate::syntax::palette(name).unwrap(),
        ..SyntaxConfig::default()
    }
}

/// El interior del panel del editor: del borde izquierdo al derecho de
/// la fila de `needle` y hasta el borde de abajo.
fn editor_inner(buffer: &Buffer, needle: &str) -> ratatui::layout::Rect {
    let (x, y) = find(buffer, needle).unwrap();
    let left = (0..x)
        .rev()
        .find(|&x| buffer[(x, y)].symbol() == "│")
        .unwrap()
        + 1;
    let right = (x..buffer.area.width)
        .find(|&x| buffer[(x, y)].symbol() == "│")
        .unwrap();
    // (Por la derecha: a la izquierda del borde de arriba va el título.)
    let top = (0..y)
        .rev()
        .find(|&y| buffer[(right - 1, y)].symbol() == "─")
        .unwrap()
        + 1;
    let bottom = (y..buffer.area.height)
        .find(|&y| buffer[(left, y)].symbol() == "─")
        .unwrap();
    ratatui::layout::Rect::new(left, top, right - left, bottom - top)
}

#[test]
fn catppuccin_paints_its_background_everywhere_in_the_editor() {
    use crate::syntax::catppuccin;
    for (name, flavor) in [
        ("catppuccin-latte", catppuccin::LATTE),
        ("catppuccin-frappe", catppuccin::FRAPPE),
    ] {
        let rgb = |c: u32| {
            let (r, g, b) = catppuccin::rgb(c);
            Color::Rgb(r, g, b)
        };
        with_syntax(&ctp(name), Depth::TrueColor);
        let (_, mut app, _engine) = open("syntax_ctp_bg", Some(CTP_SONG));
        // El cursor en la primera línea (la del comentario).
        app.editor.move_cursor(ratatui_textarea::CursorMove::Top);
        let buffer = draw(&mut app, 120, 40);
        let inner = editor_inner(&buffer, "bpm(120)");
        let (_, cursor_y) = find(&buffer, "-- un comentario").unwrap();
        // Sin agujeros: cada celda del interior, también el margen de los
        // números y las líneas vacías, tiene el fondo de la paleta (la
        // línea del cursor, `surface0`; el cursor, invertido).
        for y in inner.y..inner.bottom() {
            for x in inner.x..inner.right() {
                let cell = &buffer[(x, y)];
                if cell.modifier.contains(Modifier::REVERSED) {
                    assert_eq!(cell.fg, rgb(flavor.rosewater), "{name}: cursor");
                    continue;
                }
                let want = if y == cursor_y {
                    flavor.surface0
                } else {
                    flavor.base
                };
                assert_eq!(cell.bg, rgb(want), "{name}: ({x}, {y})\n{}", text(&buffer));
            }
        }
        // Clases con sus colores oficiales.
        let (x, y) = find(&buffer, "bpm(120)").unwrap();
        assert_eq!(buffer[(x, y)].fg, rgb(flavor.blue), "{name}: API");
        assert_eq!(buffer[(x + 4, y)].fg, rgb(flavor.peach), "{name}: número");
        let local = cell(&buffer, "local amen", 0);
        assert_eq!(local.fg, rgb(flavor.mauve), "{name}: palabra clave");
        assert!(local.modifier.contains(Modifier::BOLD));
        let comment = cell(&buffer, "-- un comentario", 3);
        assert!(comment.modifier.contains(Modifier::ITALIC));
        // Números de línea en su color (la de la línea 2, no la actual).
        let (_, y2) = find(&buffer, "bpm(120)").unwrap();
        let numbers: Vec<Color> = (inner.x..x)
            .filter(|&nx| buffer[(nx, y2)].symbol().trim() != "")
            .map(|nx| buffer[(nx, y2)].fg)
            .collect();
        assert!(!numbers.is_empty(), "{name}");
        let want = if name.ends_with("latte") {
            flavor.overlay2
        } else {
            flavor.overlay1
        };
        assert!(
            numbers.iter().all(|c| *c == rgb(want)),
            "{name}: {numbers:?}"
        );
    }
    theme::set(crate::theme::Theme::default());
}

#[test]
fn catppuccin_in_every_depth_and_ascii() {
    for name in ["catppuccin-latte", "catppuccin-frappe"] {
        for depth in [Depth::TrueColor, Depth::Colors256, Depth::Colors16] {
            let syntax = with_syntax(&ctp(name), depth);
            let (_, mut app, _engine) = open("syntax_ctp_depth", Some(CTP_SONG));
            app.editor.move_cursor(ratatui_textarea::CursorMove::Top);
            let buffer = draw(&mut app, 120, 40);
            let inner = editor_inner(&buffer, "bpm(120)");
            let bg = syntax.base.bg.unwrap();
            // El tipo de color de cada profundidad.
            match depth {
                Depth::TrueColor => assert!(matches!(bg, Color::Rgb(..))),
                Depth::Colors256 => assert!(matches!(bg, Color::Indexed(_))),
                Depth::Colors16 => {
                    assert!(!matches!(bg, Color::Rgb(..) | Color::Indexed(_)))
                }
            }
            // Tras el final de una línea y en una vacía de abajo (no la del
            // cursor), con el fondo de la paleta.
            let (x, y) = find(&buffer, "bpm(120)").unwrap();
            assert_eq!(buffer[(inner.right() - 1, y)].bg, bg, "{name} {depth:?}");
            assert_eq!(
                buffer[(inner.right() - 1, inner.bottom() - 1)].bg,
                bg,
                "{name} {depth:?}"
            );
            assert_eq!(buffer[(x, y)].fg, syntax.style(Class::Api).fg.unwrap());
        }
        // ASCII: ni colores de sintaxis ni fondo.
        with_syntax(&ctp(name), Depth::TrueColor);
        theme::set_ascii(true);
        let (_, mut app, _engine) = open("syntax_ctp_ascii", Some(CTP_SONG));
        let buffer = draw(&mut app, 120, 40);
        theme::set_ascii(false);
        let (x, y) = find(&buffer, "bpm(120)").unwrap();
        assert_eq!(buffer[(x, y)].fg, Color::Reset);
        assert_eq!(buffer[(x + 12, y)].bg, Color::Reset);
    }
    theme::set(crate::theme::Theme::default());
}

#[test]
fn catppuccin_live_highlight_stands_apart_from_the_selection() {
    use crate::highlight::Highlight;
    for name in ["catppuccin-latte", "catppuccin-frappe"] {
        let syntax = with_syntax(&ctp(name), Depth::TrueColor);
        let ui = syntax.ui.unwrap();
        let selection = ui.selection.bg.unwrap();
        let base = syntax.base.bg.unwrap();
        for selected in [true, false] {
            for color in 0..crate::theme::HIGHLIGHT_COLORS {
                let style = ui::highlight_style(&Highlight {
                    row: 0,
                    cols: 0..1,
                    color,
                    selected,
                });
                let bg = style.bg.unwrap();
                assert_ne!(bg, selection, "{name} {color} {selected}");
                assert_ne!(bg, base, "{name} {color} {selected}");
                // Se distingue a la vista del fondo y de la selección.
                let apart = |a: Color, b: Color| {
                    crate::theme::contrast(a, b).unwrap() >= 1.1 || {
                        let (a, b) = (crate::theme::rgb(a).unwrap(), crate::theme::rgb(b).unwrap());
                        (a.0 as i32 - b.0 as i32).abs()
                            + (a.1 as i32 - b.1 as i32).abs()
                            + (a.2 as i32 - b.2 as i32).abs()
                            >= 60
                    }
                };
                assert!(apart(bg, selection), "{name} {color} {selected}");
                assert!(apart(bg, base), "{name} {color} {selected}");
            }
        }
        // Sobre Latte, el fondo apagado es claro (mezclado con `base`), no
        // una mancha oscura.
        if name.ends_with("latte") {
            let dim = ui::highlight_style(&Highlight {
                row: 0,
                cols: 0..1,
                color: 0,
                selected: false,
            })
            .bg
            .unwrap();
            assert!(crate::theme::luminance(dim).unwrap() > 0.3, "{dim:?}");
        }
    }
    // Con la oscura, el apagado de siempre.
    with_syntax(&SyntaxConfig::default(), Depth::Colors256);
    let style = ui::highlight_style(&Highlight {
        row: 0,
        cols: 0..1,
        color: 0,
        selected: false,
    });
    assert_eq!(
        style.bg,
        Some(crate::theme::Theme::default().highlight_dim[0])
    );
    theme::set(crate::theme::Theme::default());
}

#[test]
fn catppuccin_selection_and_search_use_the_palette() {
    use crate::syntax::catppuccin;
    let flavor = catppuccin::FRAPPE;
    let rgb = |c: u32| {
        let (r, g, b) = catppuccin::rgb(c);
        Color::Rgb(r, g, b)
    };
    with_syntax(&ctp("catppuccin-frappe"), Depth::TrueColor);
    let (_, mut app, _engine) = open("syntax_ctp_select", Some(CTP_SONG));
    app.editor
        .move_cursor(ratatui_textarea::CursorMove::Jump(1, 0));
    app.editor.start_selection();
    app.editor
        .move_cursor(ratatui_textarea::CursorMove::Jump(1, 3));
    let buffer = draw(&mut app, 120, 40);
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(buffer[(x, y)].bg, rgb(flavor.surface2));
    // La API (blue) no llega a 3:1 sobre `surface2`: el texto vuelve al de
    // la paleta (la regla de siempre de la selección).
    assert_eq!(buffer[(x, y)].fg, rgb(flavor.text));
    app.editor.cancel_selection();
    app.editor.set_search_pattern("amen").unwrap();
    let buffer = draw(&mut app, 120, 40);
    let found = cell(&buffer, "amen =", 0);
    assert_eq!(found.bg, rgb(flavor.yellow));
    assert_eq!(found.fg, rgb(flavor.crust));
    theme::set(crate::theme::Theme::default());
}

#[test]
fn the_editor_palette_changes_live_without_restarting() {
    use crate::config::Config;
    use crate::palette::Action;
    let (_, mut app, _engine) = open("syntax_live_palette", Some(CTP_SONG));
    // Como al arrancar: la configuración en el tema y en la app.
    let config = Config::parse(
        "[tema]\nnombre = \"sampler\"\n[editor]\npaleta = \"contraste\"\nsintaxis_colores = \"truecolor\"\n",
        true,
        "c",
    );
    theme::install(config.look.clone());
    app.set_config(&config);
    let api = |app: &mut App| {
        let buffer = draw(app, 120, 40);
        let (x, y) = find(&buffer, "bpm(120)").unwrap();
        (buffer[(x, y)].fg, buffer[(x + 12, y)].bg)
    };
    assert_eq!(
        api(&mut app),
        (Color::Rgb(0x5f, 0xff, 0xff), Color::Rgb(0, 0, 0))
    );
    // contraste → catppuccin-latte → catppuccin-frappe → darkvoid → la del
    // tema (`sampler`: oscura).
    let _ = app.run_action(Action::EditorPalette);
    assert!(app.view().message.contains("catppuccin-latte"));
    assert_eq!(
        api(&mut app),
        (Color::Rgb(0x1e, 0x66, 0xf5), Color::Rgb(0xef, 0xf1, 0xf5))
    );
    let _ = app.run_action(Action::EditorPalette);
    assert_eq!(
        api(&mut app),
        (Color::Rgb(0x8c, 0xaa, 0xee), Color::Rgb(0x30, 0x34, 0x46))
    );
    let _ = app.run_action(Action::EditorPalette);
    assert!(app.view().message.contains("darkvoid"));
    let _ = app.run_action(Action::EditorPalette);
    assert!(app.view().message.contains("la del tema (sampler)"));
    assert_eq!(api(&mut app), (Color::Rgb(0x5f, 0xd7, 0xff), Color::Reset));
    // Los colores del editor vuelven a los de siempre (selección azul).
    assert_eq!(app.editor.selection_style().bg, Some(Color::LightBlue));
    // Con `fondo = "terminal"`, pasar a Latte avisa en la interfaz.
    let config = Config::parse(
        "[tema]\nnombre = \"sampler\"\n[editor]\npaleta = \"contraste\"\nfondo = \"terminal\"\nsintaxis_colores = \"truecolor\"\n",
        true,
        "c",
    );
    theme::install(config.look.clone());
    app.set_config(&config);
    let _ = app.run_action(Action::EditorPalette);
    let message = app.view().message;
    assert!(
        message.contains("catppuccin-latte") && message.contains('⚠'),
        "{message}"
    );
    assert_eq!(api(&mut app).1, Color::Reset);
    // Está en Ver › Editor.
    assert_eq!(
        crate::menu::submenu_of(Action::EditorPalette),
        Some("Editor")
    );
    theme::set(crate::theme::Theme::default());
}

#[test]
fn the_editor_window_paints_catppuccin_like_the_main_one() {
    use super::split::{editor_window, main_window, pump_until, ui_editor};
    use crate::palette::Action;
    for name in ["catppuccin-latte", "catppuccin-frappe"] {
        let syntax = with_syntax(&ctp(name), Depth::TrueColor);
        let colors = |buffer: &Buffer| -> Vec<Vec<(Color, Color, Modifier)>> {
            CTP_SONG
                .lines()
                .filter(|l| !l.is_empty())
                .map(|line| {
                    let (x, y) = find(buffer, line).unwrap();
                    (0..line.chars().count() as u16 + 4)
                        .map(|dx| &buffer[(x + dx, y)])
                        .filter(|c| !c.modifier.contains(Modifier::REVERSED))
                        .map(|c| (c.fg, c.bg, c.modifier))
                        .collect()
                })
                .collect()
        };
        let (_, mut app, _engine) = open("syntax_ctp_same_main", Some(CTP_SONG));
        app.editor.move_cursor(ratatui_textarea::CursorMove::Bottom);
        let in_main = colors(&draw(&mut app, 140, 40));
        let path = fixture("syntax_ctp_same_window", Some(CTP_SONG));
        let (mut main, _engine) = main_window(&path, None);
        let (mut editor, _idle) = editor_window(&path);
        pump_until(&mut main, &mut editor, |_, e| e.text_for_test() == CTP_SONG);
        editor
            .editor
            .move_cursor(ratatui_textarea::CursorMove::Bottom);
        let in_window = colors(&ui_editor(&mut editor, 140, 30));
        assert_eq!(in_main, in_window, "{name}");
        assert!(
            in_window[1]
                .iter()
                .any(|(_, bg, _)| Some(*bg) == syntax.base.bg),
            "{name}"
        );
        // La acción se hace en la propia ventana (no va a la principal).
        let _ = editor.run_action(Action::EditorPalette);
        assert!(
            editor.view().message.contains("paleta del editor"),
            "{}",
            editor.view().message
        );
    }
    theme::set(crate::theme::Theme::default());
}
