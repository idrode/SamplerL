//! Efectos de un paso (`3{lp=800,q=4}{crush=6}` en `steps`): de lo escrito
//! ([`engine::notation::WrittenFx`]) a la cadena del motor, con los
//! efectos, alias, parámetros y valores del registro de la API (los mismos
//! que `:fx`). Un valor puede ser una rampa del golpe (`200>4000` dura el
//! paso, `200>4000:4` cuatro pasos) si el parámetro admite curvas.

use engine::notation::{FxValue, StepBraces, WrittenFx};
use engine::synth::{KickNote, SubNote};
use engine::{Automation, Curve, HitShape, SliceFx};

use crate::api;
use crate::{FxArg, build_fx};

/// Como [`resolve`], con `{mod=nombre}` (el mod set del paso, de los de
/// `names`): va solo o con los efectos de las demás llaves.
pub fn resolve_with_mods(written: &[WrittenFx], names: &[String]) -> Result<StepBraces, String> {
    let (mods, rest): (Vec<&WrittenFx>, Vec<&WrittenFx>) =
        written.iter().partition(|w| w.name == "mod");
    let Some(first) = mods.first() else {
        return resolve(written);
    };
    if mods.len() > 1 {
        return Err("{mod}: un paso lleva un solo mod set".into());
    }
    if !first.params.is_empty() {
        return Err("{mod}: va solo en sus llaves: {mod=nombre}".into());
    }
    let name = match &first.main {
        Some(FxValue::Word(w)) => w.clone(),
        _ => return Err("{mod}: lleva el nombre de un mod set: {mod=pluck}".into()),
    };
    let index = crate::modsets::index_of(names, &name).ok_or_else(|| {
        if names.is_empty() {
            format!("{{mod={name}}}: no hay ningún mod set «{name}» (defínelo antes con mod(\"{name}\", {{ ... }}))")
        } else {
            format!(
                "{{mod={name}}}: no hay ningún mod set «{name}» (hay: {})",
                names.join(", ")
            )
        }
    })?;
    let rest: Vec<WrittenFx> = rest.into_iter().cloned().collect();
    let rest = if rest.is_empty() {
        None
    } else {
        Some(Box::new(resolve(&rest)?))
    };
    Ok(StepBraces::Mod(index, rest))
}

/// Lo de las llaves de un paso, o el error (sin línea: la pone quien lee
/// el patrón): si todas las claves son del bloque sub (`sub`, `sub_div`,
/// `sub_wave`, `sub_pan`, `sub_drive`), lo que cambia del sub de su nota
/// (de un sintetizador; [`sub_note`]); si no, una cadena de efectos
/// ([`effects`]). Qué vale en cada pista lo dice la carga.
pub fn resolve(written: &[WrittenFx]) -> Result<StepBraces, String> {
    let spread = |v: &FxValue| matches!(v, FxValue::Spread { .. });
    if written
        .iter()
        .any(|w| w.main.as_ref().is_some_and(spread) || w.params.iter().any(|(_, v)| spread(v)))
    {
        let (ramp, rest) = ratchet(written)?;
        let rest = if rest.is_empty() {
            None
        } else {
            Some(Box::new(resolve(&rest)?))
        };
        return Ok(StepBraces::Ratchet(ramp, rest));
    }
    let is_hit = |k: &str| api::STEP_SHAPE_KEYS.contains(&k);
    if written.iter().any(|w| is_hit(&w.name)) {
        let (shape, others): (Vec<&WrittenFx>, Vec<&WrittenFx>) =
            written.iter().partition(|w| is_hit(&w.name));
        let hit = hit_shape(&shape)?;
        let others: Vec<WrittenFx> = others.into_iter().cloned().collect();
        let fx = if others.is_empty() {
            None
        } else {
            match resolve(&others)? {
                StepBraces::Fx(chain) => Some(chain),
                _ => {
                    return Err(
                        "el sub de la nota no va con la forma del corte (dur, fit...)".into(),
                    );
                }
            }
        };
        return Ok(StepBraces::Hit { fx, hit });
    }
    let keys = || {
        written.iter().flat_map(|w| {
            std::iter::once(w.name.as_str()).chain(w.params.iter().map(|(k, _)| k.as_str()))
        })
    };
    // Las de la percusión, por su nombre (las que no son de un efecto ni
    // del bombo, y `{open}`): con ellas, también `decay`, `cutoff`, `hp`...
    let is_drum_only = |k: &str| {
        api::DRUM_STEP_KEYS.contains(&k)
            && !api::KICK_STEP_KEYS.contains(&k)
            && api::effect(k).is_none()
    };
    if written.iter().any(|w| is_drum_only(&w.name)) {
        return drum_note(written).map(StepBraces::Drum);
    }
    // Las del bombo, por su nombre (`{cutoff=800}`; en `{lp,cutoff=900}`,
    // `cutoff` es del filtro).
    if written
        .iter()
        .any(|w| api::KICK_STEP_KEYS.contains(&w.name.as_str()))
    {
        return kick_note(written).map(StepBraces::Kick);
    }
    let is_sub = |k: &str| api::SUB_BLOCK_PARAMS.iter().any(|p| p.name == k);
    if keys().all(is_sub) {
        return sub_note(written).map(StepBraces::Sub);
    }
    if let Some(k) = keys().find(|k| is_sub(k)) {
        return Err(format!(
            "{{{k}}}: el sub de la nota va en sus propias llaves, sin efectos ({{sub=0.5,sub_div=3}})"
        ));
    }
    effects(written).map(StepBraces::Fx)
}

/// Lo que cambia de la forma del corte en las llaves de un paso
/// (`{dur=1/8,fit=loop}`, `{loop_start=40,loop_end=120}`): las claves de
/// [`api::STEP_SHAPE_KEYS`], con los rangos del motor.
pub fn hit_shape(written: &[&WrittenFx]) -> Result<HitShape, String> {
    let mut hit = HitShape::default();
    let mut seen: Vec<&str> = Vec::new();
    for w in written {
        let Some(main) = &w.main else {
            return Err(format!("{{{}}}: falta el valor ({}=...)", w.name, w.name));
        };
        let values = std::iter::once((w.name.as_str(), main))
            .chain(w.params.iter().map(|(k, v)| (k.as_str(), v)));
        for (key, value) in values {
            let who = format!("{{{key}}}");
            if !api::STEP_SHAPE_KEYS.contains(&key) {
                return Err(format!(
                    "{who}: la forma del corte va en sus propias llaves, sin efectos (admite: {})",
                    api::STEP_SHAPE_KEYS.join(", ")
                ));
            }
            if seen.contains(&key) {
                return Err(format!("{who}: {key} repetido"));
            }
            seen.push(key);
            let ms = || match value {
                FxValue::Number(n) => Ok(*n),
                FxValue::Ramp { .. } => Err(format!(
                    "{who}: {key} no admite rampas: cada golpe lo lee al nacer"
                )),
                _ => Err(format!("{who}: {key} es un número")),
            };
            match key {
                "dur" => {
                    let dur = match value {
                        FxValue::Number(ms) => engine::Dur::Ms(*ms),
                        FxValue::Fraction(n, d) => engine::Dur::Note { num: *n, den: *d },
                        FxValue::Spread { .. } => {
                            return Err(format!(
                                "{who}: a..b recorre un redoble: solo en vol, pitch y las claves del golpe"
                            ));
                        }
                        FxValue::Word(w) => dur_text(w).map_err(|e| format!("{who}: {e}"))?,
                        FxValue::Ramp { .. } => {
                            return Err(format!("{who}: dur no admite rampas"));
                        }
                    };
                    dur.validate().map_err(|e| format!("{who}: {e}"))?;
                    hit.dur = Some(dur);
                }
                "fit" => {
                    let FxValue::Word(word) = value else {
                        return Err(format!("{who}: fit es trim, stretch o loop"));
                    };
                    hit.fit = Some(
                        fit_word(word)
                            .ok_or_else(|| format!("{who}: fit es trim, stretch o loop"))?,
                    );
                }
                "formant" => hit.formant = Some(ms()?),
                "smear" => hit.smear = Some(ms()?),
                "warp" => {
                    hit.warp =
                        Some(engine::Warp::midpoint(ms()?).map_err(|e| format!("{who}: {e}"))?);
                }
                "bend" => hit.bend = Some(ms()?),
                "bend_time" => hit.bend_ms = Some(ms()?),
                "rev" => {
                    hit.reverse = Some(match value {
                        FxValue::Number(n) if *n == 0.0 => false,
                        FxValue::Number(n) if *n == 1.0 => true,
                        FxValue::Word(w) if w == "true" => true,
                        FxValue::Word(w) if w == "false" => false,
                        _ => return Err(format!("{who}: rev es 1 o 0")),
                    });
                }
                "loop_start" => hit.loop_start_ms = Some(ms()?),
                "loop_end" => hit.loop_end_ms = Some(ms()?),
                _ => unreachable!("solo claves de la forma"),
            }
        }
    }
    engine::SliceShape::DEFAULT
        .with_hit(&hit)
        .validate()
        .map_err(|e| format!("{{{}}}: {e}", written[0].name))?;
    Ok(hit)
}

/// `fit`: `trim`, `stretch` o `loop`.
pub fn fit_word(word: &str) -> Option<engine::Fit> {
    match word {
        "trim" => Some(engine::Fit::Trim),
        "stretch" => Some(engine::Fit::Stretch),
        "loop" => Some(engine::Fit::Loop),
        _ => None,
    }
}

/// Una duración escrita: `"1/8"` (figura: fracción de redonda), `"2
/// compases"`, `"1 compás"`, `"2 bars"` o `"2bars"` (compases del compás
/// que suena).
pub fn dur_text(text: &str) -> Result<engine::Dur, String> {
    let text = text.trim();
    let wrong = || {
        format!(
            "dur = \"{text}\": una duración es ms (un número), una figura (\"1/8\") o compases (\"2 compases\")"
        )
    };
    if let Some((n, d)) = text.split_once('/') {
        let int = |t: &str| t.trim().parse::<u16>().ok();
        return match (int(n), int(d)) {
            (Some(num), Some(den)) => Ok(engine::Dur::Note { num, den }),
            _ => Err(wrong()),
        };
    }
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let unit = text[digits..].trim();
    let n: u16 = text[..digits].parse().map_err(|_| wrong())?;
    match unit {
        "compases" | "compás" | "compas" | "bars" | "bar" => Ok(engine::Dur::Bars(n)),
        _ => Err(wrong()),
    }
}

/// Lo que cambia del sub de una nota (`{sub=0.5,sub_div=3}`), con los
/// rangos del motor.
pub fn sub_note(written: &[WrittenFx]) -> Result<SubNote, String> {
    let mut sub = SubNote::default();
    let mut seen: Vec<String> = Vec::new();
    for w in written {
        let values = w
            .main
            .iter()
            .map(|v| (w.name.as_str(), v))
            .chain(w.params.iter().map(|(k, v)| (k.as_str(), v)));
        for (key, value) in values {
            let who = format!("{{{key}}}");
            if seen.iter().any(|k| k == key) {
                return Err(format!("{who}: {key} repetido"));
            }
            seen.push(key.to_string());
            let number = || match value {
                FxValue::Number(n) => Ok(*n),
                FxValue::Ramp { .. } => Err(format!(
                    "{who}: {key} no admite rampas: cada nota lo lee al nacer"
                )),
                FxValue::Spread { .. } => Err(format!(
                    "{who}: a..b recorre un redoble: solo en vol, pitch y las claves del golpe"
                )),
                FxValue::Word(w) => Err(format!("{who}: {key} es un número, no \"{w}\"")),
                FxValue::Fraction(n, d) => Err(format!("{who}: {key} es un número, no {n}/{d}")),
            };
            match key {
                "sub" => sub.level = Some(number()?),
                "sub_pan" => sub.pan = Some(number()?),
                "sub_drive" => sub.drive = Some(number()?),
                "sub_div" => {
                    let n = number()?;
                    if n.fract() != 0.0 || !(1.0..=engine::synth::MAX_SUB_DIV as f32).contains(&n) {
                        return Err(format!("{who}: sub_div es un entero de 1 a 16"));
                    }
                    sub.div = Some(n as u8);
                }
                "sub_wave" => {
                    let FxValue::Word(name) = value else {
                        return Err(format!("{who}: sub_wave es square, tri, sine o pulse25"));
                    };
                    sub.wave = Some(sub_wave(name).ok_or_else(|| {
                        format!("{who}: sub_wave es square, tri, sine o pulse25")
                    })?);
                }
                _ => unreachable!("solo claves del sub"),
            }
            if key == "sub" && !w.params.is_empty() && w.name != "sub" {
                unreachable!();
            }
        }
    }
    sub.validate().map_err(|e| format!("{{sub}}: {e}"))?;
    Ok(sub)
}

/// Lo que cambia del golpe de un bombo (`{decay=120,sweep=400}`, y
/// `{lp=800}` como su `cutoff`), con los rangos del motor.
pub fn kick_note(written: &[WrittenFx]) -> Result<KickNote, String> {
    let mut kick = KickNote::default();
    let mut seen: Vec<&str> = Vec::new();
    for w in written {
        // `{lp=800}` junto a las del bombo: su paso bajo.
        let lowpass = api::effect(&w.name).is_some_and(|e| e.name == "lowpass");
        if lowpass && !w.params.is_empty() {
            return Err(format!(
                "{{{}}}: en un bombo, {{lp=...}} es su paso bajo, sin q ni otros parámetros",
                w.name
            ));
        }
        let values = w
            .main
            .iter()
            .map(|v| (if lowpass { "cutoff" } else { w.name.as_str() }, v))
            .chain(w.params.iter().map(|(k, v)| (k.as_str(), v)));
        if w.main.is_none() {
            return Err(format!("{{{}}}: falta el valor ({}=...)", w.name, w.name));
        }
        for (key, value) in values {
            let who = format!("{{{key}}}");
            if !api::KICK_STEP_KEYS.contains(&key) {
                return Err(format!(
                    "{who}: el golpe de un bombo va en sus propias llaves, sin efectos (admite: {}, y lp)",
                    api::KICK_STEP_KEYS.join(", ")
                ));
            }
            if seen.contains(&key) {
                return Err(format!("{who}: {key} repetido"));
            }
            seen.push(key);
            let n = match value {
                FxValue::Number(n) => *n,
                FxValue::Ramp { .. } => {
                    return Err(format!(
                        "{who}: {key} no admite rampas: cada golpe lo lee al nacer"
                    ));
                }
                FxValue::Spread { .. } => {
                    return Err(format!(
                        "{who}: a..b recorre un redoble: solo en vol, pitch y las claves del golpe"
                    ));
                }
                FxValue::Word(w) => return Err(format!("{who}: {key} es un número, no \"{w}\"")),
                FxValue::Fraction(a, b) => {
                    return Err(format!("{who}: {key} es un número, no {a}/{b}"));
                }
            };
            let p = engine::synth::kick::param(key).expect("cada clave del paso es del bombo");
            if !(p.min..=p.max).contains(&n) {
                return Err(format!("{who}: {key} va de {} a {}", p.min, p.max));
            }
            let slot = match key {
                "sweep" => &mut kick.sweep,
                "sweep_t" => &mut kick.sweep_t,
                "decay" => &mut kick.decay,
                "tail" => &mut kick.tail,
                "click" => &mut kick.click,
                _ => &mut kick.cutoff,
            };
            *slot = Some(n);
        }
    }
    kick.validate().map_err(|e| format!("{{kick}}: {e}"))?;
    Ok(kick)
}

/// Las rampas a lo largo de un redoble de unas llaves (`vol=0.3..1`,
/// `pitch=0..7`, y las claves del golpe de un bombo o una percusión) y lo
/// demás, para leerlo como siempre. A qué instrumento van lo dice la
/// carga ([`engine::ratchet::Ramp::target`]).
pub fn ratchet(written: &[WrittenFx]) -> Result<(engine::ratchet::Ramp, Vec<WrittenFx>), String> {
    let mut ramp = engine::ratchet::Ramp::default();
    let mut rest = Vec::new();
    for w in written {
        let mut kept: Vec<(String, FxValue)> = Vec::new();
        let mut head = None;
        let pairs = w
            .main
            .iter()
            .map(|v| (w.name.as_str(), v, true))
            .chain(w.params.iter().map(|(k, v)| (k.as_str(), v, false)));
        for (key, value, is_head) in pairs {
            let FxValue::Spread { from, to } = *value else {
                if is_head {
                    head = Some(value.clone());
                } else {
                    kept.push((key.to_string(), value.clone()));
                }
                continue;
            };
            let who = format!("{{{key}={from}..{to}}}");
            match key {
                "vol" => {
                    if ramp.gain.replace((from, to)).is_some() {
                        return Err(format!("{who}: vol repetido"));
                    }
                }
                "pitch" => {
                    if ramp.semitones.replace((from, to)).is_some() {
                        return Err(format!("{who}: pitch repetido"));
                    }
                }
                _ => {
                    let lowpass = api::effect(key).is_some_and(|e| e.name == "lowpass");
                    let index = if lowpass {
                        Some(engine::synth::CUTOFF)
                    } else if let Some(k) = kick_param(key) {
                        Some(k)
                    } else {
                        ramp.drum_only = true;
                        drum_param(key)
                    };
                    let Some(index) = index.filter(|_| key != "open") else {
                        return Err(format!(
                            "{who}: a lo largo de un redoble van vol, pitch y lo que el paso \
                             cambia del golpe de un bombo o una percusión (decay, snap...)"
                        ));
                    };
                    ramp.put(index, from, to)
                        .map_err(|e| format!("{who}: {e}"))?;
                }
            }
        }
        // Lo que no es rampa, con la forma que tenía.
        match (head, w.main.is_none()) {
            (Some(main), _) => rest.push(WrittenFx {
                name: w.name.clone(),
                main: Some(main),
                params: kept,
            }),
            (None, true) => rest.push(WrittenFx {
                name: w.name.clone(),
                main: None,
                params: kept,
            }),
            (None, false) if !kept.is_empty() => {
                let (name, main) = kept.remove(0);
                rest.push(WrittenFx {
                    name,
                    main: Some(main),
                    params: kept,
                });
            }
            (None, false) => {}
        }
    }
    Ok((ramp, rest))
}

/// El parámetro del núcleo de la clave `key` del golpe de un bombo.
fn kick_param(key: &str) -> Option<usize> {
    use engine::synth::*;
    Some(match key {
        "sweep" => SWEEP,
        "sweep_t" => SWEEP_TIME,
        "decay" => KICK_DECAY,
        "tail" => TAIL,
        "click" => CLICK,
        "cutoff" => CUTOFF,
        _ => return None,
    })
}

/// El parámetro del núcleo de la clave `key` de la percusión (el mismo en
/// la caja, el charles y las palmas: lo comprueba un test).
pub fn drum_param(key: &str) -> Option<usize> {
    use engine::synth::preset::Target;
    [
        &engine::synth::snare::PARAMS[..],
        &engine::synth::hat::PARAMS[..],
        &engine::synth::clap::PARAMS[..],
    ]
    .into_iter()
    .flatten()
    .find(|p| p.name == key)
    .and_then(|p| match p.target {
        Target::Param(k) => Some(k),
        _ => None,
    })
}

/// Lo que cambia del golpe de una percusión (`{snap=1,snap_decay=40}`,
/// `{open}`, y `{lp=800}` como su `cutoff` o `{hp=8000}` como su paso alto),
/// con los rangos del motor. Qué claves valen en cada instrumento lo
/// comprueba la carga.
pub fn drum_note(written: &[WrittenFx]) -> Result<engine::synth::perc::DrumNote, String> {
    let mut drum = engine::synth::perc::DrumNote::default();
    let mut seen: Vec<&str> = Vec::new();
    for w in written {
        if w.name == "open" {
            match &w.main {
                None | Some(FxValue::Number(_)) => {}
                _ => return Err("{open}: va solo ({open}) o con 1 o 0 ({open=1})".into()),
            }
            if seen.contains(&"open") {
                return Err("{open}: open repetido".into());
            }
            drum.open = !matches!(w.main, Some(FxValue::Number(n)) if n == 0.0);
            seen.push("open");
            // Lo que sigue (`{open,decay_abierto=200}`), como cualquier otra
            // clave del golpe.
            if !w.params.is_empty() {
                let rest = WrittenFx {
                    name: w.params[0].0.clone(),
                    main: Some(w.params[0].1.clone()),
                    params: w.params[1..].to_vec(),
                };
                let more = drum_note(std::slice::from_ref(&rest))?;
                for &(k, v) in more.values() {
                    if drum.get(k as usize).is_some() {
                        return Err(format!("{{{}}}: repetido", preset_key(k as usize)));
                    }
                    drum.put(k as usize, v)
                        .map_err(|e| format!("{{open}}: {e}"))?;
                }
            }
            continue;
        }
        // `{lp=800}` junto a las de la percusión: su paso bajo.
        let lowpass = api::effect(&w.name).is_some_and(|e| e.name == "lowpass");
        let highpass = api::effect(&w.name).is_some_and(|e| e.name == "highpass");
        if (lowpass || highpass) && !w.params.is_empty() {
            return Err(format!(
                "{{{}}}: en una percusión, {{{}=...}} es su filtro, sin q ni otros parámetros",
                w.name, w.name
            ));
        }
        let Some(main) = &w.main else {
            return Err(format!("{{{}}}: falta el valor ({}=...)", w.name, w.name));
        };
        let head = if lowpass {
            "cutoff"
        } else if highpass {
            "hp"
        } else {
            w.name.as_str()
        };
        let values =
            std::iter::once((head, main)).chain(w.params.iter().map(|(k, v)| (k.as_str(), v)));
        for (key, value) in values {
            let who = format!("{{{key}}}");
            if key == "open" {
                return Err("{open}: va en su propia llave: {open,decay=...} o {open}".into());
            }
            if !api::DRUM_STEP_KEYS.contains(&key) {
                return Err(format!(
                    "{who}: el golpe de una percusión va en sus propias llaves, sin efectos (admite: {}, y lp)",
                    api::DRUM_STEP_KEYS.join(", ")
                ));
            }
            if seen.contains(&key) {
                return Err(format!("{who}: {key} repetido"));
            }
            seen.push(key);
            let n = match value {
                FxValue::Number(n) => *n,
                FxValue::Ramp { .. } => {
                    return Err(format!(
                        "{who}: {key} no admite rampas del golpe: cada golpe lo lee al nacer"
                    ));
                }
                FxValue::Spread { .. } => {
                    return Err(format!(
                        "{who}: a..b recorre un redoble: solo en vol, pitch y las claves del golpe"
                    ));
                }
                FxValue::Word(w) => return Err(format!("{who}: {key} es un número, no \"{w}\"")),
                FxValue::Fraction(a, b) => {
                    return Err(format!("{who}: {key} es un número, no {a}/{b}"));
                }
            };
            let k = drum_param(key).expect("cada clave del paso es de la percusión");
            let p = &engine::synth::PARAMS[k];
            let (lo, hi) = drum_range(key);
            if !(lo..=hi).contains(&n) {
                return Err(format!("{who}: {key} va de {lo} a {hi}"));
            }
            debug_assert!((p.min..=p.max).contains(&n));
            drum.put(k, n).map_err(|e| format!("{who}: {e}"))?;
        }
    }
    drum.validate().map_err(|e| format!("{{drum}}: {e}"))?;
    Ok(drum)
}

/// La clave por paso de la percusión que va al parámetro del núcleo `k`.
fn preset_key(k: usize) -> &'static str {
    api::DRUM_STEP_KEYS
        .iter()
        .copied()
        .find(|n| drum_param(n) == Some(k))
        .unwrap_or("?")
}

/// El rango de la clave `key` de la percusión (el más amplio entre los
/// instrumentos que la tienen).
pub fn drum_range(key: &str) -> (f32, f32) {
    [
        &engine::synth::snare::PARAMS[..],
        &engine::synth::hat::PARAMS[..],
        &engine::synth::clap::PARAMS[..],
    ]
    .into_iter()
    .flatten()
    .filter(|p| p.name == key)
    .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.min), hi.max(p.max))
    })
}

/// La forma de onda del sub por su nombre (`tri` o `triangle`).
pub fn sub_wave(name: &str) -> Option<engine::synth::Wave> {
    use engine::synth::Wave;
    match name {
        "square" => Some(Wave::Square),
        "tri" | "triangle" => Some(Wave::Triangle),
        "sine" => Some(Wave::Sine),
        "pulse25" => Some(Wave::Pulse25),
        _ => None,
    }
}

/// La cadena de efectos de un paso, o el error.
pub fn effects(written: &[WrittenFx]) -> Result<SliceFx, String> {
    let mut chain = Vec::new();
    let mut automation = Vec::new();
    for w in written {
        let effect = api::effect(&w.name).ok_or_else(|| {
            let known: Vec<String> = api::EFFECTS
                .iter()
                .map(|e| match e.aliases {
                    [] => e.name.to_string(),
                    aliases => format!("{} ({})", e.name, aliases.join(", ")),
                })
                .collect();
            format!(
                "{{{}}}: el efecto no existe (hay: {})",
                w.name,
                known.join(", ")
            )
        })?;
        let who = format!("{{{}}}", w.name);
        if matches!(effect.name, "flanger" | "chorus") {
            return Err(format!(
                "{who}: el {} no va en un paso: va en la pista o el grupo (pista:fx(\"{}\", ...)); su línea de retardo no cabe en cada voz",
                effect.name, effect.name
            ));
        }
        if effect.name == "duck" {
            return Err(format!(
                "{who}: el sidechain no va en un paso: va en la pista (pista:sidechain)"
            ));
        }
        let mut values: Vec<(&str, &FxValue)> = Vec::new();
        if let Some(main) = &w.main {
            let param = effect
                .main_param()
                .ok_or_else(|| format!("{who}: este efecto no tiene un valor principal"))?;
            values.push((param.name, main));
        }
        for (key, value) in &w.params {
            values.push((key.as_str(), value));
        }
        for (i, (key, value)) in values.iter().enumerate() {
            let Some(param) = effect.param(key) else {
                let known: Vec<&str> = effect.params.iter().map(|p| p.name).collect();
                return Err(format!(
                    "{who}: parámetro desconocido \"{key}\" (admite: {})",
                    known.join(", ")
                ));
            };
            if values[..i].iter().any(|(k, _)| k == key) {
                return Err(format!("{who}: {key} repetido"));
            }
            if param.name == "sidechain" {
                return Err(format!(
                    "{who}: el EQ dinámico de un paso no puede escuchar otra pista (sidechain)"
                ));
            }
            if let (FxValue::Ramp { .. }, api::Auto::No(why)) = (value, param.automate) {
                return Err(format!("{who}: {key} no admite rampas: {why}"));
            }
        }
        let arg = |key: &str| -> Result<Option<FxArg>, String> {
            Ok(values
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| match v {
                    FxValue::Number(n) => FxArg::Number(*n),
                    FxValue::Word(w) => FxArg::Text(w.clone()),
                    FxValue::Fraction(n, d) => FxArg::Text(format!("{n}/{d}")),
                    FxValue::Spread { from, to } => FxArg::Text(format!("{from}..{to}")),
                    FxValue::Ramp { from, to, steps } => FxArg::Curve(Curve::Hit {
                        from: *from,
                        to: *to,
                        steps: steps.unwrap_or(1.0),
                    }),
                }))
        };
        let (fx, curves) = build_fx(effect.name, &arg).map_err(|e| step_message(&who, e))?;
        if chain.len() == engine::MAX_FX {
            return Err(format!(
                "un paso tiene como mucho {} efectos",
                engine::MAX_FX
            ));
        }
        for (key, curve) in curves {
            let param = fx
                .param_index(&key)
                .ok_or_else(|| format!("{who}: {key} no admite rampas"))?;
            automation.push(Automation {
                fx: chain.len(),
                param,
                curve,
            });
        }
        chain.push(fx);
    }
    SliceFx::new(&chain, &automation).map_err(|e| format!("efectos del paso: {e}"))
}

/// Los mensajes de `build_fx` hablan de `fx("lowpass")`: en un paso, del
/// efecto tal como se escribió.
fn step_message(who: &str, message: String) -> String {
    match message.split_once("): ") {
        Some((head, rest)) if head.starts_with("fx(") => format!("{who}: {rest}"),
        _ => message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::notation::parse_step_with;

    fn step(token: &str) -> Result<engine::Step, String> {
        parse_step_with(token, &[], Some(&resolve)).map(|s| s.expect("un golpe"))
    }

    #[test]
    fn names_aliases_main_values_and_keys() {
        let s = step("3{lp=800,q=4}{crush=6}").unwrap();
        let fx = s.fx.unwrap();
        let chain: Vec<engine::Fx> = fx.effects().copied().collect();
        assert_eq!(
            chain,
            [
                engine::Fx::Filter {
                    kind: engine::FilterKind::LowPass,
                    cutoff_hz: 800.0,
                    q: 4.0
                },
                engine::Fx::bitcrush(6, 1),
            ]
        );
        assert_eq!(s.slice, 2);
        // Con sufijos antes y después, y espacios dentro de las llaves.
        let s = step("2'{ hp = 300 }^7").unwrap();
        assert!(s.reverse && s.semitones == 7.0);
        assert_eq!(
            s.fx.unwrap().effects().next(),
            Some(&engine::Fx::highpass(300.0))
        );
        let s = step("1{filter,type=highpass,cutoff=500}").unwrap();
        assert_eq!(
            s.fx.unwrap().effects().next(),
            Some(&engine::Fx::highpass(500.0))
        );
    }

    #[test]
    fn ramps_of_the_hit() {
        let s = step("1{lp=200>4000:4}").unwrap();
        let fx = s.fx.unwrap();
        let a: Vec<&Automation> = fx.automations().collect();
        assert_eq!(
            a[0].curve,
            Curve::Hit {
                from: 200.0,
                to: 4000.0,
                steps: 4.0
            }
        );
        // El valor fijo es su principio.
        assert_eq!(fx.effects().next(), Some(&engine::Fx::lowpass(200.0)));
        let s = step("1{drive=2>20}").unwrap();
        let fx = s.fx.unwrap();
        assert_eq!(
            fx.automations().next().unwrap().curve,
            Curve::Hit {
                from: 2.0,
                to: 20.0,
                steps: 1.0
            }
        );
    }

    #[test]
    fn errors_say_what_is_wrong() {
        let error = |t: &str| step(t).unwrap_err();
        assert!(
            error("1{zap=3}").contains("{zap}: el efecto no existe (hay: filter, lowpass (lp)")
        );
        assert!(error("1{lp=800,zz=1}").contains("{lp}: parámetro desconocido \"zz\""));
        assert!(error("1{lp=5}").contains("{lp}: frecuencia de corte fuera de rango"));
        assert!(error("1{filter,type=200>300,cutoff=4}").contains("type no admite rampas"));
        assert!(error("1{dyneq=100,sidechain=kick}").contains("no puede escuchar otra pista"));
        assert!(error("1{lp=800").contains("falta }"));
        assert!(error("1{}").contains("efecto vacío"));
        assert!(error("1{lp=}").contains("falta el valor de lp"));
        assert!(error("1{lp=1>}").contains("una rampa es desde>hasta"));
        assert!(error("1{lp=1>2:0}").contains("tras : van los pasos"));
        assert!(error("1{lp=200,cutoff=300}").contains("cutoff repetido"));
        assert!(error("1{lp=800}{hp=90}{crush}{comp}{gain}").contains("como mucho 4 efectos"));
        // Sin quien los resuelva (fuera del script), un error claro.
        assert!(
            engine::notation::parse_step("1{lp=800}")
                .unwrap_err()
                .contains("solo valen en steps(\"...\") de una pista de cortes")
        );
    }
}
