//! Resaltado de sintaxis del editor: un lector de Lua por líneas, tolerante
//! a lo que está a medio escribir, que dice qué es cada trozo de una línea
//! ([`Class`]) para pintarlo con la paleta.
//!
//! Se lee línea a línea con un estado pequeño que pasa de una a la
//! siguiente ([`State`]: dentro de una cadena larga o de un comentario de
//! bloque, los corchetes abiertos y si la línea anterior dejó a medias una
//! llamada a `steps`/`melody`). Así el editor puede guardar el resultado de
//! cada línea y volver a leer solo desde la que cambia hasta que el estado
//! coincide con el que ya tenía (ver la caché en `tui/src/syntax.rs`).
//!
//! Qué es una función o un parámetro de la API lo dice el registro
//! ([`crate::api`]); qué es cada trozo de la notación dentro de una cadena
//! de `steps("...")` o `melody("...")`, el mismo lector de la notación que
//! usa la carga ([`engine::notation`] y [`crate::patterns::note_step`]): un
//! paso que no se lee se pinta como el resto de la cadena.
//!
//! Nunca ejecuta nada, nunca entra en pánico y su trabajo por línea está
//! acotado: de una línea se leen como mucho [`MAX_COLS`] caracteres (lo que
//! sigue queda sin color, y un comentario o una cadena larga que se abra
//! más allá no se ve).

use std::collections::HashSet;
use std::ops::Range;
use std::sync::OnceLock;

use crate::api::{self, Receiver};

/// Caracteres que se leen de una línea como mucho.
pub const MAX_COLS: usize = 4096;

/// Qué es un trozo del código.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    /// `local`, `function`, `if`, `end`, `and`...
    Keyword,
    /// `true`, `false` y `nil`.
    Constant,
    Comment,
    String,
    Number,
    /// Aritméticos, comparación, `..`, `#`, `=`.
    Operator,
    /// `,` `;` `.` `:`.
    Separator,
    /// Paréntesis, corchetes y llaves.
    Bracket,
    /// Una función o un método que el registro de la API conoce.
    Api,
    /// Una llamada a otra función (del usuario).
    Function,
    /// La librería de Lua: `print`, `pairs`, `math`, `string.format`...
    Builtin,
    /// La clave de una tabla de opciones que el registro conoce.
    Param,
    /// Otra clave de una tabla.
    Key,
    /// Un nombre que se define: tras `local`, `function`, `for` y los
    /// parámetros de una función.
    Definition,
    /// Cualquier otro nombre.
    Variable,
    /// Notación: una nota o un grado (`c3`, `eb2`, `5`).
    Note,
    /// Notación: silencio (`.`).
    Rest,
    /// Notación: accent (`!`).
    Accent,
    /// Notación: slide (`/`) y alargar el golpe (`_`).
    Legato,
    /// Notación: el corte (`3`, `x`, una etiqueta).
    Slice,
    /// Notación: efectos del paso entre llaves (`{lp=800}`).
    StepFx,
    /// Notación: los demás sufijos (`'`, `^7`, `@0.5`, `r4`, `~800`, `+`).
    Modifier,
    /// Lo que Lua no entiende: un número mal escrito o un carácter suelto.
    Invalid,
}

impl Class {
    pub const ALL: [Class; 23] = [
        Class::Keyword,
        Class::Constant,
        Class::Comment,
        Class::String,
        Class::Number,
        Class::Operator,
        Class::Separator,
        Class::Bracket,
        Class::Api,
        Class::Function,
        Class::Builtin,
        Class::Param,
        Class::Key,
        Class::Definition,
        Class::Variable,
        Class::Note,
        Class::Rest,
        Class::Accent,
        Class::Legato,
        Class::Slice,
        Class::StepFx,
        Class::Modifier,
        Class::Invalid,
    ];

    /// Su posición en [`Class::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// Su clave en `[colores.sintaxis]`.
    pub fn key(self) -> &'static str {
        match self {
            Class::Keyword => "palabra_clave",
            Class::Constant => "constante",
            Class::Comment => "comentario",
            Class::String => "cadena",
            Class::Number => "numero",
            Class::Operator => "operador",
            Class::Separator => "separador",
            Class::Bracket => "delimitador",
            Class::Api => "funcion_api",
            Class::Function => "funcion",
            Class::Builtin => "biblioteca",
            Class::Param => "parametro",
            Class::Key => "clave",
            Class::Definition => "definicion",
            Class::Variable => "variable",
            Class::Note => "nota",
            Class::Rest => "silencio",
            Class::Accent => "acento",
            Class::Legato => "legato",
            Class::Slice => "corte",
            Class::StepFx => "efecto_paso",
            Class::Modifier => "modificador",
            Class::Invalid => "invalido",
        }
    }

    /// Qué es (para la guía), con un ejemplo.
    pub fn description(self) -> &'static str {
        match self {
            Class::Keyword => {
                "palabras clave: `local`, `function`, `if`, `for`, `return`, `end`, `and`…"
            }
            Class::Constant => "`true`, `false` y `nil`",
            Class::Comment => {
                "comentarios: `-- …` y `--[[ … ]]` (también con niveles, `--[==[ … ]==]`)"
            }
            Class::String => {
                "cadenas: `\"…\"`, `'…'` y `[[ … ]]` (que pueden ocupar varias líneas)"
            }
            Class::Number => "números: `120`, `0.5`, `1e-3`, `0xff`",
            Class::Operator => "operadores: `+ - * / % ^ # == ~= <= >= .. =`…",
            Class::Separator => "separadores: `, ; . :`",
            Class::Bracket => "paréntesis, corchetes y llaves",
            Class::Api => {
                "funciones y métodos de la API (`track`, `:steps`, `:fx`, `sh101`…), según el registro"
            }
            Class::Function => "llamadas a otras funciones (las tuyas)",
            Class::Builtin => "la librería de Lua: `print`, `pairs`, `math`, `string.format`…",
            Class::Param => {
                "claves de las tablas de opciones que el registro conoce (`cutoff = 800`)"
            }
            Class::Key => "otras claves de una tabla",
            Class::Definition => {
                "nombres que se definen: tras `local`, `function` y `for`, y los parámetros"
            }
            Class::Variable => "los demás nombres (sin color en las paletas incluidas)",
            Class::Note => "notación: notas y grados (`c3`, `eb2`, `5`)",
            Class::Rest => "notación: silencio (`.`)",
            Class::Accent => "notación: accent (`!`)",
            Class::Legato => "notación: slide (`/`) y alargar el golpe (`_`)",
            Class::Slice => "notación: el corte (`3`, `x`, una etiqueta)",
            Class::StepFx => "notación: efectos del paso entre llaves (`{lp=800}`)",
            Class::Modifier => {
                "notación: los demás sufijos (`'`, `^7`, `@0.5`, `r4`, `~800`) y el `+` de los acordes"
            }
            Class::Invalid => {
                "lo que Lua no entiende: un número mal escrito (`3..4`) o un carácter suelto (`$`)"
            }
        }
    }
}

/// Un trozo de una línea: columnas en caracteres.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub cols: Range<usize>,
    pub class: Class,
}

/// Lo que sigue abierto al final de una línea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Long {
    #[default]
    None,
    /// Cadena larga `[==[`, con su nivel (los `=`).
    String(u16),
    /// Comentario de bloque `--[==[`, con su nivel.
    Comment(u16),
    /// Cadena entre comillas que sigue en la línea siguiente porque acaba
    /// en `\` (la comilla).
    Quoted(char),
}

/// Qué notación lleva una cadena.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Notation {
    /// La de `steps("...")` (y `rotate`, `mutate`...).
    Steps,
    /// La de `melody("...")` (y `arp`): notas, grados y acordes.
    Melody,
}

/// Una llamada a `steps`/`melody` que la línea dejó a medias.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Pending {
    #[default]
    None,
    /// El nombre, sin el paréntesis.
    Callee(Notation),
    /// El nombre y el paréntesis.
    Open(Notation),
}

/// Los corchetes abiertos: hasta [`BRACKET_KINDS`] con su tipo (dos bits
/// cada uno) y, más allá, solo cuántos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Brackets {
    kinds: u32,
    depth: u16,
}

const BRACKET_KINDS: u16 = 16;

impl Brackets {
    fn push(&mut self, c: char) {
        let kind = match c {
            '(' => 1,
            '[' => 2,
            _ => 3,
        };
        if self.depth < BRACKET_KINDS {
            let shift = 2 * self.depth as u32;
            self.kinds = (self.kinds & !(3 << shift)) | (kind << shift);
        }
        self.depth = self.depth.saturating_add(1);
    }

    fn pop(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// El último abierto, si se sabe.
    fn top(&self) -> Option<char> {
        if self.depth == 0 || self.depth > BRACKET_KINDS {
            return None;
        }
        match (self.kinds >> (2 * (self.depth as u32 - 1))) & 3 {
            1 => Some('('),
            2 => Some('['),
            3 => Some('{'),
            _ => None,
        }
    }

    pub fn depth(&self) -> u16 {
        self.depth
    }
}

/// El estado del lector entre una línea y la siguiente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct State {
    pub long: Long,
    pub brackets: Brackets,
    pub pending: Pending,
}

/// Lo que el registro conoce, una vez.
struct Lexicon {
    globals: HashSet<&'static str>,
    methods: HashSet<&'static str>,
    params: HashSet<&'static str>,
}

fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    LEXICON.get_or_init(|| Lexicon {
        globals: api::functions(Receiver::Global).map(|f| f.name).collect(),
        methods: api::FUNCTIONS
            .iter()
            .filter(|f| f.receiver != Receiver::Global)
            .map(|f| f.name)
            .collect(),
        params: api::param_names().collect(),
    })
}

/// Si el registro conoce `name` como función global.
pub fn is_api_global(name: &str) -> bool {
    lexicon().globals.contains(name)
}

/// Si el registro conoce `name` como método.
pub fn is_api_method(name: &str) -> bool {
    lexicon().methods.contains(name)
}

/// Si el registro conoce `name` como clave de una tabla de opciones.
pub fn is_api_param(name: &str) -> bool {
    lexicon().params.contains(name)
}

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "for", "function", "goto", "if", "in", "local",
    "not", "or", "repeat", "return", "then", "until", "while",
];

const CONSTANTS: &[&str] = &["true", "false", "nil"];

/// Funciones globales de la librería de Lua (y `self`).
const BUILTIN_FUNCTIONS: &[&str] = &[
    "assert",
    "collectgarbage",
    "error",
    "getmetatable",
    "ipairs",
    "load",
    "next",
    "pairs",
    "pcall",
    "print",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "require",
    "select",
    "setmetatable",
    "tonumber",
    "tostring",
    "type",
    "unpack",
    "xpcall",
    "self",
    "_G",
    "_ENV",
    "_VERSION",
];

/// Módulos de la librería de Lua (`math.floor`: los dos, de la librería).
const BUILTIN_MODULES: &[&str] = &[
    "coroutine",
    "debug",
    "io",
    "math",
    "os",
    "string",
    "table",
    "utf8",
];

/// Métodos cuyo primer argumento es notación de pasos o de notas.
fn method_notation(name: &str) -> Option<Notation> {
    match name {
        "steps" => Some(Notation::Steps),
        "melody" => Some(Notation::Melody),
        _ => None,
    }
}

/// Funciones globales cuyo primer argumento es notación.
fn global_notation(name: &str) -> Option<Notation> {
    match name {
        "rotate" | "reverse_pattern" | "mutate" | "shuffle" => Some(Notation::Steps),
        "arp" => Some(Notation::Melody),
        _ => None,
    }
}

/// El token significativo anterior (lo que hace falta para saber qué es
/// el siguiente).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Prev {
    /// Principio de línea (o nada antes).
    Start,
    Colon,
    Dot,
    /// `{`, `,` o `;`: puede venir una clave.
    ItemStart,
    /// Un módulo de la librería (`math`): lo que sigue tras `.` también.
    Module,
    /// El nombre de una llamada con notación.
    Callee(Notation),
    /// Su paréntesis.
    Open(Notation),
    Other,
}

/// Lee una línea con el estado de la anterior: añade sus trozos a `out`
/// (si se piden) y devuelve el estado para la siguiente.
pub fn line(text: &str, state: State, out: Option<&mut Vec<Span>>) -> State {
    let chars: Vec<char> = text.chars().take(MAX_COLS).collect();
    let mut lexer = Lexer {
        chars: &chars,
        i: 0,
        state,
        out,
        prev: match state.pending {
            Pending::None => Prev::Start,
            Pending::Callee(n) => Prev::Callee(n),
            Pending::Open(n) => Prev::Open(n),
        },
        defining: Defining::No,
    };
    lexer.state.pending = Pending::None;
    lexer.run();
    let mut state = lexer.state;
    state.pending = match lexer.prev {
        Prev::Callee(n) => Pending::Callee(n),
        Prev::Open(n) => Pending::Open(n),
        _ => Pending::None,
    };
    state
}

/// Los trozos de todas las líneas de un texto, leído entero.
pub fn spans(lines: &[&str]) -> Vec<Vec<Span>> {
    let mut state = State::default();
    lines
        .iter()
        .map(|l| {
            let mut out = Vec::new();
            state = line(l, state, Some(&mut out));
            out
        })
        .collect()
}

/// Qué nombres se están definiendo.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Defining {
    No,
    /// Tras `local` o `for`: nombres separados por comas.
    List,
    /// Tras `function`: el nombre (`a.b:c`) hasta el paréntesis.
    FunctionName,
    /// Los parámetros de una función, hasta `)`.
    Params,
}

struct Lexer<'a, 'o> {
    chars: &'a [char],
    i: usize,
    state: State,
    out: Option<&'o mut Vec<Span>>,
    prev: Prev,
    defining: Defining,
}

impl Lexer<'_, '_> {
    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn push(&mut self, cols: Range<usize>, class: Class) {
        if cols.is_empty() {
            return;
        }
        if let Some(out) = self.out.as_deref_mut() {
            out.push(Span { cols, class });
        }
    }

    fn run(&mut self) {
        // Lo que sigue abierto de la línea anterior.
        match self.state.long {
            Long::None => {}
            Long::String(level) | Long::Comment(level) => {
                let class = if matches!(self.state.long, Long::String(_)) {
                    Class::String
                } else {
                    Class::Comment
                };
                match self.long_close(0, level) {
                    Some(end) => {
                        self.push(0..end, class);
                        self.i = end;
                        self.state.long = Long::None;
                        self.prev = Prev::Other;
                    }
                    None => {
                        self.push(0..self.chars.len(), class);
                        self.i = self.chars.len();
                        return;
                    }
                }
            }
            Long::Quoted(quote) => {
                self.state.long = Long::None;
                self.quoted(0, quote, true, None);
            }
        }
        while self.i < self.chars.len() {
            let before = self.i;
            self.token();
            // Nunca se queda quieto.
            if self.i <= before {
                self.i = before + 1;
            }
        }
    }

    /// El final (tras los `]=*]`) de un cierre de nivel `level` desde `from`.
    fn long_close(&self, from: usize, level: u16) -> Option<usize> {
        let level = level as usize;
        let mut j = from;
        while j < self.chars.len() {
            if self.chars[j] == ']'
                && self.at(j + 1 + level) == Some(']')
                && (1..=level).all(|k| self.at(j + k) == Some('='))
            {
                return Some(j + level + 2);
            }
            j += 1;
        }
        None
    }

    /// Un `[`, `=`*, `[` en `at`: su nivel.
    fn long_open(&self, at: usize) -> Option<u16> {
        if self.at(at) != Some('[') {
            return None;
        }
        let mut level = 0usize;
        while self.at(at + 1 + level) == Some('=') {
            level += 1;
        }
        (self.at(at + 1 + level) == Some('[')).then_some(level.min(u16::MAX as usize) as u16)
    }

    /// El siguiente carácter que no es espacio desde `from`.
    fn next_significant(&self, from: usize) -> Option<(usize, char)> {
        (from..self.chars.len())
            .map(|j| (j, self.chars[j]))
            .find(|(_, c)| !c.is_whitespace())
    }

    fn token(&mut self) {
        let start = self.i;
        let c = self.chars[start];
        if c.is_whitespace() {
            self.i += 1;
            return;
        }
        // Comentarios.
        if c == '-' && self.at(start + 1) == Some('-') {
            if let Some(level) = self.long_open(start + 2) {
                let open_end = start + 2 + level as usize + 2;
                match self.long_close(open_end, level) {
                    Some(end) => {
                        self.push(start..end, Class::Comment);
                        self.i = end;
                    }
                    None => {
                        self.push(start..self.chars.len(), Class::Comment);
                        self.i = self.chars.len();
                        self.state.long = Long::Comment(level);
                    }
                }
            } else {
                self.push(start..self.chars.len(), Class::Comment);
                self.i = self.chars.len();
            }
            return;
        }
        // Cadenas largas.
        if let Some(level) = self.long_open(start) {
            let open_end = start + level as usize + 2;
            match self.long_close(open_end, level) {
                Some(end) => {
                    self.push(start..end, Class::String);
                    self.i = end;
                }
                None => {
                    self.push(start..self.chars.len(), Class::String);
                    self.i = self.chars.len();
                    self.state.long = Long::String(level);
                }
            }
            self.prev = Prev::Other;
            self.defining = Defining::No;
            return;
        }
        if c == '"' || c == '\'' {
            let notation = match self.prev {
                Prev::Callee(n) | Prev::Open(n) => Some(n),
                _ => None,
            };
            self.quoted(start + 1, c, false, notation);
            self.defining = Defining::No;
            return;
        }
        if c.is_ascii_digit()
            || (c == '.' && self.at(start + 1).is_some_and(|d| d.is_ascii_digit()))
        {
            let end = self.numeral(start);
            let text: String = self.chars[start..end].iter().collect();
            let class = if valid_number(&text) {
                Class::Number
            } else {
                Class::Invalid
            };
            self.push(start..end, class);
            self.i = end;
            self.prev = Prev::Other;
            self.defining = Defining::No;
            return;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let mut end = start;
            while end < self.chars.len()
                && (self.chars[end].is_ascii_alphanumeric() || self.chars[end] == '_')
            {
                end += 1;
            }
            let name: String = self.chars[start..end].iter().collect();
            self.i = end;
            self.name(start..end, &name);
            return;
        }
        self.symbol(start, c);
    }

    /// Un número a la manera de Lua: dígitos (hexadecimales también),
    /// puntos y exponentes con signo, y una letra pegada (que lo hace
    /// inválido).
    fn numeral(&self, start: usize) -> usize {
        let hex = self.chars[start] == '0' && matches!(self.at(start + 1), Some('x' | 'X'));
        let mut j = if hex { start + 2 } else { start };
        let exponent: &[char] = if hex { &['p', 'P'] } else { &['e', 'E'] };
        while let Some(d) = self.at(j) {
            if exponent.contains(&d) {
                j += 1;
                if matches!(self.at(j), Some('+' | '-')) {
                    j += 1;
                }
            } else if d.is_ascii_hexdigit() || d == '.' {
                j += 1;
            } else {
                break;
            }
        }
        while self
            .at(j)
            .is_some_and(|d| d.is_ascii_alphanumeric() || d == '_')
        {
            j += 1;
        }
        j
    }

    /// Una cadena entre `quote` cuyo texto empieza en `from` (la comilla de
    /// apertura, si la hay en esta línea, justo antes). `continued`: sigue
    /// de la línea anterior. Con `notation`, sus pasos se pintan.
    fn quoted(&mut self, from: usize, quote: char, continued: bool, notation: Option<Notation>) {
        let open = if continued { 0 } else { from - 1 };
        let mut j = from;
        let mut closed = None;
        let mut escaped_newline = false;
        while j < self.chars.len() {
            let c = self.chars[j];
            if c == '\\' {
                if j + 1 >= self.chars.len() {
                    escaped_newline = true;
                    break;
                }
                j += 2;
                continue;
            }
            if c == quote {
                closed = Some(j);
                break;
            }
            j += 1;
        }
        let end = closed.map_or(self.chars.len(), |c| c + 1);
        if closed.is_none() && escaped_newline {
            self.state.long = Long::Quoted(quote);
        }
        let content_end = closed.unwrap_or(self.chars.len());
        match notation {
            Some(kind) if !continued && !escaped_newline => {
                self.push(open..from, Class::String);
                self.notation(from..content_end, kind);
                if closed.is_some() {
                    self.push(content_end..end, Class::String);
                }
            }
            _ => self.push(open..end, Class::String),
        }
        self.i = end;
        self.prev = Prev::Other;
    }

    fn name(&mut self, cols: Range<usize>, name: &str) {
        let after = self.next_significant(cols.end);
        let next = after.map(|(_, c)| c);
        let calls = match after {
            Some((j, '[')) => self.long_open(j).is_some(),
            Some((_, '(' | '{' | '"' | '\'')) => true,
            _ => false,
        };
        if CONSTANTS.contains(&name) {
            self.push(cols, Class::Constant);
            self.prev = Prev::Other;
            self.defining = Defining::No;
            return;
        }
        if KEYWORDS.contains(&name) {
            self.push(cols, Class::Keyword);
            self.defining = match name {
                "local" | "for" => Defining::List,
                "function" => Defining::FunctionName,
                _ => Defining::No,
            };
            self.prev = Prev::Other;
            return;
        }
        let prev = self.prev;
        // Lo que se define.
        if self.defining != Defining::No {
            self.push(cols, Class::Definition);
            self.prev = Prev::Other;
            return;
        }
        // Una clave en una tabla: `{ cutoff = 800 }`.
        let key = matches!(prev, Prev::ItemStart | Prev::Start)
            && self.state.brackets.top() == Some('{')
            && next == Some('=')
            && after.is_some_and(|(j, _)| self.at(j + 1) != Some('='));
        if key {
            let class = if is_api_param(name) {
                Class::Param
            } else {
                Class::Key
            };
            self.push(cols, class);
            self.prev = Prev::Other;
            return;
        }
        let (class, prev) = match prev {
            Prev::Colon => {
                let class = if is_api_method(name) {
                    Class::Api
                } else {
                    Class::Function
                };
                let notation = method_notation(name).filter(|_| class == Class::Api);
                (class, notation.map_or(Prev::Other, Prev::Callee))
            }
            Prev::Dot if calls => (Class::Function, Prev::Other),
            Prev::Dot => (Class::Variable, Prev::Other),
            Prev::Module => (Class::Builtin, Prev::Other),
            _ if BUILTIN_MODULES.contains(&name) => (Class::Builtin, Prev::Module),
            _ if is_api_global(name) && next != Some('.') => (
                Class::Api,
                global_notation(name).map_or(Prev::Other, Prev::Callee),
            ),
            _ if BUILTIN_FUNCTIONS.contains(&name) => (Class::Builtin, Prev::Other),
            _ if calls => (Class::Function, Prev::Other),
            _ => (Class::Variable, Prev::Other),
        };
        self.push(cols, class);
        self.prev = prev;
    }

    fn symbol(&mut self, start: usize, c: char) {
        let next = self.at(start + 1);
        let two = next.map(|n| [c, n]);
        let len = if c == '.' && next == Some('.') && self.at(start + 2) == Some('.') {
            3
        } else if two.is_some_and(|t| {
            matches!(
                t,
                ['=', '=']
                    | ['~', '=']
                    | ['<', '=']
                    | ['>', '=']
                    | ['/', '/']
                    | [':', ':']
                    | ['.', '.']
                    | ['<', '<']
                    | ['>', '>']
            )
        }) {
            2
        } else {
            1
        };
        let cols = start..start + len;
        self.i = start + len;
        let prev = self.prev;
        let defining = self.defining;
        self.prev = Prev::Other;
        match (c, len) {
            ('(' | '[' | '{', 1) => {
                self.state.brackets.push(c);
                self.push(cols, Class::Bracket);
                self.prev = match (c, prev) {
                    ('(', Prev::Callee(n)) => Prev::Open(n),
                    ('{', _) => Prev::ItemStart,
                    _ => Prev::Other,
                };
                self.defining = match (c, defining) {
                    ('(', Defining::FunctionName) => Defining::Params,
                    _ => Defining::No,
                };
                // `function(a, b)`: sin nombre.
                if c == '(' && self.after_function_keyword(start) {
                    self.defining = Defining::Params;
                }
            }
            (')' | ']' | '}', 1) => {
                self.state.brackets.pop();
                self.push(cols, Class::Bracket);
                self.defining = Defining::No;
            }
            (',' | ';', 1) => {
                self.push(cols, Class::Separator);
                if self.state.brackets.top() == Some('{') {
                    self.prev = Prev::ItemStart;
                }
                if !matches!(defining, Defining::List | Defining::Params) {
                    self.defining = Defining::No;
                }
            }
            (':', 1) => {
                self.push(cols, Class::Separator);
                self.prev = Prev::Colon;
                if defining != Defining::FunctionName {
                    self.defining = Defining::No;
                }
            }
            ('.', 1) => {
                self.push(cols, Class::Separator);
                self.prev = match prev {
                    Prev::Module => Prev::Module,
                    _ => Prev::Dot,
                };
                if defining != Defining::FunctionName {
                    self.defining = Defining::No;
                }
            }
            (':', 2) => {
                self.push(cols, Class::Separator);
                self.defining = Defining::No;
            }
            ('+' | '-' | '*' | '/' | '%' | '^' | '#' | '&' | '~' | '|' | '<' | '>' | '=', _)
            | ('.', 2 | 3) => {
                self.push(cols, Class::Operator);
                if !(c == '.' && len == 3 && defining == Defining::Params) {
                    self.defining = Defining::No;
                }
            }
            _ => {
                self.push(cols, Class::Invalid);
                self.defining = Defining::No;
            }
        }
    }

    /// Si justo antes de `at` (saltando espacios) está la palabra
    /// `function`.
    fn after_function_keyword(&self, at: usize) -> bool {
        let mut j = at;
        while j > 0 && self.chars[j - 1].is_whitespace() {
            j -= 1;
        }
        j >= 8
            && self.chars[j - 8..j].iter().copied().eq("function".chars())
            && (j == 8 || !(self.chars[j - 9].is_ascii_alphanumeric() || self.chars[j - 9] == '_'))
    }

    /// Los pasos de una cadena con notación (`cols`: su texto, sin las
    /// comillas). Un paso que el lector de la notación no acepta se pinta
    /// como cadena.
    fn notation(&mut self, cols: Range<usize>, kind: Notation) {
        let text: String = self.chars[cols.clone()].iter().collect();
        let chars = &self.chars[cols.clone()];
        let mut spans = Vec::new();
        let mut last = 0;
        for (a, b) in engine::notation::step_tokens(&text) {
            let (a, b) = (a.min(chars.len()), b.min(chars.len()));
            if a >= b {
                continue;
            }
            spans.push(Span {
                cols: last..a,
                class: Class::String,
            });
            let token: String = chars[a..b].iter().collect();
            if valid_step(&token, kind) {
                step_spans(&chars[a..b], a, kind, &mut spans);
            } else {
                spans.push(Span {
                    cols: a..b,
                    class: Class::String,
                });
            }
            last = b;
        }
        spans.push(Span {
            cols: last..chars.len(),
            class: Class::String,
        });
        for span in spans {
            // Los espacios de la cadena, de la cadena.
            let shifted = cols.start + span.cols.start..cols.start + span.cols.end;
            self.push(shifted, span.class);
        }
    }
}

/// Si un número escrito es válido en Lua.
fn valid_number(text: &str) -> bool {
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        let (mantissa, exponent) = match hex.find(['p', 'P']) {
            Some(p) => (&hex[..p], Some(&hex[p + 1..])),
            None => (hex, None),
        };
        let mut parts = mantissa.splitn(2, '.');
        let int = parts.next().unwrap_or("");
        let frac = parts.next().unwrap_or("");
        let digits_ok = int
            .chars()
            .chain(frac.chars())
            .all(|c| c.is_ascii_hexdigit())
            && !(int.is_empty() && frac.is_empty());
        let exponent_ok = exponent.is_none_or(|e| {
            let e = e.strip_prefix(['+', '-']).unwrap_or(e);
            !e.is_empty() && e.chars().all(|c| c.is_ascii_digit())
        });
        return digits_ok && exponent_ok;
    }
    text.chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
        && text.parse::<f64>().is_ok()
}

/// Si el lector de la notación acepta un paso. Con una etiqueta de corte
/// (que aquí no se sabe si existe) se lee como el corte 1.
fn valid_step(token: &str, kind: Notation) -> bool {
    use engine::notation::{StepBraces, WrittenFx};
    match kind {
        Notation::Steps => {
            let replaced;
            let token = match engine::notation::split_label(token) {
                Some((_, rest)) => {
                    replaced = format!("1{rest}");
                    replaced.as_str()
                }
                None => token,
            };
            // Las llaves: su forma la lee el lector; qué efectos hay, la
            // carga (y el diagnóstico en vivo).
            let any = |_: &[WrittenFx]| Ok(StepBraces::Mod(0, None));
            engine::notation::parse_step_with(token, &[], Some(&any)).is_ok()
        }
        Notation::Melody => {
            let key = crate::patterns::Key {
                tonic: 0,
                intervals: &[0, 2, 4, 5, 7, 9, 11],
            };
            crate::patterns::note_step(token, None, Some(key)).is_ok()
        }
    }
}

/// Caracteres que empiezan un sufijo de un paso.
fn suffix_start(chars: &[char], k: usize) -> bool {
    match chars[k] {
        '\'' | '^' | '%' | '@' | '~' | '!' | '/' | '{' => true,
        'r' => chars.get(k + 1).is_some_and(char::is_ascii_digit),
        _ => false,
    }
}

/// Los trozos de un paso que se lee bien (`offset`: dónde empieza en la
/// cadena).
fn step_spans(chars: &[char], offset: usize, kind: Notation, out: &mut Vec<Span>) {
    let mut push = |a: usize, b: usize, class: Class| {
        if a < b {
            out.push(Span {
                cols: offset + a..offset + b,
                class,
            });
        }
    };
    if chars == ['.'] {
        push(0, 1, Class::Rest);
        return;
    }
    if chars == ['_'] {
        push(0, 1, Class::Legato);
        return;
    }
    let mut k = 0;
    match kind {
        Notation::Steps => {
            let digits = chars.iter().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0 {
                k = digits;
            } else {
                let text: String = chars.iter().collect();
                if let Some((label, _)) = engine::notation::split_label(&text) {
                    k = label.chars().count();
                }
            }
            push(0, k, Class::Slice);
        }
        Notation::Melody => {
            while k < chars.len() && !suffix_start(chars, k) {
                let start = k;
                if chars[k] == '+' {
                    k += 1;
                    push(start, k, Class::Modifier);
                    continue;
                }
                while k < chars.len() && chars[k] != '+' && !suffix_start(chars, k) {
                    k += 1;
                }
                push(start, k, Class::Note);
            }
        }
    }
    while k < chars.len() {
        let start = k;
        match chars[k] {
            '{' => {
                let end = chars[k..]
                    .iter()
                    .position(|&c| c == '}')
                    .map_or(chars.len(), |p| k + p + 1);
                braces_spans(&chars[k..end], k, &mut push);
                k = end;
            }
            '!' => {
                k += 1;
                push(start, k, Class::Accent);
            }
            '/' => {
                k += 1;
                push(start, k, Class::Legato);
            }
            _ => {
                k += 1;
                while k < chars.len()
                    && (chars[k].is_ascii_digit() || matches!(chars[k], '.' | '-'))
                {
                    k += 1;
                }
                push(start, k, Class::Modifier);
            }
        }
    }
}

/// Unas llaves de efectos de un paso: el efecto y la puntuación, de
/// efecto; las claves que el registro conoce, de parámetro; los valores
/// numéricos, de número. `base`: dónde empiezan en el paso.
fn braces_spans(chars: &[char], base: usize, push: &mut impl FnMut(usize, usize, Class)) {
    let mut k = 0;
    let mut first = true;
    while k < chars.len() {
        let c = chars[k];
        let start = k;
        if c.is_ascii_alphabetic() || c == '_' {
            while k < chars.len() && (chars[k].is_ascii_alphanumeric() || chars[k] == '_') {
                k += 1;
            }
            let word: String = chars[start..k].iter().collect();
            let is_key = chars[k..].iter().find(|c| !c.is_whitespace()) == Some(&'=');
            let class = if !first && is_key && is_api_param(&word) {
                Class::Param
            } else {
                Class::StepFx
            };
            push(base + start, base + k, class);
            continue;
        }
        if c.is_ascii_digit()
            || ((c == '-' || c == '.') && chars.get(k + 1).is_some_and(char::is_ascii_digit))
        {
            k += 1;
            while k < chars.len()
                && (chars[k].is_ascii_digit() || matches!(chars[k], '.' | '>' | ':' | '/' | '-'))
            {
                k += 1;
            }
            push(base + start, base + k, Class::Number);
            continue;
        }
        if c == ',' {
            first = false;
        }
        k += 1;
        if !c.is_whitespace() {
            push(base + start, base + k, Class::StepFx);
        }
    }
}

#[cfg(test)]
mod tests;
