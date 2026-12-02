//! Autocompletado del editor, sin terminal: a partir del texto y la
//! posición del cursor decide qué se puede escribir ahí ([`context`]) y lo
//! filtra por el prefijo ([`Context::matches`]). Las funciones, efectos y
//! parámetros salen del registro de la API ([`script::api`]).
//!
//! Contextos:
//! - tras `:`, los métodos del objeto (sample, cortes, pista o compás de
//!   `every`; si no se sabe cuál es, todos);
//! - dentro de `fx("...")`, los efectos; dentro de su tabla, los parámetros
//!   del efecto y, en `type = "..."`, sus valores;
//! - dentro de `sample("...")`, los WAV de la carpeta de muestras;
//! - dentro de `track("...")`, las pistas ya definidas; dentro de
//!   `chance(p, "...")`, sus efectos;
//! - al inicio de línea, funciones globales, snippets, bloques de la
//!   biblioteca, variables locales y palabras clave (en mitad de una
//!   expresión, lo mismo sin snippets ni bloques);
//! - dentro de `steps("...")`, las etiquetas de corte conocidas para el
//!   paso que se escribe (si empieza por letra);
//! - dentro de cualquier otra cadena o comentario, nada.

use script::api::{self, Receiver};
use script::blocks::Block;

/// Una opción del autocompletado.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Lo que se muestra y se compara con el prefijo.
    pub label: String,
    /// Qué es: «función», «método de pista», «efecto»...
    pub kind: String,
    /// Firma o forma de uso (primera línea del detalle).
    pub signature: String,
    /// Descripción (segunda parte del detalle).
    pub description: String,
    /// Texto que se inserta en lugar del prefijo; los `${...}` son
    /// parámetros que quedan marcados (ver [`api::expand_template`]).
    pub insert: String,
}

/// Lo que se puede escribir en la posición del cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    /// Lo ya escrito que se sustituye al aceptar (caracteres antes del
    /// cursor).
    pub prefix: String,
    /// Todas las opciones del contexto, sin filtrar.
    pub candidates: Vec<Candidate>,
}

impl Context {
    /// Opciones que empiezan por el prefijo (sin distinguir mayúsculas).
    pub fn matches(&self) -> Vec<Candidate> {
        let prefix = self.prefix.to_lowercase();
        self.candidates
            .iter()
            .filter(|c| c.label.to_lowercase().starts_with(&prefix))
            .cloned()
            .collect()
    }
}

/// Palabras clave de Lua.
pub const KEYWORDS: &[&str] = &[
    "local", "function", "end", "if", "then", "else", "elseif", "for", "in", "do", "while",
    "repeat", "until", "return", "break", "and", "or", "not", "true", "false", "nil",
];

/// Profundidad máxima al deducir el tipo de una expresión.
const MAX_DEPTH: usize = 8;

/// Contexto del cursor en (`row`, `col`), con `col` en caracteres. `wavs`
/// da los archivos de la carpeta de muestras (solo se llama dentro de
/// `sample("...")`); `labels`, las etiquetas de corte conocidas; `blocks`,
/// los bloques de la biblioteca (al inicio de línea). `None`:
/// ahí no se completa nada (un número de corte o un sufijo en
/// `steps("...")`, otra cadena, un comentario o un número).
pub fn context(
    lines: &[String],
    row: usize,
    col: usize,
    wavs: impl FnOnce() -> Vec<String>,
    labels: &[String],
    blocks: &[Block],
) -> Option<Context> {
    let mut before = String::new();
    for line in lines.iter().take(row) {
        before.push_str(line);
        before.push('\n');
    }
    let current = lines.get(row).map_or("", String::as_str);
    before.extend(current.chars().take(col));
    let scan = Scan::of(&before);
    let all = lines.join("\n");

    if let Some(quote) = scan.string {
        let prefix: String = before[quote + 1..].to_string();
        return string_context(&scan, &before[..quote], prefix, &all, wavs, labels);
    }
    if scan.comment {
        return None;
    }

    let word_start = before
        .char_indices()
        .rev()
        .take_while(|&(_, c)| is_ident(c))
        .last()
        .map_or(before.len(), |(i, _)| i);
    let prefix = before[word_start..].to_string();
    if prefix.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let head = &scan.code[..word_start];
    match head.chars().last() {
        Some(':') => {
            let receiver = type_of(&scan.code, &head[..head.len() - 1], 0);
            return Some(Context {
                prefix,
                candidates: methods(receiver),
            });
        }
        Some('.') => return None,
        _ => {}
    }

    // Clave de la tabla de parámetros de `fx("efecto", { ... })`.
    if let Some(Frame::Brace { item_start }) = scan.frames.last() {
        if let Some(effect) = scan.fx_effect() {
            let item = head[*item_start..].trim();
            if item.is_empty() {
                return Some(Context {
                    prefix,
                    candidates: effect.params.iter().map(fx_param).collect(),
                });
            }
            // Tras `cutoff =` (un parámetro que se puede mover): ramp y lfo.
            if let Some(key) = item.strip_suffix('=').map(str::trim)
                && effect.automatable(key)
            {
                return Some(Context {
                    prefix,
                    candidates: ["ramp", "lfo"]
                        .iter()
                        .filter_map(|n| api::function(Receiver::Global, n))
                        .map(function)
                        .collect(),
                });
            }
        }
        return None;
    }

    let line_start = head.rsplit('\n').next().unwrap_or("").trim().is_empty();
    let mut candidates: Vec<Candidate> = api::functions(Receiver::Global).map(function).collect();
    if line_start {
        candidates.extend(api::SNIPPETS.iter().map(|s| {
            let (text, _) = api::expand_template(s.template);
            Candidate {
                label: s.name.into(),
                kind: "snippet".into(),
                signature: format!("snippet {}", s.name),
                description: format!("{}\n{}", s.summary, text.lines().next().unwrap_or("")),
                insert: s.template.into(),
            }
        }));
        candidates.extend(blocks.iter().map(block));
    }
    candidates.extend(locals(&all).into_iter().map(|name| Candidate {
        label: name.clone(),
        kind: "variable".into(),
        signature: format!("local {name}"),
        description: "variable local del script".into(),
        insert: name,
    }));
    if line_start || !prefix.is_empty() {
        candidates.extend(KEYWORDS.iter().map(|k| Candidate {
            label: k.to_string(),
            kind: "palabra clave".into(),
            signature: k.to_string(),
            description: "palabra clave de Lua".into(),
            insert: k.to_string(),
        }));
    }
    Some(Context { prefix, candidates })
}

/// Opción de un bloque de la biblioteca: se inserta como un snippet.
fn block(b: &Block) -> Candidate {
    let tags: String = b.tags.iter().map(|t| format!(" #{t}")).collect();
    let preview = b.preview();
    let mut description = b.description.clone();
    if !description.is_empty() {
        description.push('\n');
    }
    description.push_str(preview.lines().next().unwrap_or(""));
    Candidate {
        label: b.name.clone(),
        kind: "bloque".into(),
        signature: format!("bloque {} ({}){tags}", b.name, b.scope.label()),
        description,
        insert: b.body.clone(),
    }
}

/// Contexto dentro de una cadena: depende de la llamada en la que está.
fn string_context(
    scan: &Scan,
    head: &str,
    prefix: String,
    all: &str,
    wavs: impl FnOnce() -> Vec<String>,
    labels: &[String],
) -> Option<Context> {
    // En `steps("...")`: las etiquetas, para el paso que se está escribiendo.
    if let Some(Frame::Paren { name, arg: 0, .. }) = scan.frames.last()
        && name == "steps"
    {
        // Dentro de las llaves de los efectos del paso: los efectos y sus
        // parámetros.
        if let Some(context) = step_fx_context(&prefix) {
            return Some(context);
        }
        let token = prefix.rsplit(char::is_whitespace).next().unwrap_or("");
        let is_word = token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !token.starts_with(|c: char| c.is_ascii_digit());
        if labels.is_empty() || !is_word {
            return None;
        }
        return Some(Context {
            prefix: token.to_string(),
            candidates: labels
                .iter()
                .map(|l| Candidate {
                    label: l.clone(),
                    kind: "etiqueta".into(),
                    signature: format!("{l} (con sufijos: {l}^7@0.5, {l}'r2)"),
                    description: "etiqueta de corte".into(),
                    insert: l.clone(),
                })
                .collect(),
        });
    }
    // En `cortes:fx("...", ...)` (o en su lista `{ "...", ... }`): las
    // etiquetas de corte.
    let fx_slices = match &scan.frames[..] {
        [.., frame @ Frame::Paren { arg: 0, .. }] => scan.slices_fx(frame),
        [.., frame @ Frame::Paren { arg: 0, .. }, Frame::Brace { .. }] => scan.slices_fx(frame),
        _ => false,
    };
    if fx_slices {
        if labels.is_empty() {
            return None;
        }
        return Some(Context {
            prefix,
            candidates: labels
                .iter()
                .map(|l| Candidate {
                    label: l.clone(),
                    kind: "etiqueta".into(),
                    signature: format!("cortes:fx(\"{l}\", nombre, {{ ... }})"),
                    description: "el corte con esa etiqueta".into(),
                    insert: l.clone(),
                })
                .collect(),
        });
    }
    let candidates = match scan.frames.last()? {
        Frame::Paren { name, arg, .. } => match (name.as_str(), *arg) {
            ("sample", 0) => wavs()
                .into_iter()
                .map(|w| Candidate {
                    label: w.clone(),
                    kind: "audio".into(),
                    signature: format!("sample(\"{w}\")"),
                    description: "archivo de la carpeta de muestras".into(),
                    insert: w,
                })
                .collect(),
            // El de la pista (`fx("...", { ... })`) o, el segundo, el de un
            // corte (`cortes:fx(cuál, "...", { ... })`).
            ("fx", 0 | 1) => api::EFFECTS
                .iter()
                .map(|e| Candidate {
                    label: e.name.into(),
                    kind: "efecto".into(),
                    signature: format!(
                        "fx({}\"{}\", {{ {} }})",
                        if *arg == 1 { "cuál, " } else { "" },
                        e.name,
                        e.params
                            .iter()
                            .map(|p| p.name)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    description: e.summary.into(),
                    insert: e.name.into(),
                })
                .collect(),
            ("bus", 0) | ("send", 0) => api::BUSES
                .iter()
                .map(|b| Candidate {
                    label: b.name.into(),
                    kind: "bus".into(),
                    signature: if name == "bus" {
                        format!(
                            "bus(\"{}\", {{ {} }})",
                            b.name,
                            b.params
                                .iter()
                                .map(|p| p.name)
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    } else {
                        format!("send(\"{}\", nivel)", b.name)
                    },
                    description: b.summary.into(),
                    insert: b.name.into(),
                })
                .collect(),
            ("synth", 0) => api::SYNTHS
                .iter()
                .map(|t| Candidate {
                    label: t.name.into(),
                    kind: "sintetizador".into(),
                    signature: format!(
                        "synth(\"{}\", {{ {} }})",
                        t.name,
                        t.params
                            .iter()
                            .map(|p| p.name)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    description: t.summary.into(),
                    insert: t.name.into(),
                })
                .collect(),
            ("track", 0) => track_names(all)
                .into_iter()
                .map(|n| Candidate {
                    label: n.clone(),
                    kind: "pista".into(),
                    signature: format!("track(\"{n}\")"),
                    description: "pista definida en el script".into(),
                    insert: n,
                })
                .collect(),
            ("fill", 0) => api::FILL_EFFECTS
                .iter()
                .map(|e| Candidate {
                    label: e.name.into(),
                    kind: "efecto de fill".into(),
                    signature: match e.value {
                        Some(v) => format!("fill(\"{}\", n, pasos, {v})", e.name),
                        None => format!("fill(\"{}\", n, pasos)", e.name),
                    },
                    description: e.summary.into(),
                    insert: e.name.into(),
                })
                .collect(),
            ("scale", 0) => api::SCALES
                .iter()
                .map(|s| Candidate {
                    label: s.name.into(),
                    kind: "escala".into(),
                    signature: format!("scale(\"{}\")", s.name),
                    description: s.summary.into(),
                    insert: s.name.into(),
                })
                .collect(),
            ("scale", 1) => api::NOTES
                .iter()
                .map(|(n, semis)| Candidate {
                    label: n.to_string(),
                    kind: "tónica".into(),
                    signature: format!("scale(nombre, \"{n}\")"),
                    description: format!("{semis} semitonos sobre el tono del corte"),
                    insert: n.to_string(),
                })
                .collect(),
            ("key", 0) => api::NOTES
                .iter()
                .map(|(n, _)| Candidate {
                    label: n.to_string(),
                    kind: "tónica".into(),
                    signature: format!("key(\"{n}\", modo)"),
                    description: "tónica de la canción".into(),
                    insert: n.to_string(),
                })
                .collect(),
            ("key", 1) => api::SCALES
                .iter()
                .map(|s| Candidate {
                    label: s.name.into(),
                    kind: "modo".into(),
                    signature: format!("key(tónica, \"{}\")", s.name),
                    description: s.summary.into(),
                    insert: s.name.into(),
                })
                .collect(),
            ("chance", 1) => api::CHANCE_EFFECTS
                .iter()
                .map(|e| Candidate {
                    label: e.name.into(),
                    kind: "efecto de chance".into(),
                    signature: match e.value {
                        Some(v) => format!("chance(p, \"{}\", {v})", e.name),
                        None => format!("chance(p, \"{}\")", e.name),
                    },
                    description: e.summary.into(),
                    insert: e.name.into(),
                })
                .collect(),
            _ => return None,
        },
        // Valor de un parámetro con valores cerrados: `type = "..."`.
        Frame::Brace { item_start } => {
            let effect = scan.fx_effect()?;
            let item = head[*item_start..].trim();
            let key = item.strip_suffix('=')?.trim();
            let param = effect.params.iter().find(|p| p.name == key)?;
            if param.values.is_empty() {
                return None;
            }
            param
                .values
                .iter()
                .map(|v| Candidate {
                    label: v.to_string(),
                    kind: format!("valor de {key}"),
                    signature: format!("{key} = \"{v}\""),
                    description: param.description.into(),
                    insert: v.to_string(),
                })
                .collect()
        }
    };
    Some(Context { prefix, candidates })
}

/// Dentro de las llaves de un paso (`1{lp=800,q|`): tras `{`, los efectos;
/// tras una coma, los parámetros de ese efecto; tras `=`, nada. `None`
/// fuera de unas llaves abiertas.
fn step_fx_context(prefix: &str) -> Option<Context> {
    let open = prefix.rfind('{')?;
    if prefix[open..].contains('}') {
        return None;
    }
    let inside = &prefix[open + 1..];
    let item = inside.rsplit(',').next().unwrap_or("").trim_start();
    if item.contains('=') {
        return None;
    }
    if !inside.contains(',') {
        let candidates = api::EFFECTS
            .iter()
            .flat_map(|e| {
                std::iter::once(e.name)
                    .chain(e.aliases.iter().copied())
                    .map(move |n| (n, e))
            })
            .map(|(name, e)| {
                let insert = match e.main_param() {
                    Some(p) => format!("{name}={}", step_value(p)),
                    None => name.to_string(),
                };
                Candidate {
                    label: name.into(),
                    kind: "efecto".into(),
                    signature: format!(
                        "{{{}}} en un paso",
                        insert.replace("${", "").replace('}', "")
                    ),
                    description: e.summary.into(),
                    insert,
                }
            })
            .collect();
        return Some(Context {
            prefix: item.to_string(),
            candidates,
        });
    }
    let name = inside.split([',', '=']).next().unwrap_or("").trim();
    let effect = api::effect(name)?;
    let candidates = effect
        .params
        .iter()
        .filter(|p| p.name != "sidechain")
        .map(|p| Candidate {
            insert: format!("{}={}", p.name, step_value(p)),
            ..fx_param(p)
        })
        .collect();
    Some(Context {
        prefix: item.to_string(),
        candidates,
    })
}

/// El valor por defecto de la plantilla de un parámetro, como se escribe
/// en un paso (`${3000}`, `${lowpass}`, sin comillas).
fn step_value(p: &api::FxParam) -> String {
    let value = p
        .template
        .split_once('=')
        .map_or("", |(_, v)| v)
        .trim()
        .replace('"', "");
    if value.is_empty() {
        "${valor}".into()
    } else {
        value
    }
}

fn function(f: &api::Function) -> Candidate {
    let kind = match f.receiver {
        Receiver::Global => "función".to_string(),
        r => format!("método de {}", r.label()),
    };
    let mut description = f.summary.to_string();
    for p in f.params {
        description.push_str(&format!("\n{}: {}", p.name, p.description));
    }
    Candidate {
        label: f.name.into(),
        kind,
        signature: f.full_signature(),
        description,
        insert: f.template.into(),
    }
}

fn fx_param(p: &api::FxParam) -> Candidate {
    let default = p
        .default
        .map_or("obligatorio".to_string(), |d| format!("por defecto {d}"));
    Candidate {
        label: p.name.into(),
        kind: "parámetro".into(),
        signature: format!("{} = {} ({default})", p.name, p.valid.replace('`', "")),
        description: p.description.into(),
        insert: p.template.into(),
    }
}

/// Métodos de un receptor; si no se sabe cuál, los de todos (sin repetir
/// nombres).
fn methods(receiver: Option<Receiver>) -> Vec<Candidate> {
    let order = match receiver {
        Some(r) => vec![r],
        None => vec![
            Receiver::Track,
            Receiver::Slices,
            Receiver::Sample,
            Receiver::Bar,
            Receiver::Scale,
        ],
    };
    let mut out: Vec<Candidate> = Vec::new();
    for r in order {
        for f in api::functions(r) {
            if !out.iter().any(|c| c.label == f.name) {
                out.push(function(f));
            }
        }
    }
    out
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Llamada o tabla abierta en el cursor.
#[derive(Debug, Clone)]
enum Frame {
    Paren {
        /// Nombre de la función (`fx`, `sample`...).
        name: String,
        /// Argumento en el que está el cursor (desde 0).
        arg: usize,
        /// Primera cadena de cada argumento, si la hay.
        strings: Vec<Option<String>>,
        /// Si es un método, byte de `code` donde está su `:`.
        colon: Option<usize>,
        /// Llamada con una tabla sin paréntesis (`subharm{ ... }`): se
        /// cierra con su tabla.
        braced: bool,
    },
    Brace {
        /// Byte donde empieza el elemento actual (tras `{` o `,`).
        item_start: usize,
    },
}

/// Recorrido del texto hasta el cursor.
struct Scan {
    /// El texto con los comentarios cambiados por espacios.
    code: String,
    /// Llamadas y tablas abiertas.
    frames: Vec<Frame>,
    /// Byte de la comilla que abre la cadena en la que está el cursor.
    string: Option<usize>,
    /// El cursor está en un comentario.
    comment: bool,
}

impl Scan {
    fn of(text: &str) -> Scan {
        let mut code = String::with_capacity(text.len());
        let mut frames: Vec<Frame> = Vec::new();
        let mut string: Option<(char, usize)> = None;
        let mut comment = false;
        let mut chars = text.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            if c == '\n' {
                // Las cadenas y los comentarios de línea no pasan de línea.
                string = None;
                comment = false;
                code.push(c);
                continue;
            }
            if comment {
                // Mismos bytes que el original: las posiciones coinciden.
                code.extend(std::iter::repeat_n(' ', c.len_utf8()));
                continue;
            }
            if let Some((quote, start)) = string {
                code.push(c);
                if c == '\\' {
                    if let Some((_, next)) = chars.next() {
                        code.push(next);
                    }
                } else if c == quote {
                    string = None;
                    if let Some(Frame::Paren { arg, strings, .. }) = frames.last_mut() {
                        if strings.len() <= *arg {
                            strings.resize(*arg + 1, None);
                        }
                        strings[*arg].get_or_insert_with(|| text[start + 1..i].to_string());
                    }
                }
                continue;
            }
            match c {
                '-' if chars.peek().is_some_and(|&(_, n)| n == '-') => {
                    comment = true;
                    code.push(' ');
                    continue;
                }
                '"' | '\'' => string = Some((c, i)),
                '(' => frames.push({
                    let name = last_ident(&code);
                    let callee = code.trim_end();
                    let before = &callee[..callee.len() - name.len()];
                    Frame::Paren {
                        colon: before.ends_with(':').then(|| before.len() - 1),
                        name,
                        arg: 0,
                        strings: Vec::new(),
                        braced: false,
                    }
                }),
                '{' => {
                    // `nombre{ ... }`: una llamada con una tabla (la tabla
                    // es su único argumento).
                    let name = last_ident(&code);
                    let keyword = matches!(
                        name.as_str(),
                        "return" | "in" | "do" | "then" | "else" | "and" | "or" | "not"
                    );
                    if !name.is_empty() && !keyword && code.trim_end().ends_with(name.as_str()) {
                        let callee = code.trim_end();
                        let before = &callee[..callee.len() - name.len()];
                        frames.push(Frame::Paren {
                            colon: before.ends_with(':').then(|| before.len() - 1),
                            name,
                            arg: 0,
                            strings: Vec::new(),
                            braced: true,
                        });
                    }
                    frames.push(Frame::Brace { item_start: i + 1 });
                }
                ')' => {
                    frames.pop();
                }
                '}' => {
                    frames.pop();
                    if matches!(frames.last(), Some(Frame::Paren { braced: true, .. })) {
                        frames.pop();
                    }
                }
                ',' => match frames.last_mut() {
                    Some(Frame::Paren { arg, .. }) => *arg += 1,
                    Some(Frame::Brace { item_start }) => *item_start = i + 1,
                    None => {}
                },
                _ => {}
            }
            code.push(c);
        }
        Scan {
            code,
            frames,
            string: string.map(|(_, start)| start),
            comment,
        }
    }

    /// Si `frame` es la llamada `cortes:fx(...)` (el método de unos
    /// cortes, no el de una pista).
    fn slices_fx(&self, frame: &Frame) -> bool {
        let Frame::Paren {
            name,
            colon: Some(at),
            ..
        } = frame
        else {
            return false;
        };
        name == "fx" && type_of(&self.code, &self.code[..*at], 0) == Some(Receiver::Slices)
    }

    /// Efecto de la tabla abierta, si es la de `fx("efecto", { ... })`.
    fn fx_effect(&self) -> Option<&'static api::Effect> {
        // La tabla de un operador dentro de la lista `ops` de un FM:
        // `fm{ ops = { { ... } } }`.
        if let [
            ..,
            Frame::Paren {
                name, arg, strings, ..
            },
            Frame::Brace { .. },
            Frame::Brace { .. },
            Frame::Brace { .. },
        ] = &self.frames[..]
        {
            let strings: Vec<Option<&str>> = strings.iter().map(Option::as_deref).collect();
            if api::fm_call(name, *arg, &strings) {
                return Some(&api::FM_OP_TABLE);
            }
        }
        // La tabla de una capa dentro de la de un subharm:
        // `subharm{ o1 = { ... } }` o `synth("subharm", { o1 = { ... } })`.
        if let [
            ..,
            Frame::Paren {
                name, arg, strings, ..
            },
            Frame::Brace { .. },
            Frame::Brace { .. },
        ] = &self.frames[..]
        {
            let strings: Vec<Option<&str>> = strings.iter().map(Option::as_deref).collect();
            return api::layer_call(name, *arg, &strings).then_some(&api::LAYER_TABLE);
        }
        let [
            ..,
            Frame::Paren {
                name, arg, strings, ..
            },
            Frame::Brace { .. },
        ] = &self.frames[..]
        else {
            return None;
        };
        // La tabla de `fx("efecto", { ... })`, de `bus("delay", { ... })`,
        // de `sample(ruta, { ... })`... (ver `api::call_table`).
        let strings: Vec<Option<&str>> = strings.iter().map(Option::as_deref).collect();
        api::call_table(name, *arg, &strings)
    }
}

/// Ayuda contextual: qué es lo que hay bajo el cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct Help {
    /// Firma de la función o forma de uso del efecto.
    pub signature: String,
    /// Resumen, o el parámetro en el que está el cursor.
    pub description: String,
}

/// Ayuda de la función (o el efecto de `fx`) bajo el cursor: la palabra
/// sobre la que está o, si no, la llamada dentro de la que está, con el
/// parámetro que toca. `None` si no hay nada de la API.
pub fn help_at(lines: &[String], row: usize, col: usize) -> Option<Help> {
    let current = lines.get(row)?;
    // La palabra bajo el cursor: hasta su final, para que cuente entera.
    let chars: Vec<char> = current.chars().collect();
    let mut end = col.min(chars.len());
    while end < chars.len() && is_ident(chars[end]) {
        end += 1;
    }
    let mut before = String::new();
    for line in lines.iter().take(row) {
        before.push_str(line);
        before.push('\n');
    }
    before.extend(chars[..end].iter());
    let scan = Scan::of(&before);
    if scan.comment {
        return None;
    }

    if scan.string.is_none() {
        let name = last_ident(&scan.code);
        let head = &scan.code[..scan.code.len() - name.len()];
        // Solo si la palabra llega al cursor (no una anterior separada por espacios).
        if !name.is_empty() && head.len() + name.len() == scan.code.len() {
            let found = match head.chars().last() {
                Some(':') => method(&scan.code, &head[..head.len() - 1], &name),
                Some('.') => None,
                _ => api::function(Receiver::Global, &name),
            };
            if let Some(f) = found {
                return Some(Help {
                    signature: f.full_signature(),
                    description: f.summary.into(),
                });
            }
        }
    }

    // Dentro de la tabla de `fx("efecto", { ... })`: el efecto y sus parámetros.
    if let (Some(effect), Some(Frame::Brace { item_start })) =
        (scan.fx_effect(), scan.frames.last())
    {
        let item = &scan.code[*item_start..];
        let key = item.split('=').next().unwrap_or("").trim();
        let description = match effect
            .params
            .iter()
            .find(|p| p.name == key && item.contains('='))
        {
            Some(p) => format!(
                "{}: {} ({}{})",
                p.name,
                p.description,
                p.valid.replace('`', ""),
                p.default
                    .map_or(", obligatorio".into(), |d| format!(", por defecto {d}"))
            ),
            None => format!(
                "{} Parámetros: {}",
                effect.summary,
                effect
                    .params
                    .iter()
                    .map(|p| p.name)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        let signature = if std::ptr::eq(effect, &api::SLICE_TABLE) {
            "cortes:set([i,] { ... })".to_string()
        } else if std::ptr::eq(effect, &api::CUT_TABLE) {
            "sample:slice(n, { ... })".to_string()
        } else if std::ptr::eq(effect, &api::SAMPLE_TABLE) {
            "sample(ruta, { ... })".to_string()
        } else if std::ptr::eq(effect, &api::INSTRUMENT_TABLE) {
            "sample:instrument({ ... })".to_string()
        } else if std::ptr::eq(effect, &api::GRAINS_TABLE) {
            "pista:grains({ ... })".to_string()
        } else if std::ptr::eq(effect, &api::VIZ_TABLE) {
            "pista:scope({ ... })".to_string()
        } else if std::ptr::eq(effect, &api::LANE_TABLE) {
            "pista:auto(parámetro, puntos, { ... })".to_string()
        } else if api::bus(effect.name).is_some_and(|b| std::ptr::eq(b, effect)) {
            format!("bus(\"{}\", {{ ... }})", effect.name)
        } else if std::ptr::eq(effect, &api::LAYER_TABLE) {
            "subharm{ capa = { ... } }".to_string()
        } else if api::synth(effect.name).is_some_and(|t| std::ptr::eq(t, effect)) {
            format!("synth(\"{}\", {{ ... }})", effect.name)
        } else if matches!(
            scan.frames.iter().rev().nth(1),
            Some(Frame::Paren { arg: 2, .. })
        ) {
            format!("cortes:fx(cuál, \"{}\", {{ ... }})", effect.name)
        } else {
            format!("fx(\"{}\", {{ ... }})", effect.name)
        };
        return Some(Help {
            signature,
            description,
        });
    }

    // La llamada más interior de la API.
    for frame in scan.frames.iter().rev() {
        let Frame::Paren {
            name,
            arg,
            strings,
            colon,
            ..
        } = frame
        else {
            continue;
        };
        let found = match colon {
            Some(at) => method(&scan.code, &scan.code[..*at], name),
            None => api::function(Receiver::Global, name),
        };
        let Some(f) = found else { continue };
        let mut description = match f.params.get(*arg) {
            Some(p) => format!("{}: {}", p.name, p.description),
            None => f.summary.into(),
        };
        // El efecto elegido en `fx("...")` o `chance(p, "...")`.
        let chosen = |i: usize| strings.get(i).cloned().flatten();
        match (f.receiver, f.name) {
            (Receiver::Track | Receiver::Group, "fx") => {
                if let Some(e) = chosen(0).as_deref().and_then(api::effect) {
                    description = format!("{} · {}: {}", description, e.name, e.summary);
                }
            }
            (Receiver::Slices, "fx") => {
                if let Some(e) = chosen(1).as_deref().and_then(api::effect) {
                    description = format!("{} · {}: {}", description, e.name, e.summary);
                }
            }
            (Receiver::Track, "chance") => {
                if let Some(e) = chosen(1).as_deref().and_then(api::chance_effect) {
                    description = format!("{} · {}: {}", description, e.name, e.summary);
                }
            }
            _ => {}
        }
        return Some(Help {
            signature: f.full_signature(),
            description,
        });
    }
    None
}

/// Método `name` del objeto que acaba al final de `receiver`; si no se
/// sabe qué es, el primero con ese nombre.
fn method(code: &str, receiver: &str, name: &str) -> Option<&'static api::Function> {
    match type_of(code, receiver, 0) {
        Some(r) => api::function(r, name),
        None => [
            Receiver::Track,
            Receiver::Slices,
            Receiver::Sample,
            Receiver::Bar,
            Receiver::Scale,
        ]
        .into_iter()
        .find_map(|r| api::function(r, name)),
    }
}

/// Identificador al final del texto (sin contar espacios).
fn last_ident(text: &str) -> String {
    let trimmed = text.trim_end();
    let start = trimmed
        .char_indices()
        .rev()
        .take_while(|&(_, c)| is_ident(c))
        .last()
        .map_or(trimmed.len(), |(i, _)| i);
    trimmed[start..].to_string()
}

/// Tipo de la expresión que acaba al final de `expr` (`code` es todo el
/// texto, para buscar las variables). `None` si no se sabe.
fn type_of(code: &str, expr: &str, depth: usize) -> Option<Receiver> {
    if depth > MAX_DEPTH {
        return None;
    }
    let expr = expr.trim_end();
    if let Some(open_end) = expr.strip_suffix(')') {
        // Llamada: buscar el paréntesis que abre.
        let mut level = 0usize;
        let mut open = None;
        for (i, c) in open_end.char_indices().rev() {
            match c {
                ')' => level += 1,
                '(' if level == 0 => {
                    open = Some(i);
                    break;
                }
                '(' => level -= 1,
                _ => {}
            }
        }
        let callee = expr[..open?].trim_end();
        let name = last_ident(callee);
        let before = &callee[..callee.len() - name.len()];
        return match before.chars().last() {
            Some(':') => {
                let receiver = type_of(code, &before[..before.len() - 1], depth + 1);
                match receiver {
                    Some(r) => api::function(r, &name)?.returns,
                    // Receptor desconocido: lo que devuelva un método con ese
                    // nombre, si todos coinciden.
                    None => {
                        let mut kinds = api::FUNCTIONS
                            .iter()
                            .filter(|f| f.receiver != Receiver::Global && f.name == name)
                            .map(|f| f.returns);
                        let first = kinds.next()??;
                        kinds.all(|k| k == Some(first)).then_some(first)
                    }
                }
            }
            Some('.') => None,
            _ => api::function(Receiver::Global, &name)?.returns,
        };
    }
    let name = last_ident(expr);
    if name.is_empty() {
        return None;
    }
    variable_type(code, &name, depth)
}

/// Tipo de una variable: parámetro de la función de `every` (un compás) o
/// lo último que se le asignó con `local nombre = ...` o `nombre = ...`.
fn variable_type(code: &str, name: &str, depth: usize) -> Option<Receiver> {
    let mut found = None;
    for line in code.lines() {
        if function_params(line).is_some_and(|args| args.iter().any(|a| a == name)) {
            found = Some(Receiver::Bar);
            continue;
        }
        let line = line.trim();
        let line = line.strip_prefix("local ").unwrap_or(line).trim_start();
        let Some(rest) = line.strip_prefix(name) else {
            continue;
        };
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        if value.starts_with('=') {
            continue;
        }
        found = type_of(code, value, depth + 1);
    }
    found
}

/// Parámetros de una `function(...)` anónima de la línea, si la hay.
fn function_params(line: &str) -> Option<Vec<String>> {
    let start = line.find("function")? + "function".len();
    let rest = line[start..].trim_start().strip_prefix('(')?;
    let args = &rest[..rest.find(')')?];
    Some(args.split(',').map(|a| a.trim().to_string()).collect())
}

/// Variables declaradas con `local` (en orden, sin repetir).
fn locals(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (i, _) in text.match_indices("local ") {
        if text[..i].chars().last().is_some_and(is_ident) {
            continue;
        }
        let rest = text[i + "local ".len()..].trim_start();
        let rest = rest.strip_prefix("function ").unwrap_or(rest).trim_start();
        let names_part = rest.split(['=', '(', '\n']).next().unwrap_or("");
        for name in names_part.split(',') {
            let name = name.trim();
            if !name.is_empty() && name.chars().all(is_ident) && !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// Etiquetas puestas en el texto con `:name(i, "etiqueta")` (en orden,
/// sin repetir).
pub fn text_labels(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (i, _) in text.match_indices(":name(") {
        let rest = &text[i + ":name(".len()..];
        let Some((_, after)) = rest.split_once(',') else {
            continue;
        };
        let after = after.trim_start();
        let Some(quote) = after.chars().next().filter(|&c| c == '"' || c == '\'') else {
            continue;
        };
        let Some(end) = after[1..].find(quote) else {
            continue;
        };
        let name = &after[1..1 + end];
        if engine::notation::check_label(name).is_ok() && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// Nombres de pista definidos con `track("nombre", ...)` (en orden, sin
/// repetir).
pub fn track_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (i, _) in text.match_indices("track(") {
        if text[..i].chars().last().is_some_and(is_ident) {
            continue;
        }
        let rest = text[i + "track(".len()..].trim_start();
        let Some(quote) = rest.chars().next().filter(|&c| c == '"' || c == '\'') else {
            continue;
        };
        let Some(end) = rest[1..].find(quote) else {
            continue;
        };
        let name = &rest[1..1 + end];
        if !name.is_empty() && !name.contains('\n') && !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contexto con el cursor donde está `|`.
    fn at(text: &str) -> Option<Context> {
        at_with(text, &[])
    }

    fn at_with(text: &str, wavs: &[&str]) -> Option<Context> {
        let lines: Vec<String> = text.lines().map(String::from).collect();
        let (row, line) = lines
            .iter()
            .enumerate()
            .find(|(_, l)| l.contains('|'))
            .expect("falta el cursor |");
        let col = line[..line.find('|').unwrap()].chars().count();
        let lines: Vec<String> = lines.iter().map(|l| l.replace('|', "")).collect();
        let wavs: Vec<String> = wavs.iter().map(|w| w.to_string()).collect();
        let labels = ["kick".to_string(), "snare".to_string(), "hat".to_string()];
        context(&lines, row, col, || wavs, &labels, &[])
    }

    fn labels(context: &Context) -> Vec<String> {
        context.matches().into_iter().map(|c| c.label).collect()
    }

    const SONG: &str = "bpm(170)\nlocal amen = sample(\"amen.wav\"):slice(8)\n";

    #[test]
    fn line_start_offers_globals_locals_and_keywords() {
        let c = at(&format!("{SONG}|")).unwrap();
        let l = labels(&c);
        assert_eq!(&l[..3], ["bpm", "sample", "track"]);
        assert!(l.contains(&"amen".into()), "{l:?}");
        assert!(l.contains(&"local".into()), "{l:?}");
        assert!(l.contains(&"ghost".into()), "snippets: {l:?}");
        let c = at(&format!("{SONG}tr|")).unwrap();
        assert_eq!(c.prefix, "tr");
        assert_eq!(labels(&c), ["track", "transpose", "true"]);
        // En mitad de una expresión no hay snippets.
        let c = at("local x = gh|").unwrap();
        assert!(labels(&c).is_empty());
    }

    #[test]
    fn line_start_offers_library_blocks_like_snippets() {
        let block = Block {
            name: "fantasma".into(),
            description: "Ghost notes".into(),
            tags: vec!["ghost".into()],
            body: "track(\"${g}\", amen)\n".into(),
            scope: script::blocks::Scope::Global,
            path: "fantasma.lua".into(),
        };
        let at_blocks = |text: &str| {
            let (before, after) = text.split_once('|').unwrap();
            let lines: Vec<String> = format!("{before}{after}")
                .lines()
                .map(String::from)
                .collect();
            let row = before.lines().count().max(1) - 1;
            let col = before.lines().last().unwrap_or("").chars().count();
            context(
                &lines,
                row,
                col,
                Vec::new,
                &[],
                std::slice::from_ref(&block),
            )
        };
        let c = at_blocks("  fan|").unwrap();
        let m = c.matches();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].kind, "bloque");
        assert_eq!(m[0].signature, "bloque fantasma (global) #ghost");
        assert_eq!(m[0].description, "Ghost notes\ntrack(\"g\", amen)");
        assert_eq!(m[0].insert, "track(\"${g}\", amen)\n");
        // En mitad de una expresión, no.
        let c = at_blocks("local x = fan|").unwrap();
        assert!(c.matches().is_empty());
    }

    #[test]
    fn methods_follow_the_type_of_the_receiver() {
        let c = at(&format!("{SONG}track(\"drums\", amen):|")).unwrap();
        let track: Vec<String> = api::functions(Receiver::Track)
            .map(|f| f.name.to_string())
            .collect();
        assert_eq!(
            labels(&c),
            track,
            "métodos de pista, en el orden del registro"
        );
        assert!(track.starts_with(&[
            "steps".into(),
            "melody".into(),
            "length".into(),
            "gain".into()
        ]));
        assert_eq!(c.matches()[0].kind, "método de pista");
        let c = at("local s = sample(\"amen.wav\")\ns:|").unwrap();
        assert_eq!(
            labels(&c),
            ["detect_bpm", "stretch", "slice_grid", "instrument", "slice"]
        );
        let c = at(&format!("{SONG}amen:s|")).unwrap();
        assert_eq!(labels(&c), ["slice_at", "set"], "cortes");
        let c = at("sample(\"amen.wav\"):slice(8):|").unwrap();
        let slices: Vec<String> = api::functions(Receiver::Slices)
            .map(|f| f.name.to_string())
            .collect();
        assert_eq!(labels(&c), slices, "métodos de cortes, del registro");
        assert!(slices.starts_with(&["count".into(), "slice_at".into()]));
    }

    #[test]
    fn chains_on_following_lines_and_every_bars() {
        let text = format!(
            "{SONG}track(\"drums\", amen)\n  :steps(\"1 . . .  . . . .  . . . .  . . . .\")\n  -- comentario\n  :f|"
        );
        let c = at(&text).unwrap();
        assert_eq!(labels(&c), ["fill", "fx", "freeze", "formant"]);
        let text = format!("{SONG}track(\"drums\", amen):every(4, function(c) c:|) end)");
        let c = at(&text).unwrap();
        assert_eq!(
            labels(&c),
            ["steps", "melody", "reverse", "pitch", "retrig", "gain"]
        );
        assert_eq!(c.matches()[0].kind, "método de compás");
    }

    #[test]
    fn unknown_receivers_offer_every_method_once() {
        let c = at("algo:|").unwrap();
        let l = labels(&c);
        assert_eq!(l.iter().filter(|n| *n == "steps").count(), 1);
        assert!(l.contains(&"slice".into()) && l.contains(&"reverse".into()));
    }

    #[test]
    fn fx_offers_effects_then_their_parameters_and_values() {
        let c = at(&format!("{SONG}track(\"d\", amen):fx(\"|")).unwrap();
        assert_eq!(
            labels(&c),
            [
                "filter",
                "lowpass",
                "highpass",
                "bitcrush",
                "compressor",
                "distortion",
                "gain",
                "eq",
                "dyneq",
                "duck",
                "flanger",
                "phaser",
                "chorus"
            ]
        );
        let c = at(&format!("{SONG}track(\"d\", amen):fx(\"bit|")).unwrap();
        assert_eq!(c.prefix, "bit");
        assert_eq!(labels(&c), ["bitcrush"]);

        let c = at(&format!("{SONG}track(\"d\", amen):fx(\"filter\", {{ |")).unwrap();
        assert_eq!(labels(&c), ["type", "cutoff", "q"]);
        assert_eq!(c.matches()[1].insert, "cutoff = ${3000}");
        let c = at(&format!(
            "{SONG}track(\"d\", amen):fx(\"bitcrush\", {{ bits = 4, d|"
        ))
        .unwrap();
        assert_eq!(labels(&c), ["downsample"]);
        // Valor de un parámetro: solo si tiene valores cerrados.
        let c = at(&format!(
            "{SONG}track(\"d\", amen):fx(\"filter\", {{ type = \"|"
        ))
        .unwrap();
        assert_eq!(labels(&c), ["lowpass", "highpass"]);
        // Tras `cutoff =` (se puede mover): ramp y lfo; tras `type =`, nada.
        let c = at(&format!(
            "{SONG}track(\"d\", amen):fx(\"filter\", {{ cutoff = |"
        ))
        .unwrap();
        assert_eq!(labels(&c), ["ramp", "lfo"]);
        assert!(
            at(&format!(
                "{SONG}track(\"d\", amen):fx(\"filter\", {{ type = |"
            ))
            .is_none()
        );
    }

    #[test]
    fn slice_fx_offers_labels_then_effects_then_parameters() {
        let all = ["kick", "snare", "hat"];
        let c = at(&format!("{SONG}amen:fx(\"|")).unwrap();
        assert_eq!(labels(&c), all);
        let c = at(&format!("{SONG}amen:fx(\"sn|")).unwrap();
        assert_eq!(
            (c.prefix.as_str(), labels(&c)),
            ("sn", vec!["snare".into()])
        );
        // En la lista también; tras un número, nada que ofrecer.
        let c = at(&format!("{SONG}amen:fx({{ 3, \"|")).unwrap();
        assert_eq!(labels(&c), all);
        assert!(at(&format!("{SONG}amen:fx(3|")).is_none());
        // El segundo, el efecto; luego la tabla de ese efecto.
        let c = at(&format!("{SONG}amen:fx(\"snare\", \"bit|")).unwrap();
        assert_eq!(labels(&c), ["bitcrush"]);
        assert!(
            c.matches()[0]
                .signature
                .starts_with("fx(cuál, \"bitcrush\"")
        );
        let c = at(&format!("{SONG}amen:fx({{ 1, \"snare\" }}, \"gain\", {{ |")).unwrap();
        assert_eq!(labels(&c), ["level"]);
        let c = at(&format!("{SONG}amen:fx(2, \"lowpass\", {{ cutoff = |")).unwrap();
        assert_eq!(labels(&c), ["ramp", "lfo"]);
        // En una pista, el primero sigue siendo el efecto.
        let c = at(&format!("{SONG}track(\"d\", amen):fx(\"gai|")).unwrap();
        assert_eq!(labels(&c), ["gain"]);
        // Los métodos de unos cortes ofrecen fx.
        let c = at(&format!("{SONG}amen:f|")).unwrap();
        assert_eq!(labels(&c), ["fx"]);
        let h = help(&format!("{SONG}amen:fx(\"snare\", \"bitcrush\", |")).unwrap();
        assert_eq!(h.signature, "cortes:fx(cuál, nombre, parámetros) → cortes");
        let h = help(&format!(
            "{SONG}amen:fx(\"snare\", \"bitcrush\", {{ bits = |"
        ))
        .unwrap();
        assert_eq!(h.signature, "cortes:fx(cuál, \"bitcrush\", { ... })");
        assert_eq!(h.description, "bits: resolución (1–16, por defecto 8)");
        let h = help(&format!("{SONG}amen:fx(|")).unwrap();
        assert_eq!(
            h.description,
            "cuál: número de corte (desde 1), etiqueta o lista de ellos"
        );
    }

    #[test]
    fn sample_offers_the_wavs_of_the_sample_folder() {
        let wavs = ["amen.wav", "think.wav"];
        let c = at_with("local a = sample(\"|", &wavs).unwrap();
        assert_eq!(labels(&c), ["amen.wav", "think.wav"]);
        let c = at_with("local a = sample(\"th|", &wavs).unwrap();
        assert_eq!(labels(&c), ["think.wav"]);
        assert_eq!(c.prefix, "th");
    }

    #[test]
    fn track_offers_defined_tracks_and_chance_its_effects() {
        let text =
            format!("{SONG}track(\"drums\", amen)\ntrack(\"kick\", amen:slice_at(1))\ntrack(\"|");
        assert_eq!(labels(&at(&text).unwrap()), ["drums", "kick"]);
        // Los alias (`stutter`) no se ofrecen.
        let c = at(&format!("{SONG}track(\"d\", amen):chance(0.2, \"s|")).unwrap();
        assert_eq!(labels(&c), ["slide"]);
        let c = at(&format!("{SONG}track(\"d\", amen):chance(0.2, \"|")).unwrap();
        assert_eq!(
            labels(&c),
            [
                "retrig", "reverse", "pitch", "gain", "mute", "accent", "slide"
            ]
        );
    }

    #[test]
    fn synth_offers_its_types_parameters_and_values() {
        let c = at(&format!("{SONG}local b = synth(\"|")).unwrap();
        assert_eq!(
            labels(&c),
            [
                "acid", "sub", "subharm", "sh101", "kick", "fm", "snare", "hat", "clap", "tom"
            ]
        );
        let c = at(&format!("{SONG}local b = synth(\"sub\", {{ wave = \"|")).unwrap();
        assert_eq!(labels(&c), ["sine", "triangle"]);
        let c = at(&format!("{SONG}local b = synth(\"acid\", {{ c|")).unwrap();
        assert_eq!(labels(&c), ["cutoff"]);
        let c = at(&format!("{SONG}local b = synth(\"acid\", {{ |")).unwrap();
        let all = labels(&c);
        assert!(all.contains(&"envmod".to_string()) && all.contains(&"glide".to_string()));
        let c = at(&format!("{SONG}local b = synth(\"acid\", {{ wave = \"|")).unwrap();
        assert_eq!(labels(&c), ["saw", "square"]);
        let h = help(&format!(
            "{SONG}local b = synth(\"acid\", {{ res = 0.|8 }})"
        ))
        .unwrap();
        assert_eq!(h.signature, "synth(\"acid\", { ... })");
        assert!(
            h.description.starts_with("res: resonancia"),
            "{}",
            h.description
        );
    }

    #[test]
    fn fm_offers_the_keys_of_an_operator() {
        let c = at(&format!("{SONG}local f = fm{{ ops = {{ {{ te|")).unwrap();
        assert_eq!(labels(&c), ["tecla"]);
        let c = at(&format!(
            "{SONG}local f = synth(\"fm\", {{ ops = {{ {{}}, {{ fi|"
        ))
        .unwrap();
        assert_eq!(labels(&c), ["fino", "fijo"]);
        let c = at(&format!("{SONG}local f = fm{{ niv|")).unwrap();
        assert_eq!(labels(&c), ["nivel1", "nivel2", "nivel3", "nivel4"]);
    }

    #[test]
    fn arp_offers_its_options_and_modes() {
        let c = at(&format!("{SONG}local a = arp(\"c3 eb3 g3\", {{ oct_|")).unwrap();
        assert_eq!(labels(&c), ["oct_modo"]);
        let c = at(&format!("{SONG}local a = arp(\"c3\", {{ modo = \"sube_|")).unwrap();
        assert_eq!(labels(&c), ["sube_baja", "sube_baja_sin"]);
        let h = help(&format!("{SONG}local a = arp(\"c3\", {{ swing = 5|8 }})")).unwrap();
        assert!(
            h.description.starts_with("swing: swing de las notas pares"),
            "{}",
            h.description
        );
    }

    #[test]
    fn kick_offers_its_parameters() {
        let c = at(&format!("{SONG}local b = kick{{ sweep_|")).unwrap();
        assert_eq!(labels(&c), ["sweep_t", "sweep_curve"]);
        let c = at(&format!("{SONG}local b = synth(\"kick\", {{ click_|")).unwrap();
        assert_eq!(labels(&c), ["click_t", "click_tone"]);
        let h = help(&format!("{SONG}local b = kick{{ choke = 1.|5 }}")).unwrap();
        assert!(
            h.description.starts_with("choke: el fundido"),
            "{}",
            h.description
        );
    }

    #[test]
    fn sh101_offers_its_parameters_and_values() {
        let c = at(&format!("{SONG}local b = sh101{{ glide_|")).unwrap();
        assert_eq!(labels(&c), ["glide_mode"]);
        let c = at(&format!("{SONG}local b = sh101{{ glide_mode = \"|")).unwrap();
        assert_eq!(labels(&c), ["off", "on", "auto"]);
        let c = at(&format!("{SONG}local b = sh101{{ sub_wave = \"|")).unwrap();
        assert_eq!(labels(&c), ["square", "tri", "sine", "pulse25"]);
        let c = at(&format!(
            "{SONG}local b = synth(\"sh101\", {{ lfo_wave = \"|"
        ))
        .unwrap();
        assert_eq!(labels(&c), ["tri", "square", "random"]);
        let h = help(&format!("{SONG}local b = sh101{{ res_comp = 0.|5 }}")).unwrap();
        assert!(
            h.description.starts_with("res_comp: devuelve los graves"),
            "{}",
            h.description
        );
    }

    #[test]
    fn subharm_offers_its_layers_and_their_keys() {
        let c = at(&format!("{SONG}local s = subharm{{ s|")).unwrap();
        assert_eq!(labels(&c), ["s1", "s2", "s3", "s4", "seed"]);
        let c = at(&format!("{SONG}local s = subharm{{ o1 = {{ |")).unwrap();
        assert_eq!(labels(&c), ["div", "rdiv", "pan", "level"]);
        let c = at(&format!("{SONG}local s = synth(\"subharm\", {{ s2 = {{ d|")).unwrap();
        assert_eq!(labels(&c), ["div"]);
        let h = help(&format!(
            "{SONG}local s = subharm{{ o1 = {{ div = 3|, pan = 0 }} }}"
        ))
        .unwrap();
        assert_eq!(h.signature, "subharm{ capa = { ... } }");
    }

    #[test]
    fn step_braces_offer_effects_then_their_parameters() {
        let c = at(&format!("{SONG}track(\"d\", amen):steps(\"1 . 2{{l|")).unwrap();
        let m = c.matches();
        let l = labels(&Context {
            prefix: c.prefix.clone(),
            candidates: m.clone(),
        });
        assert_eq!(l, ["lowpass", "lp"]);
        assert_eq!(m[1].insert, "lp=${3000}");
        // Tras la coma, los parámetros del efecto (sin sidechain).
        let c = at(&format!("{SONG}track(\"d\", amen):steps(\"1{{lp=800, |")).unwrap();
        assert_eq!(labels(&c), ["cutoff", "q"]);
        assert_eq!(c.candidates[1].insert, "q=${0.707}");
        let c = at(&format!("{SONG}track(\"d\", amen):steps(\"1{{filter,t|")).unwrap();
        assert_eq!(c.matches()[0].insert, "type=${lowpass}");
        // Tras `=` o fuera de las llaves, nada.
        assert!(at(&format!("{SONG}track(\"d\", amen):steps(\"1{{lp=8|")).is_none());
        // Tras cerrar las llaves, lo de siempre (las etiquetas del paso
        // siguiente), no los efectos.
        let after = at(&format!("{SONG}track(\"d\", amen):steps(\"1{{lp=800}} |"));
        assert!(after.is_none_or(|c| c.candidates.iter().all(|c| c.kind == "etiqueta")));
    }

    #[test]
    fn steps_offers_labels_for_the_step_being_written() {
        let c = at(&format!("{SONG}track(\"d\", amen):steps(\"kick . s|")).unwrap();
        assert_eq!(c.prefix, "s");
        assert_eq!(labels(&c), ["snare"]);
        assert_eq!(c.matches()[0].kind, "etiqueta");
        let c = at(&format!("{SONG}track(\"d\", amen):steps(\"|")).unwrap();
        assert_eq!(labels(&c), ["kick", "snare", "hat"]);
        let c = at(&format!("{SONG}x:every(2, function(c) c:steps(\"1 h|")).unwrap();
        assert_eq!(labels(&c), ["hat"]);
        // Tras un número o dentro de un sufijo, nada.
        assert!(at(&format!("{SONG}track(\"d\", amen):steps(\"1 . 3|")).is_none());
        assert!(at(&format!("{SONG}track(\"d\", amen):steps(\"kick^|")).is_none());
        // Sin etiquetas conocidas, nada.
        let lines = vec!["x:steps(\"k".to_string()];
        assert!(context(&lines, 0, 10, Vec::new, &[], &[]).is_none());
    }

    #[test]
    fn scales_offer_their_methods_names_and_tonics() {
        let c = at("local menor = scale(\"minor\")\nmenor:|").unwrap();
        assert_eq!(labels(&c), ["pitch", "melody"]);
        assert_eq!(c.matches()[0].kind, "método de escala");
        let c = at("scale(\"mi|").unwrap();
        assert_eq!(labels(&c), ["minor", "mixolydian", "minor_pentatonic"]);
        let c = at("scale(\"minor\", \"|").unwrap();
        assert_eq!(labels(&c).len(), api::NOTES.len());
        let h = help("scale(\"minor\"):mel|ody(\"1\")").unwrap();
        assert_eq!(h.signature, "escala:melody(grados [, golpe])");
    }

    #[test]
    fn fill_offers_its_effects() {
        let c = at(&format!("{SONG}track(\"d\", amen):fill(\"r|")).unwrap();
        assert_eq!(labels(&c), ["roll", "reverse"]);
        assert_eq!(c.matches()[0].kind, "efecto de fill");
        let h = help(&format!("{SONG}track(\"d\", amen):fill(\"roll\", |")).unwrap();
        assert_eq!(h.description, "n: cada cuántos compases (1 a 64)");
    }

    #[test]
    fn finds_labels_named_in_the_text() {
        let text = "amen:name(1, \"kick\"):name(3,'snare')\nb:name(2, \"12\") -- no vale\namen:name(4, \"kick\")";
        assert_eq!(text_labels(text), ["kick", "snare"]);
    }

    #[test]
    fn nothing_inside_steps_other_strings_comments_or_numbers() {
        assert!(at(&format!("{SONG}track(\"d\", amen):steps(\"1 . 2|")).is_none());
        // Una palabra sin etiqueta que empiece así: sin opciones.
        assert!(
            at(&format!("{SONG}track(\"d\", amen):steps(\"1 . z|\")"))
                .unwrap()
                .matches()
                .is_empty()
        );
        assert!(at("print(\"hola |").is_none());
        assert!(at("-- un comentario tr|").is_none());
        assert!(at("bpm(17|").is_none());
        assert!(at("math.fl|").is_none());
    }

    #[test]
    fn comments_with_accents_keep_positions() {
        let c =
            at("-- línea con tildes: ñandú\ntrack(\"d\", sample(\"a.wav\"):slice(2)):g|").unwrap();
        assert_eq!(labels(&c), ["gain", "grains"]);
    }

    fn help(text: &str) -> Option<Help> {
        let lines: Vec<String> = text.lines().map(String::from).collect();
        let (row, line) = lines
            .iter()
            .enumerate()
            .find(|(_, l)| l.contains('|'))
            .expect("falta el cursor |");
        let col = line[..line.find('|').unwrap()].chars().count();
        let lines: Vec<String> = lines.iter().map(|l| l.replace('|', "")).collect();
        help_at(&lines, row, col)
    }

    #[test]
    fn help_for_the_word_under_the_cursor() {
        let h = help("b|pm(170)").unwrap();
        assert_eq!(h.signature, "bpm(n)");
        assert_eq!(h.description, "Tempo en pulsos por minuto, de 20 a 400.");
        let h = help(&format!("{SONG}track(\"d\", amen):ga|in(0.5)")).unwrap();
        assert_eq!(h.signature, "pista:gain(g) → pista");
        // Mismo nombre en el compás de every: su propia ayuda.
        let h = help(&format!(
            "{SONG}track(\"d\", amen):every(2, function(c) c:gain|(1) end)"
        ))
        .unwrap();
        assert_eq!(h.signature, "c:gain(g) → compás");
        assert!(help("local x| = 1").is_none());
        assert!(help("-- bpm|").is_none());
    }

    #[test]
    fn help_for_the_call_around_the_cursor_and_its_parameter() {
        let h = help(&format!(
            "{SONG}track(\"d\", amen):chance(0.2, \"retrig\", |4)"
        ))
        .unwrap();
        assert_eq!(h.signature, "pista:chance(p, efecto [, valor]) → pista");
        assert_eq!(
            h.description,
            "valor: el valor del efecto, si lo lleva · retrig: Retrigger del golpe"
        );
        let h = help(&format!("{SONG}track(\"d\", amen):steps(\"1 . |")).unwrap();
        assert_eq!(
            h.description,
            "texto: pasos separados por espacios: 16, o los de :length(n)"
        );
        let h = help("local a = sample(\"am|").unwrap();
        assert_eq!(h.signature, "sample(ruta [, opciones]) → sample");
        // En la tabla de fx: el efecto y, sobre una clave, su rango.
        let h = help(&format!("{SONG}track(\"d\", amen):fx(\"filter\", {{ |")).unwrap();
        assert_eq!(h.signature, "fx(\"filter\", { ... })");
        assert!(
            h.description.ends_with("Parámetros: type, cutoff, q"),
            "{}",
            h.description
        );
        let h = help(&format!(
            "{SONG}track(\"d\", amen):fx(\"filter\", {{ cutoff = |"
        ))
        .unwrap();
        assert_eq!(
            h.description,
            "cutoff: frecuencia de corte en Hz (20–20000, obligatorio)"
        );
        let h = help(&format!(
            "{SONG}track(\"d\", amen):fx(\"bitcrush\", {{ bits = 4, downsample = |"
        ))
        .unwrap();
        assert_eq!(
            h.description,
            "downsample: repite cada muestra n veces (1–64, por defecto 1)"
        );
        assert!(help("print(1, |").is_none());
    }

    #[test]
    fn finds_track_names_and_locals() {
        let text = "local a, b = 1, 2\nlocal function f() end\ntrack('x', a)\nmytrack(\"no\")\ntrack(\"y\")";
        assert_eq!(track_names(text), ["x", "y"]);
        assert_eq!(locals(text), ["a", "b", "f"]);
    }
}
