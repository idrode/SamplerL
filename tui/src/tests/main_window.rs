//! La ventana principal con el editor en la suya (fase L, parte 2): las
//! vistas ocupan toda la ventana. Con una sola ventana, nada cambia.

use ratatui::style::Color;

use script::masking::Cell;

use super::masking::{two, write_sines};
use super::split::{editor_window, main_window, pump};
use super::{
    SONG, draw, draw_widget, esc, f, find, fixture, open, text, tracker_view, type_query,
    waveform_view,
};
use crate::model::{ClashRow, ClashTableView};
use crate::ui;

#[test]
fn with_the_editor_outside_the_views_take_the_whole_window() {
    let path = fixture("main_window_layout", Some(SONG));
    let (mut main, _engine) = main_window(&path, None);
    let (mut editor, _idle) = editor_window(&path);
    pump(&mut main, &mut editor);
    let buffer = draw(&mut main, 120, 40);
    let screen = text(&buffer);
    // Arriba, los menús, y debajo el transporte y el enlace; ni rastro del
    // texto del script.
    let header = screen.lines().nth(1).unwrap();
    assert!(header.starts_with("■ parado   120.0 BPM"), "{screen}");
    assert!(
        header.contains("song.lua · ⇄ editor en su ventana"),
        "{screen}"
    );
    assert!(!screen.contains("bpm(120)"), "{screen}");
    // El sample, de lado a lado (a la derecha del explorador), bajo los
    // menús, la cabecera y la regla.
    let left = main.last_grid().unwrap().explorer.unwrap().right();
    assert_eq!(
        find(&buffer, "┌ sample · drums"),
        Some((left, 3)),
        "{screen}"
    );
    assert_eq!(buffer[(119, 3)].symbol(), "┐");

    // Con una sola ventana, el sample arriba y el editor abajo, a lo
    // ancho.
    let (_, mut single, _engine) = open("main_window_single", Some(SONG));
    let buffer = draw(&mut single, 120, 40);
    let screen = text(&buffer);
    let editor = find(&buffer, "┌ song.lua").expect(&screen);
    assert!(screen.contains("bpm(120)"), "{screen}");
    let at = find(&buffer, "┌ sample · drums").unwrap();
    let left = single.last_grid().unwrap().explorer.unwrap().right();
    assert_eq!(at, (left, 3));
    assert_eq!(editor.0, left);
    assert!(editor.1 > at.1, "{screen}");
}

#[test]
fn the_big_waveform_numbers_the_slices_on_their_own_row() {
    // En barras (`[interfaz] onda = "barras"`).
    crate::theme::set_wave(Some(crate::theme::WaveStyle::Bars));
    let mut view = waveform_view(Some(1));
    view.selected_slice = Some(0);
    // 80 de ancho útil y 10 de alto: números, 8 filas de onda y los ms.
    let buffer = draw_widget(ui::BigSamplePanel(&view), 82, 12);
    let screen = text(&buffer);
    assert!(
        screen.contains("sample · drums · break.wav · 0.12 s · 2 cortes"),
        "{screen}"
    );
    // Fila de números: el 1 al principio (elegido: negro sobre amarillo) y
    // el 2 en la mitad (sonando: negro sobre el acento).
    assert_eq!(buffer[(1, 1)].symbol(), "1");
    assert_eq!(buffer[(1, 1)].bg, Color::Yellow);
    assert_eq!(buffer[(41, 1)].symbol(), "2");
    assert_eq!(buffer[(41, 1)].bg, Color::Cyan);
    // La onda va debajo: en su primera fila no hay números, solo marcas.
    assert_eq!(buffer[(1, 2)].symbol(), "│", "{screen}");
    assert_eq!(buffer[(41, 2)].symbol(), "│", "{screen}");
    // Bloques de la onda en las 8 filas de en medio.
    let wave_rows = 2..10u16;
    assert!(
        (2..10u16)
            .flat_map(|x| wave_rows.clone().map(move |y| (x, y)))
            .any(|p| buffer[p].symbol() == "█"),
        "{screen}"
    );
    // Al pie, dónde empieza cada corte en ms.
    let times: String = (1..81u16).map(|x| buffer[(x, 10)].symbol()).collect();
    assert!(times.starts_with("0 "), "{times:?}");
    assert_eq!(&times[40..42], "62", "{times:?}");

    // Sin corte elegido ni sonando, los números van en amarillo sin fondo.
    let buffer = draw_widget(ui::BigSamplePanel(&waveform_view(None)), 82, 12);
    assert_eq!(buffer[(1, 1)].fg, Color::Yellow);
    assert_ne!(buffer[(1, 1)].bg, Color::Yellow);
    // Muy bajo, como el panel pequeño (números encima de la onda).
    let buffer = draw_widget(ui::BigSamplePanel(&waveform_view(None)), 82, 5);
    assert_eq!(buffer[(41, 1)].symbol(), "2");
    // En puntos (lo de por defecto), la misma fila de números y los ms.
    crate::theme::set_wave(None);
    let buffer = draw_widget(ui::BigSamplePanel(&view), 82, 12);
    let screen = text(&buffer);
    assert_eq!(buffer[(41, 1)].symbol(), "2");
    assert_eq!(buffer[(41, 1)].bg, Color::Cyan);
    assert!(screen.contains('⡇') || screen.contains('⣿'), "{screen}");
    assert!(!screen.contains('█'), "{screen}");
    let times: String = (1..81u16).map(|x| buffer[(x, 10)].symbol()).collect();
    assert!(times.starts_with("0 "), "{times:?}");
    assert_eq!(&times[40..42], "62", "{times:?}");
}

/// Una vista de tracker con `n` pistas de 16 pasos (golpe en el paso 0).
fn many_tracks(n: usize) -> crate::model::ViewModel {
    let mut view = tracker_view(Some(4), true);
    let template = view.tracks[0].clone();
    view.tracks = (0..n)
        .map(|i| crate::model::TrackView {
            name: format!("pista{}", i + 1),
            ..template.clone()
        })
        .collect();
    view.selected = Some(0);
    view
}

#[test]
fn the_full_tracker_fits_every_track_widening_or_narrowing_the_columns() {
    // Dos pistas en 100 de ancho: columnas de 16, el máximo.
    assert_eq!(ui::FullTrackerPanel::columns(2, 100), (16, 2));
    // Ocho en 70: se estrechan a 8 y caben todas.
    assert_eq!(ui::FullTrackerPanel::columns(8, 70), (8, 8));
    // Ocho en 40: 6 como mucho, caben 6.
    assert_eq!(ui::FullTrackerPanel::columns(8, 40), (6, 6));
    assert_eq!(ui::FullTrackerPanel::columns(0, 40).1, 0);

    let view = many_tracks(8);
    let buffer = draw_widget(ui::FullTrackerPanel(&view), 72, 20);
    let screen = text(&buffer);
    assert!(screen.contains("tracker · compás 3 "), "{screen}");
    // Las ocho cabeceras, cada una en su columna de 8 (tras los 3 del
    // número de paso).
    let header = screen.lines().nth(1).unwrap();
    for i in 0..8 {
        let at = 1 + 3 + i * 8;
        let name: String = header.chars().skip(at).take(6).collect();
        assert_eq!(name, format!("pista{}", i + 1), "{header}");
    }
    // El paso 0 con su golpe en todas, y la fila del paso 4 resaltada
    // entera (todas van por ahí).
    let row0 = row(&screen, "00 ");
    assert_eq!(row0.matches("01").count(), 8, "{row0}");
    let y = screen
        .lines()
        .position(|l| l[3..].starts_with("04 "))
        .unwrap() as u16;
    assert_eq!(buffer[(30, y)].bg, Color::Blue);
    assert_ne!(buffer[(30, y + 1)].bg, Color::Blue);

    // Sin sitio para todas, el título dice cuántas se ven.
    let buffer = draw_widget(ui::FullTrackerPanel(&many_tracks(8)), 42, 20);
    let screen = text(&buffer);
    assert!(screen.contains("compás 3 · 6 de 8 pistas"), "{screen}");
    // Seis columnas de 6 (los nombres, recortados).
    assert_eq!(
        screen.lines().nth(1).unwrap().matches("pista ").count(),
        6,
        "{screen}"
    );
}

/// La línea que empieza (tras el borde) por `prefix`.
fn row(screen: &str, prefix: &str) -> String {
    screen
        .lines()
        .find(|l| l.chars().skip(1).collect::<String>().starts_with(prefix))
        .unwrap()
        .to_string()
}

#[test]
fn the_main_window_shows_the_full_tracker() {
    let path = fixture("main_window_tracker", Some(SONG));
    let (mut main, _engine) = main_window(&path, None);
    let (mut editor, _idle) = editor_window(&path);
    pump(&mut main, &mut editor);
    let screen = text(&draw(&mut main, 120, 40));
    assert!(screen.contains("tracker · compás 0 · drums"), "{screen}");
    // En una sola ventana, el mismo tracker (todas las pistas que quepan).
    let (_, mut single, _engine) = open("main_window_tracker_single", Some(SONG));
    let screen = text(&draw(&mut single, 120, 40));
    assert!(screen.contains("tracker · compás 0 · drums"), "{screen}");
}

#[test]
fn vertical_meters_fill_from_the_bottom_in_eighths() {
    assert_eq!(ui::vertical_meter(0.0, 3), [' ', ' ', ' ']);
    assert_eq!(ui::vertical_meter(1.0, 2), ['█', '█']);
    // La mitad de 2 filas: la de abajo entera.
    assert_eq!(ui::vertical_meter(0.5, 2), [' ', '█']);
    // 3/16 de 2 filas = 3 octavos: un bloque de 3/8 abajo.
    assert_eq!(ui::vertical_meter(3.0 / 16.0, 2), [' ', '▃']);
    // Por encima de 1 (el master puede pasar), lleno.
    assert_eq!(ui::vertical_meter(1.7, 2), ['█', '█']);
}

/// Dos pistas y el master para el mezclador.
fn mixer_view() -> crate::model::ViewModel {
    let mut view = tracker_view(None, false);
    view.tracks[0].level = 0.5;
    view.tracks[0].gain = 0.9;
    view.tracks[0].sends = [0.3, 0.0];
    view.tracks[1].level = 1.0;
    view.tracks[1].gain = 1.0;
    view.tracks[1].mute = true;
    view.tracks[1].clipping = true;
    view.master = crate::model::MasterView {
        level: 0.25,
        limiting: true,
        clipping: false,
    };
    view
}

#[test]
fn the_mixer_has_a_strip_per_track_and_the_master() {
    let view = mixer_view();
    assert_eq!(ui::MixerPanel::width(2), 29);
    // 27 de ancho útil (3 tiras de 9) y 13 de alto: 8 filas de medidor.
    let buffer = draw_widget(ui::MixerPanel(&view), 29, 15);
    let screen = text(&buffer);
    let line = |y: usize| screen.lines().nth(y).unwrap().to_string();
    assert!(line(0).starts_with("┌ mezclador "), "{screen}");
    assert!(line(1).starts_with("│drums    kick     master"), "{screen}");
    // drums a la mitad (4 de 8 filas), kick lleno y en rojo (satura), el
    // master a un cuarto.
    let (top, bottom) = (2u16, 9u16);
    let filled = |x: u16| {
        (top..=bottom)
            .filter(|&y| buffer[(x, y)].symbol() == "█")
            .count()
    };
    assert_eq!(filled(1), 4, "{screen}");
    assert_eq!(filled(2), 4, "dos columnas de medidor");
    assert_eq!(filled(10), 8, "{screen}");
    assert_eq!(buffer[(10, bottom)].fg, Color::Red);
    assert_eq!(filled(19), 2, "{screen}");
    // Lo que no llega, una guía tenue.
    assert_eq!(buffer[(1, top)].symbol(), "·");
    // dB, volumen, mute/solo y envíos.
    assert!(line(10).starts_with("│-6.0     +0.0     -12.0"), "{screen}");
    assert!(line(11).starts_with("│vol 0.90 vol 1.00"), "{screen}");
    assert!(line(12).starts_with("│M S      M S SAT  LIM"), "{screen}");
    assert_eq!(buffer[(10, 12)].bg, Color::Red, "kick en mute");
    assert_ne!(buffer[(1, 12)].bg, Color::Red);
    assert!(line(13).starts_with("│d0.30"), "{screen}");
    // La pista seleccionada (kick), con el acento.
    assert_eq!(buffer[(10, 1)].fg, Color::Cyan);

    // Sin sitio, las que quepan y el master; el título lo dice.
    let buffer = draw_widget(ui::MixerPanel(&view), 20, 15);
    let screen = text(&buffer);
    assert!(screen.starts_with("┌ mezclador 1/2 "), "{screen}");
    assert!(
        screen
            .lines()
            .nth(1)
            .unwrap()
            .starts_with("│drums    master"),
        "{screen}"
    );
}

#[test]
fn the_mixer_goes_beside_the_tracker_with_or_without_the_editor() {
    let path = fixture("main_window_mixer", Some(SONG));
    let (mut main, _engine) = main_window(&path, None);
    let (mut editor, _idle) = editor_window(&path);
    pump(&mut main, &mut editor);
    let (_, mut single, _engine) = open("main_window_mixer_single", Some(SONG));
    for app in [&mut main, &mut single] {
        let buffer = draw(app, 120, 40);
        let screen = text(&buffer);
        let (x, y) = find(&buffer, "┌ mezclador").expect(&screen);
        assert!(
            find(&buffer, "drums    kick     master").is_some_and(|p| p.1 == y + 1),
            "{screen}"
        );
        assert!(!screen.contains("┌ motor"), "{screen}");
        // El tracker, a su izquierda en la misma fila, hasta el borde
        // del mezclador.
        let (tx, ty) = find(&buffer, "┌ tracker").expect(&screen);
        assert_eq!(ty, y, "{screen}");
        assert!(tx < x, "{screen}");
        assert_eq!(buffer[(x - 1, y)].symbol(), "┐", "{screen}");
    }
}

/// La última línea de la pantalla: la de ayuda.
fn help_line(screen: &str) -> String {
    screen.lines().last().unwrap_or_default().to_string()
}

#[test]
fn the_play_help_says_esc_editor_only_with_an_editor() {
    // Principal con el editor en su ventana: siempre tocando, y Esc no
    // lleva a ningún editor.
    let path = fixture("main_window_help", Some(SONG));
    let (mut main, _engine) = main_window(&path, None);
    let (mut editor, _idle) = editor_window(&path);
    pump(&mut main, &mut editor);
    let help = help_line(&text(&draw(&mut main, 160, 40)));
    assert!(help.contains("TOCAR: 1-0 q-i cortes"), "{help}");
    assert!(help.contains("F1 paleta"), "{help}");
    assert!(!help.contains("Esc"), "{help}");
    // En una sola ventana, en el modo tocar, sí; en el editor, «Esc tocar».
    let (_, mut single, _engine) = open("main_window_help_single", Some(SONG));
    let help = help_line(&text(&draw(&mut single, 160, 40)));
    assert!(help.contains("Esc tocar"), "{help}");
    // (Al entrar, la línea enseña antes un mensaje: la ayuda, en la vista.)
    single.handle(super::special(ratatui_textarea::Key::Esc));
    let help = single.view().key_help;
    assert!(help.starts_with("TOCAR: 1-0 q-i cortes"), "{help}");
    assert!(help.ends_with("Esc editor"), "{help}");
    assert!(!main.view().key_help.contains("Esc"));
}

/// Un análisis de choques con dos parejas (drums × kick y drums × bajo) en
/// tres bandas, en una vista con drums y kick (seleccionada kick).
fn clash_view() -> crate::model::ViewModel {
    let mut view = tracker_view(None, false);
    view.clash_table = Some(ClashTableView {
        bars: 4,
        tracks: 3,
        stale: false,
        bands: vec!["63".into(), "315".into(), "1.25k".into()],
        rows: vec![
            ClashRow {
                a: "drums".into(),
                b: "kick".into(),
                cells: vec![Cell::Clash(0.82), Cell::Quiet, Cell::Empty],
            },
            ClashRow {
                a: "drums".into(),
                b: "bajo".into(),
                cells: vec![Cell::Quiet, Cell::Clash(0.45), Cell::Clash(0.31)],
            },
        ],
        clashes: vec![
            ("drums".into(), "kick".into(), "63".into(), 0.82),
            ("drums".into(), "bajo".into(), "315".into(), 0.45),
            ("drums".into(), "bajo".into(), "1.25k".into(), 0.31),
        ],
        ..Default::default()
    });
    view
}

#[test]
fn the_clash_panel_draws_the_pair_by_band_table() {
    let view = clash_view();
    let buffer = draw_widget(ui::ClashPanel(&view), 32, 6);
    let screen = text(&buffer);
    let line = |y: usize| screen.lines().nth(y).unwrap().to_string();
    assert!(line(0).starts_with("┌ choques · 4 compases "), "{screen}");
    assert_eq!(line(1), "│                63   315 1.25k│", "{screen}");
    assert_eq!(line(2), "│drums × kick  0.82     ·     -│", "{screen}");
    assert_eq!(line(3), "│drums × bajo     ·  0.45  0.31│", "{screen}");
    // Fuerte en rojo, medio en amarillo, leve sin color; las parejas de la
    // pista seleccionada (kick), con el acento.
    assert_eq!(buffer[(16, 2)].fg, Color::Red);
    assert_eq!(buffer[(22, 3)].fg, Color::Yellow);
    assert_eq!(buffer[(28, 3)].fg, Color::Reset);
    assert_eq!(buffer[(1, 2)].fg, Color::Cyan);
    assert_eq!(buffer[(1, 3)].fg, Color::Reset);
}

#[test]
fn a_narrow_clash_panel_lists_the_clashes_strongest_first() {
    let view = clash_view();
    let buffer = draw_widget(ui::ClashPanel(&view), 30, 6);
    let screen = text(&buffer);
    let line = |y: usize| screen.lines().nth(y).unwrap().to_string();
    assert_eq!(line(1), "│drums × kick     63 Hz  0.82│", "{screen}");
    assert_eq!(line(2), "│drums × bajo    315 Hz  0.45│", "{screen}");
    assert_eq!(line(3), "│drums × bajo  1.25k Hz  0.31│", "{screen}");
    assert_eq!(buffer[(25, 1)].fg, Color::Red);
    // Sin sitio para todos, cuántos faltan.
    let buffer = draw_widget(ui::ClashPanel(&view), 30, 4);
    let screen = text(&buffer);
    assert!(
        screen.contains("│drums × kick     63 Hz  0.82│"),
        "{screen}"
    );
    assert!(screen.contains("│… y 2 más"), "{screen}");
}

#[test]
fn the_clash_panel_warns_when_stale_and_says_when_there_are_none() {
    let mut view = clash_view();
    view.clash_table.as_mut().unwrap().stale = true;
    let buffer = draw_widget(ui::ClashPanel(&view), 32, 7);
    let screen = text(&buffer);
    assert!(
        screen
            .lines()
            .nth(5)
            .unwrap()
            .starts_with("│⚠ de una carga anterior"),
        "{screen}"
    );
    assert_eq!(buffer[(0, 0)].fg, Color::Yellow, "borde de aviso");
    // La tabla, igual encima.
    assert!(
        screen.contains("│drums × bajo     ·  0.45  0.31│"),
        "{screen}"
    );

    let mut view = clash_view();
    let table = view.clash_table.as_mut().unwrap();
    table.rows.clear();
    table.clashes.clear();
    table.bands.clear();
    let screen = text(&draw_widget(ui::ClashPanel(&view), 32, 4));
    assert!(screen.contains("│sin choques entre 3 pistas"), "{screen}");
}

#[test]
fn the_last_clash_analysis_goes_to_its_tab_in_both_windows() {
    let path = fixture("main_window_clashes", Some(&two(300, 300)));
    write_sines(path.parent().unwrap());
    let (mut main, _engine) = main_window(&path, None);
    main.load();
    let (mut editor, _idle) = editor_window(&path);
    pump(&mut main, &mut editor);
    // Sin analizar, nada.
    let screen = text(&draw(&mut main, 120, 40));
    assert!(!screen.contains("choques"), "{screen}");
    // Se analiza desde la paleta y se cierra el informe: la tabla se queda
    // en su pestaña del dock, elegida, bajo el tracker.
    main.handle(f(1));
    type_query(&mut main, "choques");
    main.handle(super::special(ratatui_textarea::Key::Enter));
    assert!(main.view().masking.is_some(), "{}", main.view().message);
    main.handle(esc());
    let buffer = draw(&mut main, 120, 40);
    let screen = text(&buffer);
    let (_, y) = find(&buffer, "┌ choques · ").expect(&screen);
    let (_, tracker) = find(&buffer, "┌ tracker").expect(&screen);
    assert!(y > tracker, "{screen}");
    assert!(screen.contains(" choques "), "la pestaña: {screen}");
    assert!(screen.contains("a × b"), "{screen}");
    assert!(!screen.contains("de una carga anterior"), "{screen}");
    // Otra carga: la tabla sigue, pero avisa de que es de antes.
    main.load();
    let screen = text(&draw(&mut main, 120, 40));
    assert!(screen.contains("de una carga anterior"), "{screen}");

    // Con una sola ventana, lo mismo.
    let (path, mut single, _engine) = open("main_window_clashes_single", Some(&two(300, 300)));
    write_sines(path.parent().unwrap());
    single.load();
    single.open_masking();
    single.handle(esc());
    assert!(single.view().clash_table.is_some());
    let screen = text(&draw(&mut single, 120, 40));
    assert!(screen.contains("┌ choques · "), "{screen}");
}
