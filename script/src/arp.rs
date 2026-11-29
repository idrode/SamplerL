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

/// Lo que dura cada nota dentro de los pasos que le tocan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gate {
    /// Esa parte de sus pasos (de [`MIN_GATE`] a 1), redondeada a pasos
    /// enteros de la rejilla y como poco uno: la rejilla es de semicorcheas.
    Fraction(f32),
    /// Hasta la siguiente, ligada con `/` (el glide del sh101 en `auto`).
    Legato,
}

/// Lo menos que dura una nota (`gate`), como parte de sus pasos.
pub const MIN_GATE: f32 = 0.05;
/// Swing recto y máximo, como `pista:swing` (porcentaje MPC).
pub const STRAIGHT_SWING: f32 = 50.0;
pub const MAX_SWING: f32 = 75.0;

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
    /// Pasos de la rejilla (semicorcheas) por nota.
    pub div: usize,
    pub gate: Gate,
    /// Swing de las notas pares (la 2.ª, la 4.ª...), en porcentaje MPC.
    pub swing: f32,
    /// Qué notas llevan acento, por su posición (se repite).
    pub accent: Option<Vec<bool>>,
    /// Con él, el acento es de volumen: las notas sin acento suenan a este
    /// volumen (`@`) en vez de llevar `!` las que lo tienen.
    pub accent_vol: Option<f32>,
    /// Notas del arpegio que se saltan al empezar (desfase).
    pub start: usize,
    /// Qué notas suenan, por su posición (se repite); las demás son un
    /// silencio que también gasta su nota.
    pub rests: Option<Vec<bool>>,
    /// Sufijos de paso de cada nota (`""`, `"@0.6"`, `"{sub=0.8}"`), por
    /// su posición (se repite).
    pub per_step: Vec<String>,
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
            div: 1,
            gate: Gate::Fraction(1.0),
            swing: STRAIGHT_SWING,
            accent: None,
            accent_vol: None,
            start: 0,
            rests: None,
            per_step: Vec::new(),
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

/// Una marca por posición (`"x . . x"`): `x` (o `!`) sí, `.` no.
pub fn marks(text: &str, who: &str) -> Result<Vec<bool>, String> {
    let marks: Vec<bool> = text
        .split_whitespace()
        .map(|t| match t {
            "x" | "X" | "!" => Ok(true),
            "." => Ok(false),
            other => Err(format!(
                "{who} = \"{text}\": cada posición es x o . (no \"{other}\")"
            )),
        })
        .collect::<Result<_, String>>()?;
    if !(1..=engine::MAX_STEPS).contains(&marks.len()) {
        return Err(format!(
            "{who} = \"{text}\": de 1 a {} posiciones",
            engine::MAX_STEPS
        ));
    }
    Ok(marks)
}

/// Los pasos de una figura de `div` (`"1/16"` es uno; `"1/8"`, dos;
/// `"3/16"`, tres; `"1 compás"`, 16): tiene que caer en la rejilla de
/// semicorcheas, y si no, el error propone la más cercana que cae.
pub fn div_steps(text: &str) -> Result<usize, String> {
    let wrong = || {
        format!(
            "div = \"{text}\": es una figura (\"1/16\", \"1/8\", \"3/16\"), compases (\"1 compás\") o pasos (un número)"
        )
    };
    let steps = match crate::step_fx::dur_text(text).map_err(|_| wrong())? {
        engine::Dur::Note { num, den } if num > 0 && den > 0 => {
            let sixteenths = 16 * num as u32;
            if !sixteenths.is_multiple_of(den as u32) {
                let exact = sixteenths as f64 / den as f64;
                let near = (exact.round() as usize).clamp(1, engine::MAX_STEPS);
                return Err(format!(
                    "div = \"{text}\" no cae en la rejilla de semicorcheas (serían {exact:.2} pasos; \
                     sin tresillos): prueba \"{}\"",
                    figure(near)
                ));
            }
            (sixteenths / den as u32) as usize
        }
        engine::Dur::Bars(n) => 16 * n as usize,
        _ => return Err(wrong()),
    };
    if !(1..=engine::MAX_STEPS).contains(&steps) {
        return Err(format!(
            "div = \"{text}\": de 1 a {} pasos por nota",
            engine::MAX_STEPS
        ));
    }
    Ok(steps)
}

/// `n` semicorcheas como figura reducida (`2` → `"1/8"`, `3` → `"3/16"`).
pub fn figure(n: usize) -> String {
    let mut den = 16;
    let mut num = n;
    while num.is_multiple_of(2) && den > 1 {
        num /= 2;
        den /= 2;
    }
    format!("{num}/{den}")
}

impl Options {
    /// Comprueba los rangos.
    pub fn check(&self) -> Result<(), String> {
        if !(1..=MAX_OCTAVES).contains(&self.oct) {
            return Err(format!("oct = {}: de 1 a {MAX_OCTAVES} octavas", self.oct));
        }
        if !(1..=engine::MAX_STEPS).contains(&self.div) {
            return Err(format!(
                "div = {}: de 1 a {} pasos por nota",
                self.div,
                engine::MAX_STEPS
            ));
        }
        if let Gate::Fraction(g) = self.gate
            && !(MIN_GATE..=1.0).contains(&g)
        {
            return Err(format!("gate = {g}: de {MIN_GATE} a 1, o \"legato\""));
        }
        if !(STRAIGHT_SWING..=MAX_SWING).contains(&self.swing) {
            return Err(format!(
                "swing = {}: de {STRAIGHT_SWING} (recto) a {MAX_SWING}, como pista:swing",
                self.swing
            ));
        }
        if let Some(v) = self.accent_vol
            && !(0.0..=1.0).contains(&v)
        {
            return Err(format!("acento_vol = {v}: de 0 a 1"));
        }
        if self.accent_vol.is_some() && self.accent.is_none() {
            return Err("acento_vol necesita acento (\"x . . x\")".into());
        }
        if self.start > MAX_NOTES * MAX_OCTAVES as usize * 2 {
            return Err(format!(
                "inicio = {}: demasiado (como mucho 256 notas)",
                self.start
            ));
        }
        for suffix in &self.per_step {
            if suffix.contains(char::is_whitespace) {
                return Err(format!(
                    "por_paso: \"{suffix}\" lleva espacios (cada uno es un sufijo de paso: \"@0.6\", \"{{sub=0.8}}\")"
                ));
            }
        }
        Ok(())
    }
}

/// Retraso del swing (en pasos) de una nota par de `steps` pasos: el
/// contratiempo cae en ese porcentaje del par de notas, como en
/// `pista:swing` (allí, de un par de semicorcheas).
fn swing_shift(swing: f32, steps: usize) -> (usize, f32) {
    let delay = (2.0 * swing / 100.0 - 1.0).max(0.0) * steps as f32;
    let whole = delay.floor();
    let frac = delay - whole;
    if frac > engine::MAX_DELAY {
        (whole as usize + 1, 0.0)
    } else {
        (whole as usize, frac)
    }
}

/// El arpegio sobre `length` pasos de la rejilla (o los de `largo`): cada
/// nota en sus `div` pasos, desde su inicio (con el swing, las pares más
/// tarde: pasos enteros y lo que quede como retraso del paso), sonando lo
/// que diga `gate` (`_` para alargarla) o ligada a la siguiente (`/`); el
/// ciclo se repite y lo que no cabe se corta.
pub fn expand(notes: &[i32], o: &Options, length: usize) -> Result<Expanded, String> {
    o.check()?;
    let length = o.length.unwrap_or(length);
    if !(1..=engine::MAX_STEPS).contains(&length) {
        return Err(format!(
            "largo = {length}: el patrón va de 1 a {} pasos",
            engine::MAX_STEPS
        ));
    }
    let s = o.div;
    let slots = length.div_ceil(s);
    let all = stream(notes, o, o.start + slots)?;
    let played = &all[o.start..];
    let at = |pos: usize, list: &Option<Vec<bool>>| list.as_ref().map(|l| l[pos % l.len()]);
    // Dónde empieza cada nota (y su retraso), y si suena.
    let starts: Vec<(usize, f32)> = (0..slots)
        .map(|k| {
            let (shift, frac) = if k % 2 == 1 {
                swing_shift(o.swing, s)
            } else {
                (0, 0.0)
            };
            (k * s + shift, frac)
        })
        .collect();
    let sounds = |k: usize| at(k, &o.rests).unwrap_or(true) && starts[k].0 < length;
    let mut tokens = vec![".".to_string(); length];
    let mut delays = vec![0.0f32; length];
    for k in 0..slots {
        if !sounds(k) {
            continue;
        }
        let (q, frac) = starts[k];
        let next = starts.get(k + 1).map_or(length, |n| n.0).min(length);
        let room = next - q;
        let held = match o.gate {
            Gate::Legato => room,
            Gate::Fraction(g) => ((g * s as f32).round() as usize).clamp(1, room),
        };
        let mut token = melody_note(played[k]);
        if let Some(accented) = at(k, &o.accent) {
            match o.accent_vol {
                None if accented => token.push('!'),
                Some(vol) if !accented => token.push_str(&format!("@{vol}")),
                _ => {}
            }
        }
        if o.gate == Gate::Legato && k > 0 && sounds(k - 1) {
            token.push('/');
        }
        if !o.per_step.is_empty() {
            token.push_str(&o.per_step[k % o.per_step.len()]);
        }
        tokens[q] = token;
        for t in &mut tokens[q + 1..q + held] {
            *t = engine::notation::HOLD.to_string();
        }
        delays[q] = frac;
    }
    let out = Expanded { tokens, delays };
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

    fn up(f: impl FnOnce(&mut Options)) -> Options {
        let mut o = Options {
            mode: Mode::Up,
            ..Options::default()
        };
        f(&mut o);
        o
    }

    #[test]
    fn div_spreads_the_notes_on_the_grid() {
        assert_eq!(div_steps("1/16").unwrap(), 1);
        assert_eq!(div_steps("1/8").unwrap(), 2);
        assert_eq!(div_steps("3/16").unwrap(), 3);
        assert_eq!(div_steps("1/4").unwrap(), 4);
        assert_eq!(div_steps("1 compás").unwrap(), 16);
        let e = div_steps("1/12").unwrap_err();
        assert!(
            e.contains("sin tresillos") && e.contains("prueba \"1/16\""),
            "{e}"
        );
        let e = div_steps("1/6").unwrap_err();
        assert!(e.contains("prueba \"3/16\""), "{e}");
        let e = div_steps("1/24").unwrap_err();
        assert!(e.contains("prueba \"1/16\""), "{e}");
        assert!(div_steps("5 compases").unwrap_err().contains("de 1 a 64"));
        assert!(div_steps("rápido").is_err());
        let e = expand(&CM, &up(|o| o.div = 2), 16).unwrap();
        assert_eq!(e.text(), "c3 _ d#3 _  g3 _ c3 _  d#3 _ g3 _  c3 _ d#3 _");
        let e = expand(&CM, &up(|o| o.div = 3), 8).unwrap();
        assert_eq!(e.text(), "c3 _ _ d#3  _ _ g3 _");
    }

    #[test]
    fn gate_and_legato_in_the_notation() {
        let e = expand(&CM, &up(|o| (o.div, o.gate) = (4, Gate::Fraction(0.5))), 8).unwrap();
        assert_eq!(e.text(), "c3 _ . .  d#3 _ . .");
        let e = expand(&CM, &up(|o| (o.div, o.gate) = (4, Gate::Fraction(0.05))), 8).unwrap();
        assert_eq!(e.text(), "c3 . . .  d#3 . . .", "como poco un paso");
        let e = expand(&CM, &up(|o| (o.div, o.gate) = (2, Gate::Legato)), 8).unwrap();
        assert_eq!(e.text(), "c3 _ d#3/ _  g3/ _ c3/ _");
        // Con `div` 1, un gate corto no cabe en la rejilla: un paso.
        let e = expand(&CM, &up(|o| o.gate = Gate::Fraction(0.3)), 4).unwrap();
        assert_eq!(e.text(), "c3 d#3 g3 c3");
        // Tras un silencio no se liga.
        let e = expand(
            &CM,
            &up(|o| {
                o.gate = Gate::Legato;
                o.rests = Some(vec![true, false, true]);
            }),
            6,
        )
        .unwrap();
        assert_eq!(e.text(), "c3 . g3 c3/  . g3");
    }

    #[test]
    fn swing_moves_exactly_the_even_notes() {
        // Semicorcheas: el retraso de pista:swing en las pares.
        let e = expand(&CM, &up(|o| o.swing = 62.0), 8).unwrap();
        assert_eq!(e.text(), "c3 d#3 g3 c3  d#3 g3 c3 d#3");
        for (i, d) in e.delays.iter().enumerate() {
            let want = if i % 2 == 1 { 0.24 } else { 0.0 };
            assert!((d - want).abs() < 1e-6, "paso {i}: {d}");
        }
        // Corcheas al 75 %: la par cae un paso entero más tarde.
        let e = expand(&CM, &up(|o| (o.div, o.swing) = (2, 75.0)), 8).unwrap();
        assert_eq!(e.text(), "c3 _ . d#3  g3 _ . c3");
        assert!(e.delays.iter().all(|&d| d == 0.0));
        // Al 66 %: 1,28 pasos, uno entero y 0,28 de retraso.
        let e = expand(&CM, &up(|o| (o.div, o.swing) = (4, 66.0)), 8).unwrap();
        assert_eq!(e.text(), "c3 _ _ _  . d#3 _ _");
        assert!((e.delays[5] - 0.28).abs() < 1e-5, "{:?}", e.delays);
        // Recto: nada se mueve.
        let e = expand(&CM, &up(|_| {}), 8).unwrap();
        assert!(e.delays.iter().all(|&d| d == 0.0));
    }

    #[test]
    fn accents_rests_start_and_per_step_fall_where_asked() {
        let e = expand(
            &CM,
            &up(|o| o.accent = Some(marks("x . . x", "acento").unwrap())),
            8,
        )
        .unwrap();
        assert_eq!(e.text(), "c3! d#3 g3 c3!  d#3! g3 c3 d#3!");
        let e = expand(
            &CM,
            &up(|o| {
                o.accent = Some(vec![true, false]);
                o.accent_vol = Some(0.6);
            }),
            4,
        )
        .unwrap();
        assert_eq!(e.text(), "c3 d#3@0.6 g3 c3@0.6");
        let e = expand(
            &CM,
            &up(|o| o.rests = Some(marks("x x . x", "silencios").unwrap())),
            8,
        )
        .unwrap();
        assert_eq!(
            e.text(),
            "c3 d#3 . c3  d#3 g3 . d#3",
            "el silencio gasta su nota"
        );
        let e = expand(&CM, &up(|o| o.start = 1), 4).unwrap();
        assert_eq!(e.text(), "d#3 g3 c3 d#3");
        let e = expand(
            &CM,
            &up(|o| o.per_step = vec![String::new(), "@0.5".into()]),
            4,
        )
        .unwrap();
        assert_eq!(e.text(), "c3 d#3@0.5 g3 c3@0.5");
        assert!(marks("x o", "acento").unwrap_err().contains("x o ."));
    }

    #[test]
    fn the_length_is_what_was_asked() {
        for length in [1, 5, 16, 17, 32, 64] {
            for div in [1, 2, 3, 4] {
                let e = expand(&CM, &up(|o| o.div = div), length).unwrap();
                assert_eq!(e.tokens.len(), length);
                assert_eq!(engine::notation::step_texts(&e.text()).len(), length);
            }
        }
        let e = expand(&CM, &up(|o| o.length = Some(32)), 16).unwrap();
        assert_eq!(e.tokens.len(), 32, "largo manda sobre la pista");
        assert!(
            expand(&CM, &up(|o| o.length = Some(65)), 16)
                .unwrap_err()
                .contains("de 1 a 64")
        );
        assert!(
            expand(&CM, &up(|o| o.oct = 5), 16)
                .unwrap_err()
                .contains("de 1 a 4")
        );
        assert!(expand(&CM, &up(|o| o.gate = Gate::Fraction(0.0)), 16).is_err());
        assert!(expand(&CM, &up(|o| o.swing = 80.0), 16).is_err());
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
