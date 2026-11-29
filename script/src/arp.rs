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

/// En qué orden se tocan las notas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// En el orden de la entrada.
    Order,
}

/// Los modos por su nombre en el script.
pub const MODES: &[(&str, Mode)] = &[("orden", Mode::Order)];

impl Mode {
    pub fn from_name(name: &str) -> Option<Mode> {
        MODES.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
    }
}

/// Cómo se reparten las octavas (`oct` > 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctMode {
    /// El ciclo entero en cada octava, una tras otra (`"ciclo"`).
    Cycle,
}

/// Lo que se puede pedir (los valores ya validados).
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub mode: Mode,
    /// Octavas que recorre (1 a [`MAX_OCTAVES`]).
    pub oct: u8,
    pub oct_mode: OctMode,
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
/// octavas.
pub fn cycle(notes: &[i32], o: &Options, _rng: &mut Option<Rng>) -> Result<Vec<i32>, String> {
    check_input(notes)?;
    let mut out = Vec::with_capacity(notes.len() * o.oct as usize);
    for octave in 0..o.oct as i32 {
        out.extend(notes.iter().map(|n| n + 12 * octave));
    }
    if let Some(&top) = out.iter().find(|&&n| n > 127) {
        return Err(format!(
            "con oct = {} la nota {} se sale de MIDI (hasta 127, G9)",
            o.oct,
            patterns::note_name(top)
        ));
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
    let mut rng = None;
    let cycle = cycle(notes, o, &mut rng)?;
    let tokens: Vec<String> = (0..length)
        .map(|k| melody_note(cycle[k % cycle.len()]))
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
