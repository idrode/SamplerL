//! Los temas globales en la interfaz dibujada: darkvoid por defecto, el
//! selector con vista previa, la persistencia en `config.toml`, el fondo
//! pintado, las sobrescrituras y la compatibilidad con lo de antes.

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

use super::*;
use crate::config::Config;
use crate::palette::Action;
use crate::theme::{self, Role, Settings};

/// Pone el tema `name` (con la configuración `extra` debajo de `[tema]`)
/// en truecolor, como al arrancar.
fn install(name: &str, extra: &str) -> Config {
    let config = Config::parse(&format!("[tema]\nnombre = \"{name}\"\n{extra}"), true, "c");
    theme::install(config.look.clone());
    config
}

fn reset() {
    theme::install(Settings {
        name: "sampler".into(),
        ..Settings::default()
    });
}

#[test]
fn an_old_config_without_tema_starts_with_darkvoid_and_overrides_win() {
    let config = Config::parse("[colores]\nacento = \"#ff8700\"\n", true, "c");
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    assert_eq!(config.theme.name, "darkvoid");
    // `[colores]` manda sobre el tema, y lo que sigue al acento, también.
    assert_eq!(config.theme.accent, Color::Rgb(0xff, 0x87, 0x00));
    assert_eq!(config.theme.ruler, Color::Rgb(0xff, 0x87, 0x00));
    assert_eq!(config.theme.border_focus, Color::Rgb(0xff, 0x87, 0x00));
    // Lo demás, de darkvoid.
    assert_eq!(config.theme.bg, Color::Rgb(0x1c, 0x1c, 0x1c));
    assert!(config.theme.fill);
    // `[colores.sintaxis]` manda sobre la paleta del tema.
    let config = Config::parse(
        "[colores.sintaxis]\npalabra_clave = \"#ff0000\"\n",
        true,
        "c",
    );
    let keyword = config.theme.syntax.style(script::syntax::Class::Keyword);
    assert_eq!(keyword.fg, Some(Color::Rgb(0xff, 0, 0)));
    // Un nombre que no existe: aviso y darkvoid.
    let config = Config::parse("[tema]\nnombre = \"no-existe\"\n", true, "c");
    assert_eq!(config.theme.name, "darkvoid");
    assert!(
        config.warnings[0].starts_with("[tema] nombre:"),
        "{:?}",
        config.warnings
    );
    // Una paleta del editor con nombre se respeta (no sigue al tema).
    let config = Config::parse("[editor]\npaleta = \"oscura\"\n", true, "c");
    assert_eq!(config.theme.name, "darkvoid");
    assert_eq!(config.theme.syntax.base.bg, None);
}

#[test]
fn no_color_and_the_terminal_background_paint_no_background() {
    let mut config = Config::parse("", true, "c");
    config.resolve_syntax(true, None, true);
    assert!(!config.theme.fill);
    assert!(!config.theme.syntax.on);
    let config = Config::parse("[tema]\nfondo = \"terminal\"\n", true, "c");
    assert!(!config.theme.fill);
    // El editor sigue: sin el fondo de su paleta.
    assert_eq!(config.theme.syntax.base.bg, None);
    // Con un tema claro, se avisa.
    let config = Config::parse(
        "[tema]\nnombre = \"catppuccin-latte\"\nfondo = \"terminal\"\n",
        true,
        "c",
    );
    assert!(
        config.warnings.iter().any(|w| w.contains("[tema] fondo")),
        "{:?}",
        config.warnings
    );
}

/// Las celdas de `buffer` con el fondo del tema, de cuántas hay.
fn background_share(buffer: &Buffer, bg: Color) -> f32 {
    let total = buffer.content.len();
    let with = buffer.content.iter().filter(|c| c.bg == bg).count();
    with as f32 / total as f32
}

#[test]
fn the_theme_background_fills_the_whole_screen_and_terminal_leaves_it() {
    let (_, mut app, _engine) = open("themes_fill", None);
    for (w, h) in [(80, 24), (120, 40)] {
        install("darkvoid", "");
        let buffer = draw(&mut app, w, h);
        // Ninguna celda con el fondo de la terminal.
        assert!(
            buffer.content.iter().all(|c| c.bg != Color::Reset),
            "{w}×{h}: hay celdas sin fondo"
        );
        // Casi todo, el fondo del tema (lo demás: cabecera, lo elegido...).
        assert!(background_share(&buffer, Color::Rgb(0x1c, 0x1c, 0x1c)) > 0.6);
        // Con `fondo = "terminal"`, el de siempre.
        install("darkvoid", "fondo = \"terminal\"\n");
        let buffer = draw(&mut app, w, h);
        assert!(background_share(&buffer, Color::Reset) > 0.6);
    }
    reset();
}

/// Las celdas clave de la pantalla principal con cada tema: el fondo de la
/// cabecera, el borde del panel con el foco y el texto.
#[test]
fn every_theme_paints_the_key_cells_of_the_main_screen() {
    let (_, mut app, _engine) = open("themes_cells", None);
    for spec in theme::themes::all() {
        for (w, h) in [(80, 24), (120, 40)] {
            install(spec.name, "");
            let t = theme::get();
            let buffer = draw(&mut app, w, h);
            // La cabecera (primera fila), en su fondo.
            assert_eq!(buffer[(w - 1, 0)].bg, t.header, "{} {w}×{h}", spec.name);
            // Algún borde del panel con el foco y alguno sin él.
            let fgs: Vec<Color> = buffer
                .content
                .iter()
                .filter(|c| matches!(c.symbol(), "┌" | "┐" | "└" | "┘"))
                .map(|c| c.fg)
                .collect();
            assert!(fgs.contains(&t.border_focus), "{} {w}×{h}", spec.name);
            assert!(fgs.contains(&t.border), "{} {w}×{h}", spec.name);
            if t.fill {
                assert_eq!(buffer[(0, h - 1)].bg, t.bg, "{}", spec.name);
            }
        }
    }
    reset();
}

#[test]
fn the_meters_use_each_tier_of_the_theme() {
    use crate::model::MasterView;
    for spec in theme::themes::all() {
        install(spec.name, "");
        let t = theme::get();
        let line = |m: MasterView| crate::ui::master_line(&m);
        let low = line(MasterView {
            level: 0.3,
            limiting: false,
            clipping: false,
        });
        assert_eq!(low.spans[1].style.fg, Some(t.meter), "{}", spec.name);
        // Alto sin limitar: el último cuarto en `nivel_alto`.
        let high = line(MasterView {
            level: 0.95,
            limiting: false,
            clipping: false,
        });
        let colors: Vec<_> = high
            .spans
            .iter()
            .filter(|s| s.content.contains('█'))
            .map(|s| s.style.fg)
            .collect();
        if t.meter_high == t.meter {
            assert_eq!(colors, [Some(t.meter)], "{}", spec.name);
        } else {
            assert_eq!(colors, [Some(t.meter), Some(t.meter_high)], "{}", spec.name);
        }
        let limiting = line(MasterView {
            level: 0.9,
            limiting: true,
            clipping: false,
        });
        assert_eq!(
            limiting.spans[1].style.fg,
            Some(t.meter_mid),
            "{}",
            spec.name
        );
        let clipping = line(MasterView {
            level: 1.2,
            limiting: true,
            clipping: true,
        });
        assert_eq!(
            clipping.spans[1].style.fg,
            Some(t.meter_clip),
            "{}",
            spec.name
        );
        // El texto de `SATURA` se lee sobre su fondo.
        let label = clipping.spans.last().unwrap();
        assert_eq!(label.style.bg, Some(t.meter_clip));
        assert_eq!(label.style.fg, Some(t.on_accent));
    }
    reset();
}

#[test]
fn the_picker_previews_confirms_and_cancels() {
    let (path, mut app, _engine) = open("themes_picker", None);
    let config_path = path.parent().unwrap().join("config.toml");
    let original = "# mi configuración\n[tema]\nnombre = \"darkvoid\" # el de siempre\nrealce = false\n\n[colores]\n# un comentario\nacento = \"cyan\"\n";
    std::fs::write(&config_path, original).unwrap();
    app.set_devices_config(Some(config_path.clone()));
    install("darkvoid", "");
    // Está en el menú Ver.
    assert_eq!(
        crate::menu::menu_of(Action::ThemePicker),
        Some(crate::menu::Menu::View)
    );
    let _ = app.run_action(Action::ThemePicker);
    let shown = app.view().themes.expect("el selector abierto");
    let names: Vec<&str> = shown.items.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names, theme::themes::names());
    assert_eq!(shown.items[shown.selected].0, "darkvoid");
    // Moverse lo enseña ya, sin cerrar.
    let before = theme::generation();
    app.handle(Input {
        key: Key::Down,
        ..Input::default()
    });
    let previewed = theme::get().name;
    assert_ne!(previewed, "darkvoid");
    assert!(theme::generation() > before);
    let buffer = draw(&mut app, 100, 30);
    assert!(text(&buffer).contains("tema (Enter"));
    // Esc vuelve al de antes y no guarda.
    app.handle(Input {
        key: Key::Esc,
        ..Input::default()
    });
    assert!(app.view().themes.is_none());
    assert_eq!(theme::get().name, "darkvoid");
    assert_eq!(std::fs::read_to_string(&config_path).unwrap(), original);
    // Enter lo deja y lo guarda (solo esa línea, con su comentario).
    let _ = app.run_action(Action::ThemePicker);
    app.handle(Input {
        key: Key::Down,
        ..Input::default()
    });
    app.handle(Input {
        key: Key::Enter,
        ..Input::default()
    });
    assert_eq!(theme::get().name, previewed);
    let saved = std::fs::read_to_string(&config_path).unwrap();
    assert_eq!(
        saved,
        original.replace(
            "nombre = \"darkvoid\" # el de siempre",
            &format!("nombre = \"{previewed}\" # el de siempre")
        )
    );
    assert!(
        app.view().message.contains("guardado"),
        "{}",
        app.view().message
    );
    // Y se lee igual al arrancar.
    let config = Config::load(&config_path, true);
    assert_eq!(config.theme.name, previewed);
    reset();
}

#[test]
fn saving_the_theme_only_touches_its_line() {
    use crate::config::with_theme;
    // Sin archivo o sin sección: se añade al final.
    assert_eq!(
        with_theme("", "sampler").unwrap(),
        "[tema]\nnombre = \"sampler\"\n"
    );
    assert_eq!(
        with_theme("# hola\n[editor]\nraton = true\n", "sampler").unwrap(),
        "# hola\n[editor]\nraton = true\n\n[tema]\nnombre = \"sampler\"\n"
    );
    // Con la sección sin la clave: al principio de la sección.
    assert_eq!(
        with_theme("[tema]\nrealce = true\n[editor]\n", "sampler").unwrap(),
        "[tema]\nnombre = \"sampler\"\nrealce = true\n[editor]\n"
    );
    // Con la clave: solo su valor (y el comentario se queda).
    assert_eq!(
        with_theme("[tema]\n  nombre = 'darkvoid'   # mío\n", "sampler").unwrap(),
        "[tema]\n  nombre = \"sampler\" # mío\n"
    );
    // En línea o con puntos: no se toca.
    assert!(with_theme("tema = { nombre = \"darkvoid\" }\n", "sampler").is_err());
    assert!(with_theme("tema.nombre = \"darkvoid\"\n", "sampler").is_err());
    // Roto: tampoco.
    assert!(with_theme("[tema\n", "sampler").is_err());
}

#[test]
fn glow_makes_keywords_bold_and_lighter() {
    let plain = install("darkvoid", "");
    let glow = install("darkvoid", "realce = true\n");
    use script::syntax::Class;
    let k0 = plain.theme.syntax.style(Class::Keyword);
    let o0 = plain.theme.syntax.style(Class::Operator);
    let o1 = glow.theme.syntax.style(Class::Operator);
    assert!(!o0.add_modifier.contains(Modifier::BOLD));
    assert!(o1.add_modifier.contains(Modifier::BOLD));
    assert_ne!(o0.fg, o1.fg);
    // Más claro.
    let lum = |c: Option<Color>| theme::luminance(c.unwrap()).unwrap();
    assert!(lum(o1.fg) > lum(o0.fg));
    assert!(lum(glow.theme.syntax.style(Class::Keyword).fg) >= lum(k0.fg));
    // Las cadenas, no.
    assert_eq!(
        plain.theme.syntax.style(Class::String),
        glow.theme.syntax.style(Class::String)
    );
    reset();
}

#[test]
fn attributes_can_be_turned_off_everywhere() {
    let (_, mut app, _engine) = open("themes_attrs", None);
    install("darkvoid", "negrita = false\ncursiva = false\n");
    let buffer = draw(&mut app, 100, 30);
    assert!(
        buffer
            .content
            .iter()
            .all(|c| !c.modifier.intersects(Modifier::BOLD | Modifier::ITALIC))
    );
    install("darkvoid", "");
    let buffer = draw(&mut app, 100, 30);
    assert!(
        buffer
            .content
            .iter()
            .any(|c| c.modifier.contains(Modifier::BOLD))
    );
    reset();
}

#[test]
fn sixteen_and_256_colors_keep_the_important_roles_apart() {
    use crate::syntax::Depth;
    for spec in theme::themes::all() {
        for depth in [Depth::Colors16, Depth::Colors256] {
            let colors = theme::themes::resolve(spec, &[], depth);
            for role in Role::ALL {
                let c = colors.get(*role);
                match depth {
                    Depth::Colors16 => assert!(
                        !matches!(c, Color::Rgb(..) | Color::Indexed(_)),
                        "{} {role:?} {c:?}",
                        spec.name
                    ),
                    _ => assert!(!matches!(c, Color::Rgb(..)), "{} {role:?}", spec.name),
                }
            }
            // Lo que se pinta encima de un fondo sigue siendo otro color.
            for (fg, bg) in [
                (Role::OnAccent, Role::Accent),
                (Role::Fg, Role::Header),
                (Role::OnPlaying, Role::Playing),
                (Role::Accent, Role::Bg),
                (Role::Error, Role::Bg),
            ] {
                let (a, b) = (colors.get(fg), colors.get(bg));
                if a != Color::Reset && b != Color::Reset {
                    assert_ne!(a, b, "{} {depth:?}: {fg:?} sobre {bg:?}", spec.name);
                }
            }
        }
    }
}

#[test]
fn ascii_and_no_color_keep_working_with_every_theme() {
    let (_, mut app, _engine) = open("themes_ascii", None);
    // Los caracteres no dependen del tema: en ASCII, lo mismo que con
    // `sampler`.
    theme::set_ascii(true);
    reset();
    let plain = text(&draw(&mut app, 100, 30));
    for spec in theme::themes::all() {
        install(spec.name, "");
        assert_eq!(text(&draw(&mut app, 100, 30)), plain, "{}", spec.name);
    }
    theme::set_ascii(false);
    // Con `NO_COLOR`, ni fondo pintado ni sintaxis, con cualquier tema.
    for spec in theme::themes::all() {
        let mut config = Config::parse(&format!("[tema]\nnombre = \"{}\"\n", spec.name), true, "c");
        config.resolve_syntax(true, None, true);
        theme::install(config.look.clone());
        assert!(!theme::get().fill, "{}", spec.name);
        assert!(!theme::get().syntax.on, "{}", spec.name);
        let buffer = draw(&mut app, 100, 30);
        assert!(
            background_share(&buffer, Color::Reset) > 0.6,
            "{}",
            spec.name
        );
    }
    reset();
}

#[test]
fn darkvoid_hex_match_the_analysed_repository() {
    // La tabla de verificación de `docs/TEMAS.md` (copiada del
    // `colors.lua` del commit analizado) y las constantes, iguales.
    let doc = include_str!("../../../docs/TEMAS.md");
    assert!(doc.contains("45be993a5617e05811b6b293c05e6aded7003cc9"));
    let d = crate::theme::darkvoid::DARKVOID;
    for (name, hex) in d.named() {
        let wanted = format!("`#{hex:06x}`");
        let row = doc
            .lines()
            .find(|l| {
                l.starts_with("| `")
                    && l.split('|').nth(1).is_some_and(|cell| {
                        cell.split(',').any(|n| n.trim().trim_matches('`') == name)
                    })
            })
            .unwrap_or_else(|| panic!("{name} no está en la tabla de TEMAS.md"));
        assert!(row.contains(&wanted), "{name}: {wanted} no está en «{row}»");
    }
    // Y el tema y la paleta del editor usan esos valores.
    let spec = theme::themes::find("darkvoid").unwrap();
    assert_eq!(spec.base.bg, Color::Rgb(0x1c, 0x1c, 0x1c));
    assert_eq!(spec.base.accent, Color::Rgb(0x1b, 0xfd, 0x9c));
    let palette = crate::syntax::palette("darkvoid").unwrap();
    assert_eq!(palette.background, Some((0x1c, 0x1c, 0x1c)));
}

#[test]
fn the_editor_follows_the_theme_unless_a_palette_is_fixed() {
    use script::syntax::Class;
    let (_, mut app, _engine) = open("themes_editor", Some("bpm(120)\n-- nota\n"));
    let config = install("darkvoid", "");
    app.set_config(&config);
    let buffer = draw(&mut app, 100, 30);
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    // La función de la API, en el gris de `func` de darkvoid y en negrita,
    // sobre su fondo.
    // (La primera letra tiene el cursor encima.)
    assert_eq!(buffer[(x + 1, y)].fg, Color::Rgb(0xe1, 0xe1, 0xe1));
    assert!(buffer[(x + 1, y)].modifier.contains(Modifier::BOLD));
    // La línea del cursor, en la suya (darkvoid no la define: derivada).
    assert_eq!(buffer[(x + 10, y)].bg, Color::Rgb(0x26, 0x26, 0x26));
    let (x, y) = find(&buffer, "-- nota").unwrap();
    assert_eq!(buffer[(x + 10, y)].bg, Color::Rgb(0x1c, 0x1c, 0x1c));
    assert_eq!(buffer[(x, y)].fg, Color::Rgb(0x58, 0x58, 0x58));
    assert!(buffer[(x, y)].modifier.contains(Modifier::ITALIC));
    // Una paleta fija se respeta sobre el tema (Frappé sobre darkvoid).
    let config = install("darkvoid", "[editor]\npaleta = \"catppuccin-frappe\"\n");
    app.set_config(&config);
    let buffer = draw(&mut app, 100, 30);
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(buffer[(x + 1, y)].fg, Color::Rgb(0x8c, 0xaa, 0xee));
    let (x, y) = find(&buffer, "-- nota").unwrap();
    assert_eq!(buffer[(x + 10, y)].bg, Color::Rgb(0x30, 0x34, 0x46));
    // Y con `paleta = "tema"` (lo de por defecto) vuelve a seguirlo; el
    // selector cambia también el editor.
    let config = install("darkvoid", "[editor]\npaleta = \"tema\"\n");
    app.set_config(&config);
    theme::switch("sampler").unwrap();
    let buffer = draw(&mut app, 100, 30);
    let (x, y) = find(&buffer, "bpm(120)").unwrap();
    assert_eq!(
        buffer[(x + 1, y)].fg,
        theme::get().syntax.style(Class::Api).fg.unwrap()
    );
    let (x, y) = find(&buffer, "-- nota").unwrap();
    assert_eq!(buffer[(x + 10, y)].bg, Color::Reset);
    // El flotante, con el fondo de los flotantes del tema.
    install("darkvoid", "");
    let _ = app.run_action(Action::FloatEditor);
    let buffer = draw(&mut app, 120, 40);
    assert!(buffer.content.iter().all(|c| c.bg != Color::Reset));
    reset();
}

#[test]
fn catppuccin_themes_keep_the_editor_palettes_and_their_hex() {
    use crate::syntax::catppuccin::{FRAPPE, LATTE};
    for (name, flavor, light) in [
        ("catppuccin-latte", LATTE, true),
        ("catppuccin-frappe", FRAPPE, false),
    ] {
        let spec = theme::themes::find(name).unwrap();
        assert_eq!(spec.light, light);
        // La paleta del editor, la de siempre (sus hex intactos).
        assert_eq!(spec.syntax, crate::syntax::palette(name));
        // Todo color fijado del tema es un color oficial del sabor.
        let official: Vec<u32> = flavor.named().iter().map(|(_, c)| *c).collect();
        let hex = |c: Color| match c {
            Color::Rgb(r, g, b) => (r as u32) << 16 | (g as u32) << 8 | b as u32,
            other => panic!("{name}: {other:?} no es RGB"),
        };
        for role in Role::ALL {
            if let Some(c) = spec.base.get(*role) {
                assert!(official.contains(&hex(c)), "{name} {role:?}");
            }
        }
        for (role, c) in spec.roles {
            assert!(official.contains(&hex(*c)), "{name} {role:?}");
        }
        for c in spec.base.tracks {
            assert!(official.contains(&hex(c)), "{name}");
        }
        // Con `[editor] paleta = "catppuccin-..."` de antes, igual que antes.
        let old = Config::parse(&format!("[editor]\npaleta = \"{name}\"\n"), true, "c");
        let new = Config::parse(&format!("[tema]\nnombre = \"{name}\"\n"), true, "c");
        assert_eq!(old.theme.syntax, new.theme.syntax, "{name}");
    }
}

/// Lo que llega por un extremo crudo durante `wait`, atendiendo a la
/// principal.
fn read_for<M: crate::link::Message>(
    main: &mut crate::app::App,
    conn: &mut crate::link::Conn,
    wait: std::time::Duration,
) -> Vec<M> {
    let deadline = std::time::Instant::now() + wait;
    let mut got = Vec::new();
    while std::time::Instant::now() < deadline {
        main.tick();
        got.extend(conn.receive::<M>().unwrap_or_default());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    got
}

/// Un extremo crudo en `socket` que saluda con `hello` (ya escrito).
fn raw(socket: &std::path::Path, hello: &str) -> crate::link::Conn {
    let stream = std::os::unix::net::UnixStream::connect(socket).unwrap();
    let mut conn = crate::link::Conn::new(stream).unwrap();
    conn.send_line(hello).unwrap();
    conn
}

#[test]
fn the_main_sends_the_theme_only_to_windows_that_announce_it() {
    use super::split::socket_dir;
    use crate::link::{self, ToDevices, ToRoll, ToSpectrum};
    use std::time::Duration;
    let wait = Duration::from_millis(250);
    let new = format!("hola\t{}\ttema\n", link::VERSION);
    let old = format!("hola\t{}\n", link::VERSION);

    // Dispositivos.
    let (mut app, _audio, _midi) = super::devices::with_devices("themes_devices");
    let path = app.script_path().to_path_buf();
    app.set_socket_dir(socket_dir(&path));
    app.set_terminals(None, Some(vec!["true".into()]));
    app.run_action(Action::DevicesWindow);
    theme::switch("darkvoid").unwrap();
    let socket = link::devices_socket_path(&socket_dir(&path), &path);
    let names = |got: Vec<ToDevices>| {
        got.into_iter()
            .filter_map(|m| match m {
                ToDevices::Theme(n) => Some(n),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut conn = raw(&socket, &new);
    assert_eq!(names(read_for(&mut app, &mut conn, wait)), ["darkvoid"]);
    theme::switch("catppuccin-latte").unwrap();
    assert_eq!(
        names(read_for(&mut app, &mut conn, wait)),
        ["catppuccin-latte"]
    );
    drop(conn);
    let _ = read_for::<ToDevices>(&mut app, &mut raw(&socket, "x\n"), wait);
    let mut conn = raw(&socket, &old);
    let _ = read_for::<ToDevices>(&mut app, &mut conn, wait);
    theme::switch("sampler").unwrap();
    assert!(names(read_for(&mut app, &mut conn, wait)).is_empty());

    // Piano roll.
    let (path, mut app, _engine) = open("themes_roll", Some(SONG));
    app.set_socket_dir(socket_dir(&path));
    app.set_roll_terminal(Some(vec!["true".into()]));
    app.run_action(Action::RollWindow);
    let socket = link::roll_socket_path(&socket_dir(&path), &path);
    let names = |got: Vec<ToRoll>| {
        got.into_iter()
            .filter_map(|m| match m {
                ToRoll::Theme(n) => Some(n),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut conn = raw(&socket, &new);
    assert_eq!(names(read_for(&mut app, &mut conn, wait)), ["sampler"]);
    theme::switch("darkvoid").unwrap();
    assert_eq!(names(read_for(&mut app, &mut conn, wait)), ["darkvoid"]);

    // Espectro.
    let (path, mut app, _engine) = open("themes_spectrum", Some(SONG));
    app.set_socket_dir(socket_dir(&path));
    app.set_terminals(Some(vec!["true".into()]), None);
    app.run_action(Action::SpectrumWindow);
    let socket = link::spectrum_socket_path(&socket_dir(&path), &path);
    let names = |got: Vec<ToSpectrum>| {
        got.into_iter()
            .filter_map(|m| match m {
                ToSpectrum::Theme(n) => Some(n),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut conn = raw(&socket, &new);
    assert_eq!(names(read_for(&mut app, &mut conn, wait)), ["darkvoid"]);
    theme::switch("catppuccin-frappe").unwrap();
    assert_eq!(
        names(read_for(&mut app, &mut conn, wait)),
        ["catppuccin-frappe"]
    );
    reset();
}

#[test]
fn each_window_takes_the_theme_or_keeps_its_own() {
    use crate::devices_window::DevicesWindow;
    use crate::link::{Server, ToDevices, ToRoll, ToSpectrum};
    use crate::roll_window::RollWindow;
    use crate::spectrum_window::SpectrumWindow;
    use std::time::{Duration, Instant};
    let dir = fixture("themes_windows", Some(SONG));
    let dir = dir.parent().unwrap().to_path_buf();
    // Acepta la ventana y le manda `message`; la ventana atiende con `tick`.
    fn serve<M: crate::link::Message>(server: &mut Server, messages: &[M], mut tick: impl FnMut()) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !server.connected() {
            assert!(Instant::now() < deadline);
            server.accept();
            tick();
            std::thread::sleep(Duration::from_millis(5));
        }
        for m in messages {
            server.client().unwrap().send(m).unwrap();
            for _ in 0..10 {
                tick();
                std::thread::sleep(Duration::from_millis(3));
            }
        }
    }
    let screen = |draw: &mut dyn FnMut(&mut ratatui::Frame)| {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 12)).unwrap();
        terminal.draw(|f| draw(f)).unwrap();
        terminal.backend().buffer().clone()
    };
    let bg = |b: &Buffer| b[(0, 0)].bg;

    // Dispositivos.
    install("sampler", "");
    let socket = dir.join("d.sock");
    let mut server = Server::bind(&socket).unwrap();
    let mut window = DevicesWindow::new(&socket);
    serve(
        &mut server,
        &[
            ToDevices::Theme("catppuccin-latte".into()),
            ToDevices::Theme("inventado".into()),
        ],
        || window.tick(),
    );
    assert_eq!(theme::name(), "catppuccin-latte");
    let b = screen(&mut |f| window.draw(f));
    assert_eq!(bg(&b), Color::Rgb(0xef, 0xf1, 0xf5));
    assert!(text(&b).contains("sigue catppuccin-latte"), "{}", text(&b));

    // Piano roll.
    install("sampler", "");
    let socket = dir.join("r.sock");
    let mut server = Server::bind(&socket).unwrap();
    let mut window = RollWindow::new(&socket);
    serve(
        &mut server,
        &[
            ToRoll::Theme("darkvoid".into()),
            ToRoll::Theme("inventado".into()),
        ],
        || window.tick(),
    );
    assert_eq!(theme::name(), "darkvoid");
    let b = screen(&mut |f| window.draw(f));
    assert_eq!(bg(&b), Color::Rgb(0x1c, 0x1c, 0x1c));
    assert!(text(&b).contains("sigue darkvoid"), "{}", text(&b));

    // Espectro.
    install("sampler", "");
    let socket = dir.join("s.sock");
    let mut server = Server::bind(&socket).unwrap();
    let mut window = SpectrumWindow::new(
        &socket,
        &dir.join("song.lua"),
        crate::viz::stereo::Mode::Field,
        None,
    );
    serve(
        &mut server,
        &[
            ToSpectrum::Theme("catppuccin-frappe".into()),
            ToSpectrum::Theme("inventado".into()),
        ],
        || window.tick(),
    );
    assert_eq!(theme::name(), "catppuccin-frappe");
    let b = screen(&mut |f| window.draw(f));
    assert_eq!(bg(&b), Color::Rgb(0x30, 0x34, 0x46));
    assert!(text(&b).contains("sigue catppuccin-frappe"), "{}", text(&b));
    reset();
}

#[test]
fn the_mixer_meters_show_the_high_tier_and_the_visuals_their_roles() {
    use crate::viz::stereo::heat;
    install("darkvoid", "");
    let t = theme::get();
    assert_ne!(t.meter_high, t.meter);
    // Los tres tramos del espectro y del espectrograma, del tema.
    assert_eq!(heat(0.1), t.spectrum_low);
    assert_eq!(heat(0.5), t.spectrum_mid);
    assert_eq!(heat(0.9), t.spectrum_high);
    // En sampler, los colores de antes (tenue, onda, acento).
    install("sampler", "");
    let t = theme::get();
    assert_eq!((heat(0.1), heat(0.5), heat(0.9)), (t.dim, t.wave, t.accent));
    assert_eq!(
        (t.scope, t.wheel, t.meter_high),
        (t.accent, t.accent, t.meter)
    );
    reset();
}

/// Las parejas de primer plano y fondo que se miden, con el mínimo: 4,5
/// para el texto, 3 para lo tenue, los bordes, los números de línea, los
/// medidores y las marcas.
pub(crate) const PAIRS: &[(Role, Role, f64)] = &[
    (Role::Fg, Role::Bg, 4.5),
    (Role::Fg, Role::BgPanel, 4.5),
    (Role::Fg, Role::BgPopup, 4.5),
    (Role::Fg, Role::Selection, 4.5),
    (Role::Fg, Role::CurrentLine, 4.5),
    (Role::HeaderFg, Role::Header, 4.5),
    (Role::OnAccent, Role::Accent, 4.5),
    (Role::OnPlaying, Role::Playing, 4.5),
    (Role::Accent, Role::Bg, 4.5),
    (Role::Accent2, Role::Bg, 4.5),
    (Role::Good, Role::Bg, 4.5),
    (Role::Warning, Role::Bg, 4.5),
    (Role::Error, Role::Bg, 4.5),
    (Role::Info, Role::Bg, 4.5),
    (Role::OnAccent, Role::Search, 4.5),
    (Role::OnAccent, Role::Mute, 4.5),
    (Role::OnAccent, Role::Solo, 4.5),
    (Role::OnAccent, Role::MeterMid, 4.5),
    (Role::OnAccent, Role::MeterClip, 4.5),
    (Role::Dim, Role::Bg, 3.0),
    (Role::Border, Role::Bg, 3.0),
    (Role::BorderFocus, Role::Bg, 3.0),
    (Role::LineNumber, Role::Bg, 3.0),
    (Role::Wave, Role::Bg, 3.0),
    (Role::Slice, Role::Bg, 3.0),
    (Role::SlicePlaying, Role::Bg, 3.0),
    (Role::Meter, Role::Bg, 3.0),
    (Role::MeterHigh, Role::Bg, 3.0),
    (Role::MeterMid, Role::Bg, 3.0),
    (Role::MeterClip, Role::Bg, 3.0),
    (Role::Ruler, Role::Bg, 3.0),
    (Role::Scope, Role::Bg, 3.0),
    (Role::SpectrumHigh, Role::Bg, 3.0),
];

/// Las parejas que no llegan a su mínimo con los hex oficiales del tema
/// (no se cambian): cada una con un suelo justo por debajo de lo medido.
/// La tabla, con las cifras, en `docs/TEMAS.md`.
const CONTRAST_EXCEPTIONS: &[(&str, Role, Role, f64)] = &[
    // El gris de los comentarios de darkvoid (#585858) para los bordes y
    // los números de línea: 2,40:1.
    ("darkvoid", Role::Border, Role::Bg, 2.3),
    ("darkvoid", Role::LineNumber, Role::Bg, 2.3),
    // sampler: negro sobre el rojo de la terminal (con la paleta xterm),
    // como siempre.
    ("sampler", Role::OnAccent, Role::Mute, 3.5),
    ("sampler", Role::OnAccent, Role::MeterClip, 3.5),
    // Latte: sus acentos son claros sobre #eff1f5 (pasa igual en su
    // paleta del editor).
    ("catppuccin-latte", Role::Fg, Role::Selection, 4.3),
    ("catppuccin-latte", Role::OnAccent, Role::Accent, 4.3),
    ("catppuccin-latte", Role::Accent, Role::Bg, 4.3),
    ("catppuccin-latte", Role::Good, Role::Bg, 2.9),
    ("catppuccin-latte", Role::Warning, Role::Bg, 2.3),
    ("catppuccin-latte", Role::Info, Role::Bg, 3.3),
    ("catppuccin-latte", Role::OnAccent, Role::Search, 2.3),
    ("catppuccin-latte", Role::OnAccent, Role::Solo, 2.3),
    ("catppuccin-latte", Role::OnAccent, Role::MeterMid, 2.3),
    ("catppuccin-latte", Role::Meter, Role::Bg, 2.9),
    ("catppuccin-latte", Role::MeterHigh, Role::Bg, 2.6),
    ("catppuccin-latte", Role::MeterMid, Role::Bg, 2.3),
];

#[test]
fn every_theme_reaches_its_contrast_or_documents_it() {
    for spec in theme::themes::all() {
        let c = theme::themes::resolve(spec, &[], crate::syntax::Depth::TrueColor);
        for (fg, bg, min) in PAIRS {
            let Some(ratio) = theme::contrast(c.get(*fg), c.get(*bg)) else {
                continue;
            };
            let floor = CONTRAST_EXCEPTIONS
                .iter()
                .find(|(n, f, b, _)| *n == spec.name && f == fg && b == bg)
                .map(|e| e.3);
            match floor {
                // Documentada: ni por debajo de su suelo ni ya arreglada.
                Some(floor) => {
                    assert!(ratio >= floor, "{} {fg:?}/{bg:?} {ratio:.2}", spec.name);
                    assert!(ratio < *min, "{} {fg:?}/{bg:?} ya llega", spec.name);
                }
                None => assert!(
                    ratio >= *min,
                    "{} {fg:?}/{bg:?} {ratio:.2}:1 < {min}",
                    spec.name
                ),
            }
        }
    }
    // Ninguna pareja fuera de lo que se mide.
    for (name, fg, bg, _) in CONTRAST_EXCEPTIONS {
        assert!(theme::themes::find(name).is_some());
        assert!(PAIRS.iter().any(|(f, b, _)| f == fg && b == bg));
    }
}

#[test]
#[ignore = "solo las cifras: cargo test -p tui medir_contraste -- --ignored --nocapture"]
fn medir_contraste() {
    for spec in theme::themes::all() {
        let c = theme::themes::resolve(spec, &[], crate::syntax::Depth::TrueColor);
        for (fg, bg, min) in PAIRS {
            if let Some(r) = theme::contrast(c.get(*fg), c.get(*bg)) {
                let mark = if r < *min { "  (bajo el mínimo)" } else { "" };
                println!("{} {fg:?}/{bg:?} {r:.2}{mark}", spec.name);
            }
        }
    }
}

/// Las clases de código que se ven igual en cada tema (mismo color y
/// atributos), revisadas: o no salen juntas (Lua y la notación de los
/// patrones son contextos distintos: un número de Lua y una nota, un
/// operador y el `/` del legato) o son puntuación de la misma familia.
/// Las de Catppuccin son las de sus paletas del editor, de antes. Una
/// pareja nueva que se confunda hace fallar el test.
const SAME_LOOK: &[(&str, &[(&str, &str)])] = &[
    (
        "darkvoid",
        &[
            ("constante", "corte"),
            ("numero", "nota"),
            ("operador", "legato"),
            ("operador", "modificador"),
            ("separador", "delimitador"),
            ("legato", "modificador"),
        ],
    ),
    ("sampler", &[]),
    (
        "catppuccin-latte",
        &[
            ("constante", "numero"),
            ("operador", "separador"),
            ("biblioteca", "corte"),
            ("clave", "modificador"),
        ],
    ),
    (
        "catppuccin-frappe",
        &[
            ("constante", "numero"),
            ("operador", "separador"),
            ("biblioteca", "corte"),
            ("clave", "modificador"),
        ],
    ),
];

#[test]
fn code_classes_look_different_except_the_reviewed_pairs() {
    use script::syntax::Class;
    for spec in theme::themes::all() {
        install(spec.name, "");
        let t = theme::get();
        let mut same = Vec::new();
        for (i, a) in Class::ALL.iter().enumerate() {
            for b in &Class::ALL[i + 1..] {
                if t.syntax.style(*a) == t.syntax.style(*b) {
                    same.push((a.key(), b.key()));
                }
            }
        }
        let reviewed = SAME_LOOK
            .iter()
            .find(|(n, _)| *n == spec.name)
            .map_or(&[][..], |(_, p)| p);
        assert_eq!(same, reviewed, "{}", spec.name);
        // Las importantes de Lua (palabra clave, comentario, texto, número,
        // API, error), siempre distintas; y en la notación, la nota, el
        // corte, el silencio y el efecto del paso.
        let lua = [
            Class::Keyword,
            Class::Comment,
            Class::String,
            Class::Number,
            Class::Api,
            Class::Invalid,
        ];
        let notation = [Class::Note, Class::Slice, Class::Rest, Class::StepFx];
        for set in [&lua[..], &notation[..]] {
            for (i, a) in set.iter().enumerate() {
                for b in &set[i + 1..] {
                    assert_ne!(
                        t.syntax.style(*a),
                        t.syntax.style(*b),
                        "{}: {a:?} {b:?}",
                        spec.name
                    );
                }
            }
        }
    }
    reset();
}

/// Lo que cuesta cambiar de tema: resolverlo (`theme::switch`) y el
/// cuadro entero que lo sigue, frente a un cuadro sin cambio. En release:
/// `cargo test --release -p tui coste_cambio_tema -- --ignored --nocapture`.
#[test]
#[ignore = "solo las cifras"]
fn coste_cambio_tema() {
    use std::time::Instant;
    let (_, mut app, _engine) = open("themes_cost", Some(SONG));
    install("darkvoid", "");
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(200, 50)).unwrap();
    let mut frame = |app: &mut crate::app::App| {
        terminal.draw(|f| crate::ui::draw(f, app)).unwrap();
    };
    for _ in 0..20 {
        frame(&mut app);
    }
    const N: u32 = 200;
    let t = Instant::now();
    for _ in 0..N {
        frame(&mut app);
    }
    let plain = t.elapsed() / N;
    let names = [
        "sampler",
        "catppuccin-latte",
        "catppuccin-frappe",
        "darkvoid",
    ];
    let t = Instant::now();
    for i in 0..N {
        theme::switch(names[i as usize % names.len()]).unwrap();
    }
    let switch = t.elapsed() / N;
    let t = Instant::now();
    for i in 0..N {
        theme::switch(names[i as usize % names.len()]).unwrap();
        frame(&mut app);
    }
    let both = t.elapsed() / N;
    println!("cuadro 200×50: {plain:?}; resolver el tema: {switch:?}; cambio + cuadro: {both:?}");
    reset();
}
