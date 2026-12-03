//! Tests de los temas: el registro de roles, `sampler` idéntico a lo de
//! antes, los literales de color fuera del módulo y la extensibilidad.

use super::themes::{self, Base, Spec};
use super::*;

/// Lo que pintaba la interfaz antes de los temas globales (el `Theme` de
/// siempre), rol por rol: `sampler` tiene que dar exactamente esto.
const BEFORE: &[(Role, Color)] = &[
    (Role::Accent, Color::Cyan),
    (Role::Dim, Color::DarkGray),
    (Role::Error, Color::Red),
    (Role::ErrorLine, Color::Indexed(52)),
    (Role::Diagnostic, Color::LightRed),
    (Role::Warning, Color::Yellow),
    (Role::Wave, Color::Gray),
    (Role::Slice, Color::Yellow),
    (Role::Playing, Color::Blue),
    (Role::Meter, Color::Green),
    (Role::Gap, Color::Indexed(88)),
    (Role::Suggestion, Color::Indexed(28)),
    (Role::RollTonic, Color::Indexed(238)),
    (Role::RollScale, Color::Indexed(235)),
    (Role::RollOutside, Color::Indexed(203)),
    (Role::RollVariation, Color::Indexed(180)),
    (Role::RollGenerated, Color::Indexed(245)),
    (Role::RollSelection, Color::Indexed(24)),
    (Role::Border, Color::Indexed(240)),
    (Role::BorderFocus, Color::Cyan),
    (Role::Header, Color::Indexed(236)),
    // Lo que era `None` (el acento y el tenue) y los literales de antes.
    (Role::Ruler, Color::Cyan),
    (Role::RulerEmpty, Color::DarkGray),
    (Role::OnAccent, Color::Black),
    (Role::OnPlaying, Color::White),
    (Role::Selection, Color::LightBlue),
    (Role::MeterMid, Color::Yellow),
    (Role::MeterClip, Color::Red),
    (Role::Solo, Color::Yellow),
    (Role::Mute, Color::Red),
    (Role::Recording, Color::Red),
    (Role::Accent2, Color::Yellow),
    (Role::Info, Color::Cyan),
    (Role::Search, Color::Yellow),
    (Role::SlicePlaying, Color::Cyan),
    (Role::SliceGap, Color::DarkGray),
    (Role::SliceOverlap, Color::Yellow),
    (Role::Section, Color::Cyan),
    (Role::SpectrumLow, Color::DarkGray),
    (Role::SpectrumMid, Color::Gray),
    (Role::SpectrumHigh, Color::Cyan),
    (Role::Scope, Color::Cyan),
    (Role::Wheel, Color::Cyan),
    (Role::Bg, Color::Reset),
    (Role::Fg, Color::Reset),
    (Role::BgPanel, Color::Reset),
    (Role::BgPopup, Color::Reset),
];

#[test]
fn sampler_paints_exactly_what_the_interface_painted_before() {
    let theme = Theme::default();
    assert_eq!(theme.name, "sampler");
    for (role, color) in BEFORE {
        assert_eq!(theme.get(*role), *color, "{role:?}");
    }
    // Los mismos en truecolor y en 256 (son colores con nombre y de la
    // paleta de 256).
    for depth in [Depth::TrueColor, Depth::Colors256] {
        let colors = themes::resolve(&themes::SAMPLER, &[], depth);
        for (role, color) in BEFORE {
            assert_eq!(colors.get(*role), *color, "{role:?} {depth:?}");
        }
    }
    // Sin fondo pintado: el de la terminal, como siempre.
    assert!(!theme.fill);
    assert_eq!(theme.base_style(), None);
    // Y el editor con la paleta de siempre.
    assert_eq!(theme.syntax, crate::syntax::SyntaxTheme::default());
}

#[test]
fn every_primary_role_comes_from_the_base_and_rules_look_backwards() {
    let base = themes::SAMPLER.base;
    for (i, role) in Role::ALL.iter().enumerate() {
        assert_eq!(role.index(), i);
        assert_eq!(Role::from_key(role.key()), Some(*role));
        assert!(!role.description().is_empty());
        match role.rule() {
            roles::Rule::Base => assert!(base.get(*role).is_some(), "{role:?}"),
            roles::Rule::Same(other) => assert!(other.index() < i, "{role:?}"),
            roles::Rule::Mix(a, b, pct) => {
                assert!(a.index() < i && b.index() < i && pct <= 100, "{role:?}")
            }
        }
    }
    // Las claves de siempre de `[colores]` siguen valiendo.
    for key in [
        "acento",
        "tenue",
        "error",
        "linea_error",
        "aviso_pasos",
        "aviso",
        "onda",
        "cortes",
        "sonando",
        "nivel",
        "hueco",
        "sugerencia",
        "roll_tonica",
        "roll_escala",
        "roll_fuera",
        "roll_variacion",
        "roll_generado",
        "roll_seleccion",
        "borde",
        "borde_foco",
        "cabecera",
        "regla",
        "regla_vacia",
    ] {
        assert!(Role::from_key(key).is_some(), "{key}");
    }
    let mut keys: Vec<_> = names();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), Role::ALL.len());
}

#[test]
fn a_user_override_reaches_the_roles_that_follow_it() {
    // En `sampler`, la regla del compás sigue al acento (como antes, cuando
    // era `None`), pero el borde con el foco está fijado.
    let colors = themes::resolve(
        &themes::SAMPLER,
        &[(Role::Accent, Color::Rgb(255, 135, 0))],
        Depth::TrueColor,
    );
    assert_eq!(colors.accent, Color::Rgb(255, 135, 0));
    assert_eq!(colors.ruler, Color::Rgb(255, 135, 0));
    assert_eq!(colors.border_focus, Color::Cyan);
    // En 256 colores, degradado.
    let colors = themes::resolve(
        &themes::SAMPLER,
        &[(Role::Accent, Color::Rgb(255, 135, 0))],
        Depth::Colors256,
    );
    assert_eq!(colors.accent, Color::Indexed(208));
}

/// Un tema nuevo, como lo escribiría alguien: una constante con la base y
/// nada más.
const TEST_THEME: Spec = Spec {
    name: "prueba-extensible",
    description: "un tema de prueba",
    light: false,
    base: Base {
        bg: Color::Rgb(0x10, 0x14, 0x20),
        fg: Color::Rgb(0xd8, 0xdc, 0xe8),
        border: Color::Rgb(0x70, 0x78, 0x90),
        accent: Color::Rgb(0x7a, 0xc8, 0xff),
        accent2: Color::Rgb(0xff, 0xc8, 0x7a),
        ok: Color::Rgb(0x8a, 0xe0, 0x8a),
        warning: Color::Rgb(0xff, 0xe0, 0x6a),
        error: Color::Rgb(0xff, 0x80, 0x80),
        info: Color::Rgb(0x9a, 0xb0, 0xff),
        selection: Color::Rgb(0x30, 0x38, 0x50),
        cursor: Color::Rgb(0xff, 0xff, 0xff),
        tracks: [Color::Rgb(0xff, 0x80, 0xc0); HIGHLIGHT_COLORS],
    },
    roles: &[],
    ansi: &[],
    syntax: None,
};

#[test]
fn a_new_theme_is_one_constant_and_one_line_in_the_list() {
    themes::register_for_test(&TEST_THEME);
    // El selector, la configuración y el cambio en vivo lo ven.
    assert!(themes::names().contains(&"prueba-extensible"));
    let config =
        crate::config::Config::parse("[tema]\nnombre = \"prueba-extensible\"\n", true, "c");
    assert!(config.warnings.is_empty(), "{:?}", config.warnings);
    assert_eq!(config.theme.name, "prueba-extensible");
    // Todos los roles con color (los derivados, de la base) y el fondo
    // pintado.
    for role in Role::ALL {
        assert_ne!(config.theme.get(*role), Color::Reset, "{role:?}");
    }
    assert!(config.theme.fill);
    // Con la paleta del editor derivada de sus roles: el fondo del tema y
    // la palabra clave en el acento.
    let keyword = config.theme.syntax.style(script::syntax::Class::Keyword);
    assert_eq!(keyword.fg, Some(Color::Rgb(0x7a, 0xc8, 0xff)));
    assert_eq!(
        config.theme.syntax.base.bg,
        Some(Color::Rgb(0x10, 0x14, 0x20))
    );
    // Cambiar a él en vivo y volver.
    install(Settings {
        name: "sampler".into(),
        ..Settings::default()
    });
    switch("prueba-extensible").unwrap();
    assert_eq!(get().name, "prueba-extensible");
    assert!(switch("no-existe").is_err());
    assert_eq!(get().name, "prueba-extensible");
    switch("sampler").unwrap();
    assert_eq!(get(), Theme::default());
    set(Theme::default());
}

/// Los archivos (o partes) donde puede haber un color escrito a mano: el
/// módulo de temas y los tests.
fn allowed(path: &std::path::Path) -> bool {
    let p = path.to_string_lossy();
    p.ends_with("src/theme.rs")
        || p.contains("src/theme/")
        // Las paletas del editor y sus colores de 16 (parte del módulo de
        // temas: cada tema apunta a una).
        || p.ends_with("src/syntax.rs")
        || p.contains("src/syntax/")
        || p.contains("src/tests/")
        || p.ends_with("src/tests.rs")
}

#[test]
fn no_color_is_written_by_hand_outside_the_theme_module() {
    let names = [
        "Rgb",
        "Indexed",
        "Black",
        "Red",
        "Green",
        "Yellow",
        "Blue",
        "Magenta",
        "Cyan",
        "Gray",
        "DarkGray",
        "LightRed",
        "LightGreen",
        "LightYellow",
        "LightBlue",
        "LightMagenta",
        "LightCyan",
        "White",
    ];
    let methods = [
        "black",
        "red",
        "green",
        "yellow",
        "blue",
        "magenta",
        "cyan",
        "gray",
        "dark_gray",
        "light_red",
        "light_green",
        "light_yellow",
        "light_blue",
        "light_magenta",
        "light_cyan",
        "white",
    ];
    let mut found = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") || allowed(&path) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            // Sin el módulo de tests del final del archivo.
            let code = text.split("#[cfg(test)]\nmod tests").next().unwrap();
            for (n, line) in code.lines().enumerate() {
                let line = line.split("//").next().unwrap();
                let literal = names.iter().any(|c| {
                    line.match_indices(&format!("Color::{c}")).any(|(i, m)| {
                        !line[i + m.len()..]
                            .starts_with(|ch: char| ch.is_alphanumeric() || ch == '_')
                    })
                });
                let method = methods.iter().any(|m| {
                    line.contains(&format!(".{m}()")) || line.contains(&format!(".on_{m}()"))
                });
                if literal || method {
                    found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "colores escritos a mano fuera del módulo de temas (usa un rol de `theme::Role`):\n{}",
        found.join("\n")
    );
}
