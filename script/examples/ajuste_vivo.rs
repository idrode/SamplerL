//! Qué números de las recetas (`scripts/ejemplos/`) suenan en vivo al
//! ajustarlos con el ratón: cada literal decimal se mueve un paso (un
//! sesentavo de su rango si el registro lo da; si no, una unidad en los
//! enteros y la última cifra en los decimales) y la evaluación en sombra dice
//! cuándo se oiría. Como en la interfaz, sin semilla fija.
//!
//!     cargo run --release -p script --example ajuste_vivo

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use script::ScriptHost;
use script::lint::{NumberAt, number_at};
use script::shadow::{Shadow, Verdict, When};

fn nudge(text: &str, spec: Option<script::api::Numeric>) -> String {
    let value: f64 = text.parse().unwrap_or(0.0);
    let decimals = text.split_once('.').map_or(0, |(_, d)| d.len());
    let step = match spec {
        Some(s) if s.integer => ((s.max - s.min) / 60.0).round().max(1.0),
        Some(s) => (s.max - s.min) / 60.0,
        None if decimals == 0 => 1.0,
        None => 10f64.powi(-(decimals as i32)),
    };
    let mut next = value + step;
    if let Some(s) = spec
        && next > s.max
    {
        next = value - step;
    }
    let shown = format!("{next:.*}", decimals.max(if step < 1.0 { 3 } else { 0 }));
    if shown.contains('.') {
        shown
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        shown
    }
}

fn main() {
    let dir = Path::new("scripts/ejemplos");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "lua"))
        .collect();
    paths.sort();
    let (mut total, mut counts) = (0usize, BTreeMap::<String, usize>::new());
    let mut reasons = BTreeMap::<String, usize>::new();
    let mut took = Duration::ZERO;
    let mut evals = 0u32;
    for path in paths {
        let source = std::fs::read_to_string(&path).unwrap();
        let (mut controller, _engine) = engine::new_engine(48_000);
        let mut host = ScriptHost::new(48_000);
        if host.load(&mut controller, &source, "x.lua", dir).is_err() {
            continue;
        }
        let mut shadow = Shadow::new();
        shadow.start(1, host.shadow_setup(source.clone(), "x.lua", dir).unwrap());
        let base = shadow.wait(Duration::from_secs(10)).unwrap();
        let deterministic = base.verdict == Verdict::Live(Default::default());
        // Cada número, una vez.
        let mut seen = Vec::new();
        let lines: Vec<&str> = source.lines().collect();
        let mut id = 0;
        let mut here = BTreeMap::<String, usize>::new();
        for (row, line) in lines.iter().enumerate() {
            for col in 0..line.chars().count() {
                let NumberAt::Number(n) = number_at(&source, row, col) else {
                    continue;
                };
                if seen.contains(&(n.row, n.cols.start)) {
                    continue;
                }
                seen.push((n.row, n.cols.start));
                let spec = n.param.and_then(script::api::numeric);
                let new = nudge(&n.text, spec);
                let mut changed: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
                let chars: Vec<char> = changed[n.row].chars().collect();
                changed[n.row] = chars[..n.cols.start].iter().collect::<String>()
                    + &new
                    + &chars[n.cols.end..].iter().collect::<String>();
                let text = changed.join("\n") + "\n";
                total += 1;
                let class = if !deterministic {
                    // La interfaz probaría lo que se sabe seguro del
                    // literal; aquí cuenta como «al compás».
                    reasons
                        .entry("no da lo mismo dos veces".into())
                        .and_modify(|c| *c += 1)
                        .or_insert(1);
                    "al compás".to_string()
                } else {
                    id += 1;
                    shadow.eval(1, id, text);
                    let o = shadow.wait(Duration::from_secs(10)).unwrap();
                    took += o.took;
                    evals += 1;
                    match o.verdict {
                        Verdict::Live(d) => match d.when() {
                            When::Live => "en vivo".into(),
                            When::NextHit => "en el siguiente golpe".into(),
                            When::Automated => "automatizado".into(),
                            When::Nothing => "no cambia nada".into(),
                        },
                        Verdict::Bar(why) => {
                            let key = why.split(" de «").next().unwrap_or(&why).to_string();
                            *reasons.entry(key).or_default() += 1;
                            "al compás".into()
                        }
                    }
                };
                *counts.entry(class.clone()).or_default() += 1;
                *here.entry(class).or_default() += 1;
            }
        }
        println!(
            "{:<28} {}",
            path.file_name().unwrap().to_string_lossy(),
            here.iter()
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>()
                .join(" · ")
        );
    }
    println!("\n{total} números");
    for (k, v) in &counts {
        println!(
            "  {k:<24} {v:>4}  {:>5.1} %",
            100.0 * *v as f64 / total as f64
        );
    }
    println!("\nal compás, por qué:");
    for (k, v) in &reasons {
        println!("  {v:>4}  {k}");
    }
    if evals > 0 {
        println!("\nevaluación en sombra: {:?} de media", took / evals);
    }
}
