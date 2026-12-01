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
