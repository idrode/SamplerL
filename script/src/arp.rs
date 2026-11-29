//! `arp(entrada, opciones)`: un arpegiador que se calcula al cargar el
//! script. Convierte una lista de notas en un patrón de `melody` (texto en
//! mini-notación, más el retraso del swing de cada paso), de forma pura y
//! determinista: la misma entrada da siempre la misma salida, sin estado
//! global ni azar salvo `modo = "azar"` con su `semilla`.
//!
//! No tiene gramática propia: las notas se leen con el lector de `melody`
//! ([`patterns::read_note`]) y lo que devuelve se vuelve a leer con
//! [`patterns::notes`] al usarlo, como si se hubiera escrito a mano.

use crate::patterns::{self, Rng};

/// Notas de la entrada como mucho.
pub const MAX_NOTES: usize = 32;
/// Octavas que recorre como mucho.
pub const MAX_OCTAVES: u8 = 4;

/// En qué orden se tocan las notas. Todos salvo `Order` y `Random` ordenan
/// antes la entrada de grave a agudo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// De grave a agudo.
    Up,
    /// De agudo a grave.
    Down,
    /// Sube y baja repitiendo los extremos (`c e g g e c`).
    UpDown,
    /// Sube y baja sin repetirlos (`c e g e`).
    UpDownOnce,
    /// Baja y sube repitiendo los extremos (`g e c c e g`).
    DownUp,
    /// Baja y sube sin repetirlos (`g e c e`).
    DownUpOnce,
    /// En el orden de la entrada.
    Order,
    /// De los extremos al centro (`c g e`, `c b e g`...).
    Converge,
    /// Del centro a los extremos: `converge` al revés.
    Diverge,
    /// Cada ciclo, las mismas notas en otro orden (con su semilla).
    Random,
}

/// Los modos por su nombre en el script.
pub const MODES: &[(&str, Mode)] = &[
    ("sube", Mode::Up),
    ("baja", Mode::Down),
    ("sube_baja", Mode::UpDown),
    ("sube_baja_sin", Mode::UpDownOnce),
    ("baja_sube", Mode::DownUp),
    ("baja_sube_sin", Mode::DownUpOnce),
    ("orden", Mode::Order),
    ("converge", Mode::Converge),
    ("diverge", Mode::Diverge),
    ("azar", Mode::Random),
];

impl Mode {
    pub fn from_name(name: &str) -> Option<Mode> {
        MODES.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
    }
}

/// Cómo se reparten las octavas (`oct` > 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctMode {
    /// El ciclo entero en cada octava, una tras otra (`"ciclo"`: `c3 e3 g3
    /// c4 e4 g4`).
    Cycle,
    /// Cada nota en todas sus octavas antes de la siguiente (`"nota"`: `c3
    /// c4 e3 e4 g3 g4`).
    Note,
}

/// Los repartos por su nombre en el script.
pub const OCT_MODES: &[(&str, OctMode)] = &[("ciclo", OctMode::Cycle), ("nota", OctMode::Note)];

impl OctMode {
    pub fn from_name(name: &str) -> Option<OctMode> {
        OCT_MODES.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
    }
}

/// Lo que se puede pedir (los valores ya validados).
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub mode: Mode,
    /// Octavas que recorre (1 a [`MAX_OCTAVES`]).
    pub oct: u8,
    pub oct_mode: OctMode,
    /// Quitar las notas repetidas de la entrada (se queda la primera).
    pub unique: bool,
    /// La semilla de `azar` (obligatoria con él).
    pub seed: Option<u64>,
    /// Pasos de la rejilla del patrón (semicorcheas): `None`, los de la
    /// pista donde se use.
    pub length: Option<usize>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mode: Mode::Order,
            oct: 1,
            oct_mode: OctMode::Cycle,
            unique: false,
            seed: None,
            length: None,
        }
    }
}

/// Lo que sale: un paso de `melody` por paso de la rejilla y el retraso de
/// cada uno (en pasos, como el del swing).
#[derive(Debug, Clone, PartialEq)]
pub struct Expanded {
    pub tokens: Vec<String>,
    pub delays: Vec<f32>,
}

impl Expanded {
    /// El texto para `melody`, agrupado por tiempos.
    pub fn text(&self) -> String {
        patterns::format(&self.tokens)
    }
}

/// Una nota con su octava (`"c3"`, `"eb3"`, `"F#2"`), como en `melody`.
pub fn note(name: &str) -> Result<i32, String> {
    match patterns::read_note(name) {
        Some((class, Some(octave), "")) => {
            let midi = 12 * (octave + 1) + class;
            if (0..=127).contains(&midi) {
                Ok(midi)
            } else {
                Err(format!("\"{name}\" se sale de MIDI (0 a 127)"))
            }
        }
        Some((_, None, "")) => Err(format!(
            "\"{name}\" necesita su octava (\"{name}3\"): el arpegio no sabe la raíz de la pista"
        )),
        _ => Err(format!(
            "\"{name}\" no es una nota con octava (c3, eb3, f#2...)"
        )),
    }
}

/// Las notas de una cadena (`"c3 eb3 g3"` o `"c3+eb3+g3"`).
pub fn notes_of(text: &str) -> Result<Vec<i32>, String> {
    text.split(|c: char| c.is_whitespace() || c == '+')
        .filter(|t| !t.is_empty())
        .map(note)
        .collect()
}

/// Comprueba la entrada: ni vacía ni de más de [`MAX_NOTES`].
pub fn check_input(notes: &[i32]) -> Result<(), String> {
    if notes.is_empty() {
        return Err("la entrada no tiene notas".into());
    }
    if notes.len() > MAX_NOTES {
        return Err(format!(
            "la entrada tiene {} notas (como mucho {MAX_NOTES})",
            notes.len()
        ));
    }
    Ok(())
}

/// Un ciclo del arpegio: las notas en el orden en que suenan, con sus
/// octavas. Con `azar`, cada llamada (con el mismo generador) da el ciclo
/// siguiente.
pub fn cycle(notes: &[i32], o: &Options, rng: &mut Option<Rng>) -> Result<Vec<i32>, String> {
    check_input(notes)?;
    let mut base: Vec<i32> = Vec::with_capacity(notes.len());
    for &n in notes {
        if !(o.unique && base.contains(&n)) {
            base.push(n);
        }
    }
    if !matches!(o.mode, Mode::Order | Mode::Random) {
        // Estable: las repetidas siguen juntas.
        base.sort();
    }
    let octaves = o.oct as i32;
    let mut all = Vec::with_capacity(base.len() * octaves as usize);
    match o.oct_mode {
        OctMode::Cycle => {
            for octave in 0..octaves {
                all.extend(base.iter().map(|n| n + 12 * octave));
            }
        }
        OctMode::Note => {
            for &n in &base {
                all.extend((0..octaves).map(|octave| n + 12 * octave));
            }
        }
    }
    if let Some(&top) = all.iter().find(|&&n| n > 127) {
        return Err(format!(
            "con oct = {} la nota {} se sale de MIDI (hasta 127, G9)",
            o.oct,
            patterns::note_name(top)
        ));
    }
    let reversed = || all.iter().rev().copied();
    let inner = |v: &[i32]| -> Vec<i32> {
        if v.len() > 2 {
            v[1..v.len() - 1].to_vec()
        } else {
            Vec::new()
        }
    };
    let converge = || {
        let (mut lo, mut hi) = (0usize, all.len());
        let mut out = Vec::with_capacity(all.len());
        while lo < hi {
            out.push(all[lo]);
            lo += 1;
            if lo < hi {
                hi -= 1;
                out.push(all[hi]);
            }
        }
        out
    };
    Ok(match o.mode {
        Mode::Up | Mode::Order => all,
        Mode::Down => reversed().collect(),
        Mode::UpDown => all.iter().copied().chain(reversed()).collect(),
        Mode::UpDownOnce => {
            let down: Vec<i32> = reversed().collect();
            all.iter().copied().chain(inner(&down)).collect()
        }
        Mode::DownUp => reversed().chain(all.iter().copied()).collect(),
        Mode::DownUpOnce => reversed().chain(inner(&all)).collect(),
        Mode::Converge => converge(),
        Mode::Diverge => converge().into_iter().rev().collect(),
        Mode::Random => {
            let rng = rng
                .as_mut()
                .ok_or("modo = \"azar\" necesita su semilla (semilla = 7): sin ella no se sabría qué va a sonar")?;
            // Fisher-Yates con el generador local.
            for i in (1..all.len()).rev() {
                let j = (rng.next_f64() * (i + 1) as f64) as usize;
                all.swap(i, j.min(i));
            }
            all
        }
    })
}

/// Las primeras `count` notas del arpegio: los ciclos uno tras otro (con
/// `azar`, cada uno barajado de nuevo).
pub fn stream(notes: &[i32], o: &Options, count: usize) -> Result<Vec<i32>, String> {
    let mut rng = match (o.mode, o.seed) {
        (Mode::Random, Some(seed)) => Some(Rng::new(seed)),
        _ => None,
    };
    let mut out = Vec::with_capacity(count);
    while out.len() < count {
        let one = cycle(notes, o, &mut rng)?;
        let need = count - out.len();
        out.extend(one.into_iter().take(need));
    }
    Ok(out)
}

/// La nota MIDI como la lee `melody` (`c3`, `d#3`).
pub fn melody_note(midi: i32) -> String {
    patterns::note_name(midi).to_ascii_lowercase()
}

/// El arpegio en `length` pasos: una nota por paso, el ciclo repetido
/// hasta llenarlos.
pub fn expand(notes: &[i32], o: &Options, length: usize) -> Result<Expanded, String> {
    let length = o.length.unwrap_or(length);
    if !(1..=engine::MAX_STEPS).contains(&length) {
        return Err(format!(
            "largo = {length}: el patrón va de 1 a {} pasos",
            engine::MAX_STEPS
        ));
    }
    let tokens: Vec<String> = stream(notes, o, length)?
        .into_iter()
        .map(melody_note)
        .collect();
    let out = Expanded {
        delays: vec![0.0; tokens.len()],
        tokens,
    };
    engine::notation::check_length(&out.text()).map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CM: [i32; 3] = [48, 51, 55];

    #[test]
    fn notes_are_read_like_melody() {
        assert_eq!(notes_of("c3 eb3 g3").unwrap(), CM);
        assert_eq!(notes_of("c3+eb3+g3").unwrap(), CM);
        assert_eq!(notes_of("C3  D#3\tG3").unwrap(), CM);
        assert_eq!(note("c-1").unwrap(), 0);
        assert_eq!(note("g9").unwrap(), 127);
        assert!(note("g#9").unwrap_err().contains("se sale de MIDI"));
        assert!(note("c").unwrap_err().contains("necesita su octava"));
        assert!(note("h3").unwrap_err().contains("no es una nota"));
        assert!(note("c3!").unwrap_err().contains("no es una nota"));
    }

    #[test]
    fn the_output_reads_back_as_the_same_notes() {
        for midi in 0..=127 {
            assert_eq!(note(&melody_note(midi)).unwrap(), midi);
        }
    }

    fn names(notes: &[i32]) -> String {
        notes
            .iter()
            .map(|&n| melody_note(n))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn one_cycle(mode: &str, oct: u8, oct_mode: OctMode, input: &[i32]) -> String {
        let o = Options {
            mode: Mode::from_name(mode).unwrap(),
            oct,
            oct_mode,
            seed: Some(7),
            ..Options::default()
        };
        names(&cycle(input, &o, &mut Some(Rng::new(7))).unwrap())
    }

    #[test]
    fn every_mode_gives_its_exact_sequence() {
        let c = OctMode::Cycle;
        // Desordenada a propósito: todos menos `orden` la ordenan.
        let input = [55, 48, 51];
        for (mode, one, two) in [
            ("sube", "c3 d#3 g3", "c3 d#3 g3 c4 d#4 g4"),
            ("baja", "g3 d#3 c3", "g4 d#4 c4 g3 d#3 c3"),
            (
                "sube_baja",
                "c3 d#3 g3 g3 d#3 c3",
                "c3 d#3 g3 c4 d#4 g4 g4 d#4 c4 g3 d#3 c3",
            ),
            (
                "sube_baja_sin",
                "c3 d#3 g3 d#3",
                "c3 d#3 g3 c4 d#4 g4 d#4 c4 g3 d#3",
            ),
            (
                "baja_sube",
                "g3 d#3 c3 c3 d#3 g3",
                "g4 d#4 c4 g3 d#3 c3 c3 d#3 g3 c4 d#4 g4",
            ),
            (
                "baja_sube_sin",
                "g3 d#3 c3 d#3",
                "g4 d#4 c4 g3 d#3 c3 d#3 g3 c4 d#4",
            ),
            ("orden", "g3 c3 d#3", "g3 c3 d#3 g4 c4 d#4"),
            ("converge", "c3 g3 d#3", "c3 g4 d#3 d#4 g3 c4"),
            ("diverge", "d#3 g3 c3", "c4 g3 d#4 d#3 g4 c3"),
        ] {
            assert_eq!(one_cycle(mode, 1, c, &input), one, "{mode}, oct 1");
            assert_eq!(one_cycle(mode, 2, c, &input), two, "{mode}, oct 2");
        }
        assert_eq!(
            one_cycle("sube", 2, OctMode::Note, &input),
            "c3 c4 d#3 d#4 g3 g4"
        );
        assert_eq!(
            one_cycle("baja", 3, OctMode::Note, &[48, 55]),
            "g5 g4 g3 c5 c4 c3"
        );
        // Cuatro notas: converge alterna los extremos hacia el centro.
        assert_eq!(
            one_cycle("converge", 1, c, &[48, 52, 55, 59]),
            "c3 b3 e3 g3"
        );
        assert_eq!(one_cycle("diverge", 1, c, &[48, 52, 55, 59]), "g3 e3 b3 c3");
    }

    #[test]
    fn one_note_and_two_notes_and_duplicates() {
        let c = OctMode::Cycle;
        for (mode, _) in MODES {
            let one = one_cycle(mode, 1, c, &[48]);
            assert!(one.split(' ').all(|n| n == "c3"), "{mode}: {one}");
        }
        assert_eq!(one_cycle("sube_baja_sin", 1, c, &[48, 55]), "c3 g3");
        assert_eq!(one_cycle("sube_baja", 1, c, &[48, 55]), "c3 g3 g3 c3");
        // Repetidas: se conservan salvo con `unicas`.
        assert_eq!(one_cycle("orden", 1, c, &[48, 55, 48]), "c3 g3 c3");
        assert_eq!(one_cycle("sube", 1, c, &[55, 48, 55]), "c3 g3 g3");
        let o = Options {
            mode: Mode::Up,
            unique: true,
            ..Options::default()
        };
        assert_eq!(
            names(&cycle(&[55, 48, 55], &o, &mut None).unwrap()),
            "c3 g3"
        );
    }

    #[test]
    fn random_needs_its_seed_and_is_always_the_same_with_it() {
        let o = Options {
            mode: Mode::Random,
            ..Options::default()
        };
        assert!(
            stream(&CM, &o, 8)
                .unwrap_err()
                .contains("necesita su semilla")
        );
        let seeded = |seed| Options {
            seed: Some(seed),
            ..o.clone()
        };
        let first = stream(&[48, 50, 52, 53, 55, 57, 59], &seeded(7), 64).unwrap();
        for _ in 0..1000 {
            assert_eq!(
                stream(&[48, 50, 52, 53, 55, 57, 59], &seeded(7), 64).unwrap(),
                first
            );
        }
        // Cada ciclo es una permutación de la entrada, distinto del anterior.
        let mut a = first[..7].to_vec();
        a.sort();
        assert_eq!(a, [48, 50, 52, 53, 55, 57, 59]);
        assert_ne!(first[..7], first[7..14]);
        assert_ne!(
            stream(&[48, 50, 52, 53, 55, 57, 59], &seeded(8), 64).unwrap(),
            first
        );
    }

    #[test]
    fn every_mode_is_deterministic() {
        for (mode, m) in MODES {
            let o = Options {
                mode: *m,
                oct: 3,
                seed: Some(1),
                ..Options::default()
            };
            let first = expand(&CM, &o, 64).unwrap();
            for _ in 0..1000 {
                assert_eq!(expand(&CM, &o, 64).unwrap(), first, "{mode}");
            }
        }
    }

    #[test]
    fn order_repeats_the_input_to_fill_the_pattern() {
        let e = expand(&CM, &Options::default(), 8).unwrap();
        assert_eq!(e.text(), "c3 d#3 g3 c3  d#3 g3 c3 d#3");
        let two = Options {
            oct: 2,
            ..Options::default()
        };
        let e = expand(&CM, &two, 6).unwrap();
        assert_eq!(e.text(), "c3 d#3 g3 c4  d#4 g4");
        assert!(check_input(&[]).is_err());
        assert!(check_input(&[60; 33]).is_err());
        let high = Options {
            oct: 4,
            ..Options::default()
        };
        assert!(
            expand(&[120], &high, 4)
                .unwrap_err()
                .contains("se sale de MIDI")
        );
    }
}
