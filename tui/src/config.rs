//! Configuración del usuario: `~/.config/sampler/config.toml` (o
//! `$XDG_CONFIG_HOME/sampler/config.toml`), con los atajos de teclado
//! (`[teclas]`), los colores (`[colores]`) y el resaltado en vivo del
//! código (`[resaltado]`).
//!
//! ```toml
//! [teclas]
//! guardar = "alt-s"
//! marcha = ["ctrl-t", "f8"]
//! paleta = "ctrl-p"
//!
//! [colores]
//! acento = "#ff8700"
//! sonando = "22"
//! ```
//!
//! Nunca falla: si falta o está roto, valores por defecto y un aviso; lo
//! que no se entiende se avisa y se ignora. F1 abre siempre la paleta
//! (aunque se le dé otra tecla): así ninguna configuración la deja
//! inaccesible.

use std::path::{Path, PathBuf};

use ratatui_textarea::{Input, Key};

use crate::midi::MidiConfig;
use crate::palette::Action;
use crate::theme::{self, Theme};

/// A qué lleva una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Action(Action),
    /// Abrir la paleta de comandos.
    Palette,
}

/// Lo que se puede atar a una tecla en `[teclas]`, con sus teclas por
/// defecto.
pub const BINDABLE: &[(&str, Bound, &[&str])] = &[
    ("paleta", Bound::Palette, &["f1"]),
    ("tema", Bound::Action(Action::ThemePicker), &[]),
    ("guardar", Bound::Action(Action::SaveAndLoad), &["ctrl-s"]),
    ("cargar", Bound::Action(Action::Load), &["ctrl-l", "f5"]),
    (
        "marcha",
        Bound::Action(Action::Transport),
        &["ctrl-space", "ctrl-t", "f8"],
    ),
    (
        "cue",
        Bound::Action(Action::Cue),
        &["shift-ctrl-space", "f9"],
    ),
    ("ir_al_error", Bound::Action(Action::GotoError), &["ctrl-g"]),
    (
        "diagnostico_siguiente",
        Bound::Action(Action::NextProblem),
        &["alt-j"],
    ),
    (
        "diagnostico_anterior",
        Bound::Action(Action::PreviousProblem),
        &["alt-k"],
    ),
    ("ir_a_linea", Bound::Action(Action::GotoLine), &["alt-g"]),
    ("subir_numero", Bound::Action(Action::NumberUp), &["alt-a"]),
    (
        "bajar_numero",
        Bound::Action(Action::NumberDown),
        &["alt-x"],
    ),
    (
        "subir_numero_diez",
        Bound::Action(Action::NumberUpCoarse),
        &["alt-shift-a"],
    ),
    (
        "bajar_numero_diez",
        Bound::Action(Action::NumberDownCoarse),
        &["alt-shift-x"],
    ),
    ("buscar", Bound::Action(Action::Find), &["ctrl-f"]),
    ("buscar_siguiente", Bound::Action(Action::FindNext), &["f6"]),
    (
        "buscar_anterior",
        Bound::Action(Action::FindPrevious),
        &["f7"],
    ),
    (
        "siguiente_pista",
        Bound::Action(Action::NextTrack),
        &["ctrl-o"],
    ),
    ("recargar", Bound::Action(Action::ReloadExternal), &["f3"]),
    ("ordenes", Bound::Action(Action::Commands), &["f2"]),
    ("completar", Bound::Action(Action::Complete), &["f4"]),
    ("salir", Bound::Action(Action::Quit), &["ctrl-q"]),
    ("menu", Bound::Action(Action::OpenMenu), &["f10"]),
    (
        "foco_codigo",
        Bound::Action(Action::Focus(crate::focus::Panel::Code)),
        &["alt-1"],
    ),
    (
        "foco_sample",
        Bound::Action(Action::Focus(crate::focus::Panel::Wave)),
        &["alt-2"],
    ),
    (
        "foco_tracker",
        Bound::Action(Action::Focus(crate::focus::Panel::Tracker)),
        &["alt-3"],
    ),
    (
        "foco_mezcla",
        Bound::Action(Action::Focus(crate::focus::Panel::Mixer)),
        &["alt-4"],
    ),
    (
        "foco_efectos",
        Bound::Action(Action::Focus(crate::focus::Panel::Fx)),
        &["alt-5"],
    ),
    (
        "foco_lanes",
        Bound::Action(Action::Focus(crate::focus::Panel::Lanes)),
        &["alt-6"],
    ),
    (
        "foco_scope",
        Bound::Action(Action::Focus(crate::focus::Panel::Scope)),
        &["alt-7"],
    ),
    (
        "foco_espectro",
        Bound::Action(Action::Focus(crate::focus::Panel::Spectrum)),
        &["alt-8"],
    ),
    (
        "foco_ocupacion",
        Bound::Action(Action::Focus(crate::focus::Panel::Occupancy)),
        &["alt-9"],
    ),
    (
        "foco_archivos",
        Bound::Action(Action::Focus(crate::focus::Panel::Files)),
        &["alt-0"],
    ),
    ("visuales", Bound::Action(Action::MasterViz), &["alt-m"]),
    (
        "explorador_archivos",
        Bound::Action(Action::ToggleExplorer),
        &["alt-e"],
    ),
    (
        "editor_mas_alto",
        Bound::Action(Action::EditorTaller),
        &["ctrl-alt-up"],
    ),
    (
        "editor_menos_alto",
        Bound::Action(Action::EditorShorter),
        &["ctrl-alt-down"],
    ),
    (
        "mas_ancho",
        Bound::Action(Action::Wider),
        &["ctrl-alt-right"],
    ),
    (
        "menos_ancho",
        Bound::Action(Action::Narrower),
        &["ctrl-alt-left"],
    ),
    (
        "maximizar_editor",
        Bound::Action(Action::MaximizeEditor),
        &["alt-z"],
    ),
    (
        "editor_flotante",
        Bound::Action(Action::FloatEditor),
        &["alt-w"],
    ),
    (
        "flotante_arriba",
        Bound::Action(Action::FloatUp),
        &["alt-shift-up"],
    ),
    (
        "flotante_abajo",
        Bound::Action(Action::FloatDown),
        &["alt-shift-down"],
    ),
    (
        "flotante_izquierda",
        Bound::Action(Action::FloatLeft),
        &["alt-shift-left"],
    ),
    (
        "flotante_derecha",
        Bound::Action(Action::FloatRight),
        &["alt-shift-right"],
    ),
    ("modo_tocar", Bound::Action(Action::PlayMode), &["esc"]),
    (
        "deshacer",
        Bound::Action(Action::Undo),
        &["ctrl-z", "ctrl-u"],
    ),
    ("rehacer", Bound::Action(Action::Redo), &["ctrl-r"]),
    ("explorador", Bound::Action(Action::Browser), &[]),
    ("tap_tempo", Bound::Action(Action::TapTempo), &[]),
    ("macros", Bound::Action(Action::Macros), &[]),
    ("metronomo", Bound::Action(Action::Metronome), &[]),
    ("exportar", Bound::Action(Action::Export), &[]),
    ("seccion_siguiente", Bound::Action(Action::NextSection), &[]),
    (
        "seccion_anterior",
        Bound::Action(Action::PreviousSection),
        &[],
    ),
    ("repetir_seccion", Bound::Action(Action::LoopSection), &[]),
    ("variante", Bound::Action(Action::ToggleVariant), &[]),
    ("resaltado", Bound::Action(Action::Highlight), &[]),
    ("ocupacion", Bound::Action(Action::Occupancy), &[]),
    ("solapes", Bound::Action(Action::LiveClashes), &[]),
    ("piano_roll", Bound::Action(Action::PianoRoll), &[]),
    ("editar_roll", Bound::Action(Action::EditRoll), &[]),
    (
        "ventana_espectro",
        Bound::Action(Action::SpectrumWindow),
        &[],
    ),
    ("panico", Bound::Action(Action::Panic), &["f12"]),
    (
        "pausa_panico",
        Bound::Action(Action::PanicPause),
        &["shift-f12"],
    ),
];

/// `[midi] macros`: el controlador (CC) de cada macro, por orden; `None`
/// si no es una lista de números de 0 a 127 (como mucho uno por macro).
fn midi_macros(value: &toml::Value) -> Option<[Option<u8>; engine::MAX_MACROS]> {
    let list = value.as_array()?;
    if list.len() > engine::MAX_MACROS {
        return None;
    }
    let mut out = [None; engine::MAX_MACROS];
    for (slot, v) in out.iter_mut().zip(list) {
        let n = v.as_integer().filter(|n| (0..=127).contains(n))?;
        *slot = Some(n as u8);
    }
    Some(out)
}

/// `[resaltado]`: el resaltado en vivo del código al sonar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighlightConfig {
    /// Encendido al arrancar (`activo`).
    pub enabled: bool,
    /// Milisegundos que se suman a la latencia que dice la salida de audio
    /// (`retardo_ms`): para salidas que la dicen de menos (Bluetooth...).
    pub delay_ms: f64,
}

impl Default for HighlightConfig {
    fn default() -> Self {
        HighlightConfig {
            enabled: true,
            delay_ms: 0.0,
        }
    }
}

/// `[ocupacion]`: la vista de ocupación por paso.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OccupancyConfig {
    /// Se ve al arrancar (`visible`).
    pub visible: bool,
}

/// Claves de `[ocupacion]`, qué hacen y su valor por defecto (para la
/// guía).
#[cfg(test)]
const OCCUPANCY_KEYS: &[(&str, &str, &str)] = &[(
    "visible",
    "enseñar la vista de ocupación al arrancar (`true`/`false`; la paleta la enseña y la oculta en vivo); sus colores, `hueco` y `sugerencia` en `[colores]`",
    "`false`",
)];

/// `[roll]`: el piano roll.
#[derive(Debug, Clone, PartialEq)]
pub struct RollConfig {
    /// Se ve al arrancar (`visible`).
    pub visible: bool,
    /// Zoom en el tiempo al abrirlo (`zoom`; `None`, `"auto"`: el más
    /// detallado con el que cabe el ciclo).
    pub zoom: Option<crate::roll_panel::Zoom>,
    /// Pasos de la rejilla (`rejilla`: 1/16 es 1, 1/8 es 2...) y si está
    /// encendida (`ajustar`).
    pub snap: usize,
    pub snap_on: bool,
    /// Suena la nota al insertarla con el teclado (`escuchar_al_insertar`).
    pub preview_on_insert: bool,
    /// La terminal del piano roll en su ventana (`terminal`; si no, la de
    /// `[editor]`).
    pub terminal: Option<Vec<String>>,
    /// `[roll.teclas]`.
    pub keys: crate::roll_keys::RollKeys,
}

impl Default for RollConfig {
    fn default() -> Self {
        RollConfig {
            visible: false,
            zoom: None,
            snap: 1,
            snap_on: true,
            preview_on_insert: false,
            terminal: None,
            keys: Default::default(),
        }
    }
}

/// Las rejillas del piano roll: nombre y pasos.
pub const ROLL_SNAPS: &[(&str, usize)] =
    &[("1/16", 1), ("1/8", 2), ("1/4", 4), ("1/2", 8), ("1/1", 16)];

/// Claves de `[roll]`, qué hacen y su valor por defecto (para la guía).
#[cfg(test)]
const ROLL_CONFIG_KEYS: &[(&str, &str, &str)] = &[
    (
        "visible",
        "enseñar el piano roll al arrancar (`true`/`false`; la paleta lo enseña y lo oculta en vivo)",
        "`false`",
    ),
    (
        "zoom",
        "lo que es una columna: `\"1/32\"`, `\"1/16\"`, `\"1/8\"` o `\"1/4\"`; `\"auto\"`, el más detallado con el que cabe el ciclo entero (`z` y `Z` lo cambian a mano)",
        "`\"auto\"`",
    ),
    (
        "rejilla",
        "a cuánto se mueven el cursor, las notas y los clics: `\"1/16\"`, `\"1/8\"`, `\"1/4\"`, `\"1/2\"` o `\"1/1\"`",
        "`\"1/16\"`",
    ),
    (
        "ajustar",
        "la rejilla encendida al arrancar (`true`/`false`; `g` la cambia)",
        "`true`",
    ),
    (
        "escuchar_al_insertar",
        "suena la nota al insertarla con el teclado (nunca con el ratón ni al mover)",
        "`false`",
    ),
    (
        "terminal",
        "comando que abre una terminal nueva para el piano roll en su ventana; detrás va `tui --window-roll <script>`",
        "la de `[editor] terminal`",
    ),
];

/// `[script]`: los límites de una carga del script.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScriptConfig {
    /// Memoria del intérprete de Lua, en MB (`memoria`).
    pub memory_mb: usize,
    /// Tiempo de una carga (`tiempo`).
    pub time_limit: std::time::Duration,
}

impl Default for ScriptConfig {
    fn default() -> Self {
        ScriptConfig {
            memory_mb: script::DEFAULT_MEMORY_LIMIT >> 20,
            time_limit: script::DEFAULT_TIME_LIMIT,
        }
    }
}

impl ScriptConfig {
    /// Pone estos límites a `host`.
    pub fn apply(&self, host: &mut script::ScriptHost) {
        host.set_memory_limit(self.memory_mb << 20);
        host.set_time_limit(self.time_limit);
    }
}

/// Los MB que se aceptan en `[script] memoria`.
pub const SCRIPT_MEMORY_MB: std::ops::RangeInclusive<usize> = 16..=4096;
/// Los segundos que se aceptan en `[script] tiempo`.
pub const SCRIPT_SECONDS: std::ops::RangeInclusive<f64> = 0.5..=60.0;

/// `[voces]`: cuántas voces suenan a la vez.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoicesConfig {
    /// Notas de instrumento y voces de sintetizador a la vez entre todas
    /// las pistas (`limite`); al llegar, la nueva roba la más antigua.
    pub limit: usize,
}

impl Default for VoicesConfig {
    fn default() -> Self {
        VoicesConfig {
            limit: engine::DEFAULT_VOICE_LIMIT,
        }
    }
}

/// `[interfaz]`: cómo se dibuja.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterfaceConfig {
    /// Sin Braille ni bloques (`ascii`); `None`: según `LANG` (sin UTF-8,
    /// ASCII).
    pub ascii: Option<bool>,
    /// Cuadros por segundo (`refresco`).
    pub refresh: u32,
    /// Cuadros por segundo del scope y el espectro del master
    /// (`visuales_hz`).
    pub viz_hz: u32,
    /// El explorador de archivos a la izquierda (`explorador`) y su ancho
    /// (`ancho_explorador`; 0, el de siempre).
    pub explorer: bool,
    pub explorer_width: u16,
    /// Filas del editor abajo (`alto_editor`; 0, un tercio).
    pub editor_rows: u16,
    /// Cómo se dibuja el espectro del master (`espectro`).
    pub spectrum: crate::viz::master::Look,
    /// Cómo se dibuja la onda de los samples (`onda`; `None`: puntos, o
    /// barras con `bajo_consumo`).
    pub wave: Option<crate::theme::WaveStyle>,
    /// Modo de bajo consumo (`bajo_consumo`): ver [`LOW_POWER_REFRESH`].
    pub low_power: bool,
    /// Cómo se dibuja la ventana del espectro estéreo (`espectro_modo`).
    pub stereo_mode: crate::viz::stereo::Mode,
    /// Marcas sobre la línea del compás (`regla_marcas`) y cómo se llena
    /// su celda del frente (`regla_subcelda`).
    pub ruler_marks: crate::bar_line::Marks,
    pub ruler_subcell: crate::bar_line::Subcell,
}

impl Default for InterfaceConfig {
    fn default() -> Self {
        InterfaceConfig {
            ascii: None,
            refresh: DEFAULT_REFRESH,
            viz_hz: DEFAULT_VIZ_HZ,
            explorer: true,
            explorer_width: 0,
            editor_rows: 0,
            spectrum: crate::viz::master::Look::Fill,
            wave: None,
            low_power: false,
            stereo_mode: crate::viz::stereo::Mode::Field,
            ruler_marks: crate::bar_line::Marks::None,
            ruler_subcell: crate::bar_line::Subcell::Half,
        }
    }
}

/// Las filas que se aceptan en `[interfaz] alto_editor`.
pub const EDITOR_ROWS: std::ops::RangeInclusive<u16> = 4..=200;

/// Los anchos que se aceptan en `[interfaz] ancho_explorador`.
pub const EXPLORER_WIDTHS: std::ops::RangeInclusive<u16> = 10..=200;

/// Cuadros por segundo por defecto y su rango.
pub const DEFAULT_REFRESH: u32 = 30;
pub const REFRESH: std::ops::RangeInclusive<u32> = 5..=120;

/// Cuadros por segundo del scope y el espectro del master por defecto y su
/// rango.
pub const DEFAULT_VIZ_HZ: u32 = 15;
pub const VIZ_HZ: std::ops::RangeInclusive<u32> = 1..=60;

/// Con `bajo_consumo`, el refresco como mucho: la mitad de lo de siempre.
/// Además, el scope y el espectro del master van como mucho a la mitad de
/// ese refresco (ver [`InterfaceConfig::viz_rate`]), las visualizaciones
/// del script se recalculan uno de cada dos cuadros, el scope y las ruedas
/// van sin Braille y la onda en barras (si `onda` no se fija).
pub const LOW_POWER_REFRESH: u32 = 15;

/// Si el sistema dice que la terminal es UTF-8 (`LC_ALL`, `LC_CTYPE` o
/// `LANG`, el primero que haya): sin eso, mejor ASCII.
pub fn utf8_locale() -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .is_some_and(|s| {
            let s = s.to_ascii_lowercase();
            s.contains("utf-8") || s.contains("utf8")
        })
}

impl InterfaceConfig {
    /// Los cuadros por segundo que se dibujan: los de `refresco` o, con
    /// `bajo_consumo`, como mucho [`LOW_POWER_REFRESH`].
    pub fn frame_rate(&self) -> u32 {
        if self.low_power {
            self.refresh.min(LOW_POWER_REFRESH)
        } else {
            self.refresh
        }
    }

    /// Los cuadros por segundo del scope y el espectro del master: los de
    /// `visuales_hz` o, con `bajo_consumo`, como mucho la mitad de
    /// [`InterfaceConfig::frame_rate`] (uno de cada dos cuadros).
    pub fn viz_rate(&self) -> u32 {
        if self.low_power {
            self.viz_hz.min(self.frame_rate() / 2).max(1)
        } else {
            self.viz_hz
        }
    }

    /// Dibujar en ASCII: lo que diga la configuración o, si no dice nada,
    /// sin un `LANG` UTF-8.
    pub fn ascii(&self) -> bool {
        self.ascii.unwrap_or_else(|| !utf8_locale())
    }
}

/// Los nombres de las claves de `[interfaz]` (para el aviso).
const INTERFACE_NAMES: &[&str] = &[
    "ascii",
    "refresco",
    "visuales_hz",
    "explorador",
    "ancho_explorador",
    "alto_editor",
    "onda",
    "espectro",
    "bajo_consumo",
    "espectro_modo",
    "regla_marcas",
    "regla_subcelda",
];

/// Claves de `[interfaz]` (para la guía).
#[cfg(test)]
const INTERFACE_KEYS: &[(&str, &str, &str)] = &[
    (
        "ascii",
        "dibujar las visualizaciones (y lo que tenga alternativa) solo con ASCII, sin Braille ni bloques, para una terminal que no los pinta",
        "según `LANG`: sin UTF-8, `true`",
    ),
    (
        "refresco",
        "cuadros por segundo de la interfaz (de 5 a 120): más, las visualizaciones van más suaves y gastan más; la entrada y el ratón no esperan al dibujo, y parado y en silencio no se vuelve a dibujar lo que no cambia",
        "`30`",
    ),
    (
        "visuales_hz",
        "cuadros por segundo del scope y el espectro del master cuando se ven (de 1 a 60), aparte de `refresco`: menos, gastan menos; las visualizaciones de Lua siguen el refresco general",
        "`15`",
    ),
    (
        "explorador",
        "el explorador de archivos a la izquierda (en una terminal de menos de 120 columnas se esconde solo y Alt-E lo abre encima); se guarda al cambiarlo con Alt-E",
        "`true`",
    ),
    (
        "ancho_explorador",
        "columnas del explorador (de 10 a 200; nunca más de dos quintos del ancho); `0`, las de siempre (26). Se guarda al arrastrar su borde o al cambiarlo con `<`/`>` o Ctrl-Alt-←→",
        "`0`",
    ),
    (
        "alto_editor",
        "filas del editor abajo (de 4 a 200; siempre deja al menos 6 al sonido); `0`, un tercio del alto. Se guarda al arrastrar su borde de arriba o al cambiarlo con Ctrl-Alt-↑↓",
        "`0`",
    ),
    (
        "onda",
        "cómo se dibuja la onda de los samples (en su panel, en la ventana sin editor y en la vista previa del explorador): `\"puntos\"` (Braille, 2×4 puntos por celda: cuatro veces más alto que las barras) o `\"barras\"` (bloques, una por columna). Sin ponerla, puntos, y barras con `bajo_consumo`; puesta, manda también con `bajo_consumo`. Con `ascii`, siempre barras en ASCII. Ver › Dibujo › «Onda: puntos o barras» la cambia en la sesión",
        "`\"puntos\"`",
    ),
    (
        "espectro",
        "cómo se dibuja el espectro del master en su panel: `\"relleno\"` o `\"linea\"` (puntos Braille), `\"barras\"` (bloques: lo que menos gasta) o `\"espectrograma\"` (el historial, que se desplaza a la izquierda, con la intensidad en la densidad de los puntos y en el color). Siempre con escala logarítmica y su eje de frecuencias",
        "`\"relleno\"`",
    ),
    (
        "bajo_consumo",
        "menos CPU y menos trabajo para la terminal (para la batería de un portátil): como mucho 15 cuadros por segundo, el scope y el espectro del master como mucho a la mitad (`visuales_hz` hasta 7), las visualizaciones del script recalculadas uno de cada dos cuadros, el scope y las ruedas sin Braille y la onda en barras (si no se fija `onda`). La entrada y el audio no cambian",
        "`false`",
    ),
    (
        "espectro_modo",
        "cómo se dibuja la ventana del espectro estéreo (Ventanas › «Espectro»): `\"campo\"` (la frecuencia en vertical, los graves abajo, y cada banda en horizontal según su paneo, con el centro en la mitad) o `\"espejo\"` (el canal izquierdo a la izquierda y el derecho a la derecha, los graves junto al centro). Se guarda al cambiarlo con `m` en la ventana; también va a su ritmo `visuales_hz`",
        "`\"campo\"`",
    ),
    (
        "regla_marcas",
        "marcas sobre la línea del compás bajo la cabecera: `\"no\"`, `\"tiempos\"` (una muesca por tiempo, según el compás de la canción) o `\"pasos\"` (una por paso; si no caben, las de los tiempos)",
        "`\"no\"`",
    ),
    (
        "regla_subcelda",
        "cómo crece la celda del frente de la línea del compás: `\"media\"` (medias celdas con `╾`: la línea sigue siendo una línea) u `\"octavos\"` (bloques `▏▎▍▌▋▊▉`: más fino, pero el frente es un bloque de toda la fila)",
        "`\"media\"`",
    ),
];

/// Claves de `[script]` (para la guía).
#[cfg(test)]
const SCRIPT_KEYS: &[(&str, &str, &str)] = &[
    (
        "memoria",
        "MB de memoria que puede usar el script en una carga (de 16 a 4096): si los pasa (un bucle que guarda sin parar), la carga se corta con un error y sigue sonando lo anterior. Una canción normal usa menos de 1 MB",
        "`256`",
    ),
    (
        "tiempo",
        "segundos que puede tardar una carga (de 0.5 a 60): si los pasa (un bucle infinito), se corta igual. Una canción normal tarda milisegundos",
        "`2`",
    ),
];

/// Claves de `[voces]` (para la guía).
#[cfg(test)]
const VOICES_KEYS: &[(&str, &str, &str)] = &[(
    "limite",
    "notas de instrumento y voces de sintetizador que suenan a la vez entre todas las pistas (de 1 a 256); al llegar, una nota nueva roba la más antigua de cualquier pista (con el fundido mínimo). Aparte va el límite de cada pista (`voices` en el script)",
    "`64`",
)];

/// Claves de `[samples]` (para la guía).
#[cfg(test)]
const SAMPLES_KEYS: &[(&str, &str, &str)] = &[(
    "carpeta",
    "carpeta de samples global, compartida entre canciones (`\"~/songsproject/samples\"`; `~` es tu carpeta de casa; relativa, respecto a la de `config.toml`): sale en el explorador y `sample(\"x.wav\")` la mira después de la carpeta del script y la `samples/` del proyecto",
    "—",
)];

/// Claves de `[dispositivos]` (para la guía).
#[cfg(test)]
const DEVICES_KEYS: &[(&str, &str, &str)] = &[
    (
        "audio",
        "dispositivo de salida de audio, por su nombre (el de `tui --list-devices` o el panel de dispositivos); se guarda solo al elegirlo en el panel; `--audio-device` manda sobre él",
        "el predeterminado",
    ),
    (
        "midi_entrada",
        "puerto MIDI de entrada, por su nombre sin los números de ALSA del final (`\"Seaboard:Seaboard MIDI 1\"`); `--midi-in` manda sobre él",
        "el puerto virtual",
    ),
    (
        "midi_salida",
        "puerto MIDI de salida, igual; `--midi-out` manda sobre él",
        "el puerto virtual",
    ),
    (
        "terminal",
        "comando que abre una terminal nueva para el panel de dispositivos en su ventana (`\"kitty --class sampler-dispositivos -e\"`); detrás va `tui --window-devices <script>`",
        "la de `[editor] terminal`",
    ),
];

/// Retardo a mano más largo del resaltado, en ms.
const MAX_HIGHLIGHT_DELAY_MS: f64 = 1000.0;

/// Claves de `[resaltado]`, qué hacen y su valor por defecto (para la
/// guía).
#[cfg(test)]
const HIGHLIGHT_KEYS: &[(&str, &str, &str)] = &[
    (
        "activo",
        "resaltar lo que suena al arrancar (`true`/`false`; la paleta lo cambia en vivo)",
        "`true`",
    ),
    (
        "estilo",
        "`\"fondo\"`, `\"subrayado\"` o `\"invertido\"`",
        "`\"fondo\"`",
    ),
    (
        "colores",
        "un color o una lista, uno por pista en el orden del script (si hay menos, se repiten)",
        "8 de la paleta de 256",
    ),
    (
        "retardo_ms",
        "ms que se suman a la latencia que dice la salida de audio (de 0 a 1000)",
        "`0`",
    ),
];

/// Una combinación de teclas: `ctrl-s`, `alt-x`, `f5`, `esc`,
/// `shift-ctrl-space`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombo {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    /// Con Shift. Solo distingue si la terminal lo dice (Shift-Ctrl-Espacio
    /// llega como Ctrl-Espacio sin el protocolo de teclado de kitty o las
    /// teclas extendidas de tmux); una combinación sin Shift vale también
    /// con él si no hay otra que lo pida.
    pub shift: bool,
}

impl KeyCombo {
    /// Lee `ctrl-s`, `alt-x`, `shift-ctrl-space`, `ctrl-alt-up`:
    /// modificadores `ctrl-`, `alt-` y `shift-` y una letra, un número,
    /// `space`, `f1`-`f12`, `esc` o una flecha (`up`, `down`, `left`,
    /// `right`). Sin `ctrl-` ni `alt-` solo valen las F y Esc (una letra o
    /// un espacio solos escribirían texto, y las flechas son del panel).
    pub fn parse(text: &str) -> Result<KeyCombo, String> {
        let lower = text.trim().to_lowercase();
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        let mut rest = lower.as_str();
        loop {
            if let Some(r) = rest.strip_prefix("ctrl-") {
                ctrl = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("alt-") {
                alt = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("shift-") {
                shift = true;
                rest = r;
            } else {
                break;
            }
        }
        let arrow = match rest {
            "up" | "arriba" => Some(Key::Up),
            "down" | "abajo" => Some(Key::Down),
            "left" | "izquierda" => Some(Key::Left),
            "right" | "derecha" => Some(Key::Right),
            _ => None,
        };
        if let Some(key) = arrow {
            if !ctrl && !alt {
                return Err(format!(
                    "«{text}»: una flecha sin ctrl- ni alt- es del panel que tiene el foco"
                ));
            }
            return Ok(KeyCombo {
                key,
                ctrl,
                alt,
                shift,
            });
        }
        let key = match rest {
            "esc" => Key::Esc,
            "space" | "espacio" => {
                if !ctrl && !alt {
                    return Err(format!(
                        "«{text}»: un espacio sin ctrl- ni alt- escribiría texto"
                    ));
                }
                Key::Char(' ')
            }
            f if f.starts_with('f') && f.len() > 1 => {
                let n: u8 = f[1..]
                    .parse()
                    .ok()
                    .filter(|n| (1..=12).contains(n))
                    .ok_or_else(|| format!("«{text}»: tecla desconocida"))?;
                Key::F(n)
            }
            c if c.chars().count() == 1 && c.chars().all(|c| c.is_ascii_alphanumeric()) => {
                if !ctrl && !alt {
                    return Err(format!(
                        "«{text}»: una letra sin ctrl- ni alt- escribiría texto"
                    ));
                }
                Key::Char(c.chars().next().unwrap())
            }
            _ => return Err(format!("«{text}»: tecla desconocida")),
        };
        Ok(KeyCombo {
            key,
            ctrl,
            alt,
            shift,
        })
    }

    /// Si `input` es esta combinación. Sin `shift`, también con Shift (ver
    /// [`Keymap::lookup`]: antes se busca la que lo pide).
    pub fn matches(&self, input: &Input) -> bool {
        let key = match input.key {
            Key::Char(c) => Key::Char(c.to_ascii_lowercase()),
            k => k,
        };
        key == self.key
            && input.ctrl == self.ctrl
            && input.alt == self.alt
            && (input.shift || !self.shift)
    }

    /// Como se ve: `Ctrl-S`, `Alt-X`, `F5`, `Esc`, `Shift-Ctrl-Espacio`.
    pub fn text(&self) -> String {
        let mut out = String::new();
        if self.shift {
            out.push_str("Shift-");
        }
        if self.ctrl {
            out.push_str("Ctrl-");
        }
        if self.alt {
            out.push_str("Alt-");
        }
        match self.key {
            Key::Char(' ') => out.push_str("Espacio"),
            Key::Char(c) => out.push(c.to_ascii_uppercase()),
            Key::F(n) => out.push_str(&format!("F{n}")),
            Key::Esc => out.push_str("Esc"),
            Key::Up => out.push('↑'),
            Key::Down => out.push('↓'),
            Key::Left => out.push('←'),
            Key::Right => out.push('→'),
            _ => out.push('?'),
        }
        out
    }
}

/// Las teclas de cada acción.
#[derive(Debug, Clone, PartialEq)]
pub struct Keymap {
    bindings: Vec<(KeyCombo, Bound)>,
}

/// F1: la paleta, siempre.
const PALETTE_KEY: KeyCombo = KeyCombo {
    key: Key::F(1),
    ctrl: false,
    alt: false,
    shift: false,
};

impl Default for Keymap {
    fn default() -> Self {
        let mut bindings = Vec::new();
        for (_, bound, keys) in BINDABLE {
            for key in *keys {
                bindings.push((KeyCombo::parse(key).expect("tecla por defecto"), *bound));
            }
        }
        Keymap { bindings }
    }
}

impl Keymap {
    /// A qué lleva esta tecla (F1, siempre a la paleta).
    pub fn lookup(&self, input: &Input) -> Option<Bound> {
        if PALETTE_KEY.matches(input) {
            return Some(Bound::Palette);
        }
        // Primero la que pide Shift (Shift-Ctrl-Espacio antes que
        // Ctrl-Espacio), luego las demás.
        self.bindings
            .iter()
            .filter(|(k, _)| k.shift)
            .chain(self.bindings.iter().filter(|(k, _)| !k.shift))
            .find(|(k, _)| k.matches(input))
            .map(|(_, b)| *b)
    }

    /// Las teclas de una acción, como se ven: `Ctrl-S o F5` (vacío si no
    /// tiene).
    pub fn describe(&self, bound: Bound) -> String {
        let mut keys: Vec<String> = Vec::new();
        if bound == Bound::Palette {
            keys.push(PALETTE_KEY.text());
        }
        for (k, b) in &self.bindings {
            if *b == bound && !keys.contains(&k.text()) {
                keys.push(k.text());
            }
        }
        keys.join(" o ")
    }

    /// La primera tecla de una acción, como se ve (`Ctrl-S`).
    pub fn first(&self, bound: Bound) -> Option<String> {
        if bound == Bound::Palette {
            return Some(PALETTE_KEY.text());
        }
        self.bindings
            .iter()
            .find(|(_, b)| *b == bound)
            .map(|(k, _)| k.text())
    }

    /// Línea de ayuda con los atajos principales (`Ctrl-S guardar y cargar
    /// · ...`): la del modo editor o la del modo tocar. Sin `editor` (la
    /// ventana principal con el editor en la suya), el modo tocar no dice
    /// cómo volver al editor: ahí no hay.
    pub fn help(&self, playing: bool, editor: bool) -> String {
        let action = |a| Bound::Action(a);
        let items: &[(Bound, &str)] = if playing && !editor {
            &[
                (action(Action::NextTrack), "pista"),
                (action(Action::Transport), "marcha/paro"),
                (Bound::Palette, "paleta"),
            ]
        } else if playing {
            &[
                (action(Action::NextTrack), "pista"),
                (action(Action::Transport), "marcha/paro"),
                (Bound::Palette, "paleta"),
                (action(Action::PlayMode), "editor"),
            ]
        } else {
            &[
                (action(Action::SaveAndLoad), "guardar y cargar"),
                (action(Action::Load), "cargar"),
                (action(Action::Transport), "marcha/paro"),
                (action(Action::GotoError), "ir al error"),
                (action(Action::NextTrack), "pista"),
                (action(Action::PlayMode), "tocar"),
                (Bound::Palette, "paleta"),
                (action(Action::Commands), "órdenes"),
                (action(Action::Complete), "completar"),
                (action(Action::Quit), "salir"),
            ]
        };
        let parts: Vec<String> = items
            .iter()
            .filter_map(|(b, what)| self.first(*b).map(|k| format!("{k} {what}")))
            .collect();
        if playing {
            format!(
                "TOCAR: 1-0 q-i cortes · ←→ elegir · espacio oír · m mute · s solo · {}",
                parts.join(" · ")
            )
        } else {
            parts.join(" · ")
        }
    }

    /// Aplica `[teclas]`: las acciones que aparecen cambian sus teclas por
    /// esas; lo que no vale o choca, se avisa.
    fn apply(&mut self, table: &toml::Table, warnings: &mut Vec<String>) {
        let mut user: Vec<(KeyCombo, Bound, String)> = Vec::new();
        let mut rebound: Vec<Bound> = Vec::new();
        for (name, value) in table {
            let Some((_, bound, _)) = BINDABLE.iter().find(|(n, _, _)| n == name) else {
                warnings.push(format!(
                    "[teclas] «{name}» no existe (hay: {})",
                    BINDABLE
                        .iter()
                        .map(|(n, _, _)| *n)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                continue;
            };
            let texts: Vec<String> = match value {
                toml::Value::String(s) => vec![s.clone()],
                toml::Value::Array(list) => list
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect(),
                _ => {
                    warnings.push(format!("[teclas] {name}: una tecla o una lista de teclas"));
                    continue;
                }
            };
            let before = user.len();
            for text in texts {
                match KeyCombo::parse(&text) {
                    Ok(combo) if combo == PALETTE_KEY && *bound != Bound::Palette => warnings.push(
                        format!("[teclas] {name}: F1 es siempre la paleta de comandos"),
                    ),
                    Ok(combo) => match user.iter().find(|(k, _, _)| *k == combo) {
                        Some((_, _, other)) => warnings.push(format!(
                            "[teclas] {name}: {} ya es de {other}; no se usa",
                            combo.text()
                        )),
                        None => user.push((combo, *bound, name.clone())),
                    },
                    Err(e) => warnings.push(format!("[teclas] {name}: {e}")),
                }
            }
            // Con alguna tecla buena, esas sustituyen a las de siempre; si
            // no, se queda con las suyas.
            if user.len() > before {
                rebound.push(*bound);
            }
        }
        // Las de la configuración primero; las por defecto de las demás
        // acciones, si su tecla no la ha cogido otra.
        let mut bindings: Vec<(KeyCombo, Bound)> = user.iter().map(|(k, b, _)| (*k, *b)).collect();
        for (combo, bound) in &self.bindings {
            if rebound.contains(bound) {
                continue;
            }
            match user.iter().find(|(k, _, _)| k == combo) {
                Some((_, _, other)) => {
                    let name = BINDABLE.iter().find(|(_, b, _)| b == bound).unwrap().0;
                    warnings.push(format!(
                        "[teclas] {} era de {name}; ahora es de {other}",
                        combo.text()
                    ));
                }
                None => bindings.push((*combo, *bound)),
            }
        }
        self.bindings = bindings;
    }
}

/// `[editor]`, además de `terminal`: el ratón, el modo vim y el
/// desplazamiento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorConfig {
    /// El ratón en el editor (`raton`): clic, arrastrar y rueda. Sin él,
    /// la terminal selecciona como siempre.
    pub mouse: bool,
    /// `modo = "vim"` (si no, `"clasico"`, el de siempre).
    pub vim: bool,
    /// Las dos teclas que salen de Insert en vim (`salir_insert`).
    pub insert_exit: [char; 2],
    /// Líneas que desplaza un paso suelto de la rueda (`rueda_lineas`).
    pub wheel_lines: u16,
    /// Columnas que desplaza un paso suelto de la rueda horizontal
    /// (`rueda_columnas`).
    pub wheel_columns: u16,
    /// Líneas que se dejan a la vista por encima y por debajo del cursor al
    /// moverlo con las teclas (`margen`).
    pub margin: u16,
    /// Barras de desplazamiento finas (`barras`).
    pub bars: bool,
    /// El linter mientras se escribe (`linter`).
    pub linter: bool,
    /// La pausa al escribir tras la que se lanza, en ms (`linter_ms`).
    pub linter_ms: u16,
    /// Resaltar la pareja del paréntesis, corchete o llave del cursor
    /// (`pareja`).
    pub match_pairs: bool,
    /// Cerrar solos los paréntesis, corchetes, llaves y comillas
    /// (`cerrar_pares`).
    pub close_pairs: bool,
    /// Guías de sangría (`guias`).
    pub indent_guides: bool,
    /// Números de línea relativos al cursor (`numeros_relativos`).
    pub relative_numbers: bool,
    /// Ajustar números con el ratón (`ajuste_numeros`, `ajuste_*`).
    pub adjust: AdjustConfig,
}

/// Con qué tecla la rueda cambia el número que hay bajo el puntero
/// (`[editor] ajuste_numeros`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustModifier {
    Ctrl,
    Alt,
    /// Apagado: la rueda nunca cambia números.
    Off,
}

/// Cómo se ajustan los números con el ratón (ver `app/adjust.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdjustConfig {
    pub modifier: AdjustModifier,
    /// Al revés: deslizar hacia arriba baja (`ajuste_invertir`).
    pub invert: bool,
    /// Lo que mueve cada paso de la rueda: 1, un sesentavo del rango de un
    /// parámetro (`ajuste_sensibilidad`).
    pub sensitivity: f64,
    /// La pausa sin eventos que termina un gesto, en ms (`ajuste_pausa_ms`).
    pub pause_ms: u16,
    /// Más deprisa, más cambio por paso (`ajuste_aceleracion`).
    pub acceleration: bool,
}

impl Default for AdjustConfig {
    fn default() -> Self {
        AdjustConfig {
            modifier: AdjustModifier::Ctrl,
            invert: false,
            sensitivity: 1.0,
            pause_ms: 400,
            acceleration: false,
        }
    }
}

/// Lo que se acepta en `[editor] ajuste_sensibilidad` y `ajuste_pausa_ms`.
pub const ADJUST_SENSITIVITY: std::ops::RangeInclusive<f64> = 0.1..=10.0;
pub const ADJUST_PAUSE_MS: std::ops::RangeInclusive<u16> = 100..=3000;

impl Default for EditorConfig {
    fn default() -> Self {
        EditorConfig {
            mouse: true,
            vim: false,
            insert_exit: crate::app::VIM_EXIT,
            wheel_lines: 3,
            wheel_columns: 6,
            margin: 2,
            bars: false,
            linter: true,
            linter_ms: 300,
            match_pairs: true,
            close_pairs: false,
            indent_guides: false,
            relative_numbers: false,
            adjust: AdjustConfig::default(),
        }
    }
}

/// Lo que se acepta en `[editor] rueda_lineas`, `rueda_columnas` y `margen`.
pub const WHEEL_LINES: std::ops::RangeInclusive<u16> = 1..=20;
pub const WHEEL_COLUMNS: std::ops::RangeInclusive<u16> = 1..=40;
pub const EDITOR_MARGIN: std::ops::RangeInclusive<u16> = 0..=10;
pub const LINTER_MS: std::ops::RangeInclusive<u16> = 50..=5000;

/// Los nombres de las claves de `[editor]` (para el aviso de una que no
/// existe).
const EDITOR_KEY_NAMES: &[&str] = &[
    "terminal",
    "raton",
    "modo",
    "salir_insert",
    "rueda_lineas",
    "rueda_columnas",
    "margen",
    "barras",
    "linter",
    "linter_ms",
    "pareja",
    "cerrar_pares",
    "guias",
    "numeros_relativos",
    "ajuste_numeros",
    "ajuste_invertir",
    "ajuste_sensibilidad",
    "ajuste_pausa_ms",
    "ajuste_aceleracion",
    "sintaxis",
    "paleta",
    "sintaxis_colores",
    "sintaxis_negrita",
    "sintaxis_cursiva",
    "fondo",
];

/// Un entero de `value` dentro de `range`.
fn ranged(value: &toml::Value, range: std::ops::RangeInclusive<u16>) -> Option<u16> {
    let n = value.as_integer()?;
    u16::try_from(n).ok().filter(|n| range.contains(n))
}

/// Claves de `[editor]`, qué hacen y su valor por defecto (para la guía).
#[cfg(test)]
const EDITOR_KEYS: &[(&str, &str, &str)] = &[
    (
        "terminal",
        "comando que abre una terminal nueva para el editor en su ventana (`--split`); detrás va `tui --window-editor <script>`",
        "—",
    ),
    (
        "raton",
        "el ratón en la interfaz: clic, arrastrar y rueda (`true`/`false`)",
        "`true`",
    ),
    ("modo", "`\"clasico\"` o `\"vim\"`", "`\"clasico\"`"),
    (
        "salir_insert",
        "las dos teclas seguidas que salen de Insert en vim",
        "`\"jk\"`",
    ),
    (
        "rueda_lineas",
        "líneas que desplaza cada paso suelto de la rueda (de 1 a 20); en una ráfaga (touchpad, rueda girada deprisa), un tercio",
        "`3`",
    ),
    (
        "rueda_columnas",
        "columnas que desplaza cada paso suelto de la rueda horizontal o de Shift y la rueda (de 1 a 40); en una ráfaga, un tercio",
        "`6`",
    ),
    (
        "margen",
        "líneas que se dejan a la vista por encima y por debajo del cursor al moverlo con las teclas o escribir (de 0 a 10)",
        "`2`",
    ),
    (
        "barras",
        "barras de desplazamiento finas a la derecha y abajo del editor, que se arrastran con el ratón (`true`/`false`)",
        "`false`",
    ),
    (
        "linter",
        "revisar el código mientras se escribe, sin ejecutarlo: sintaxis y uso de la API (`true`/`false`)",
        "`true`",
    ),
    (
        "linter_ms",
        "la pausa al escribir, en ms, tras la que se revisa (de 50 a 5000)",
        "`300`",
    ),
    (
        "pareja",
        "resaltar la pareja del paréntesis, corchete o llave junto al cursor (`true`/`false`)",
        "`true`",
    ),
    (
        "cerrar_pares",
        "al escribir `(`, `[`, `{` o una comilla, poner también la que cierra; escribir la que cierra delante de ella la salta, y Retroceso entre las dos las borra (`true`/`false`)",
        "`false`",
    ),
    (
        "guias",
        "líneas finas en la sangría, una por nivel (`true`/`false`)",
        "`false`",
    ),
    (
        "numeros_relativos",
        "los números de línea cuentan desde el cursor (la del cursor, con su número de siempre), como en vim (`true`/`false`)",
        "`false`",
    ),
    (
        "ajuste_numeros",
        "la tecla con la que la rueda cambia el número bajo el puntero: `\"ctrl\"`, `\"alt\"` o `\"no\"` (apagado); también vale para pulsar y arrastrar sobre el número",
        "`\"ctrl\"`",
    ),
    (
        "ajuste_invertir",
        "al revés: deslizar hacia arriba baja el número (si el desplazamiento natural del sistema lo pone al contrario de lo que esperas)",
        "`false`",
    ),
    (
        "ajuste_sensibilidad",
        "lo que mueve cada paso de la rueda (de 0.1 a 10): con 1, 60 pasos recorren el rango entero de un parámetro y un número sin rango cambia en su última cifra",
        "`1`",
    ),
    (
        "ajuste_pausa_ms",
        "la pausa sin eventos, en ms, que termina un gesto (de 100 a 3000): todo el gesto es un paso de deshacer",
        "`400`",
    ),
    (
        "ajuste_aceleracion",
        "más deprisa, más cambio: con los pasos de la rueda muy seguidos, cada uno cuenta por dos o por cuatro (`true`/`false`)",
        "`false`",
    ),
    (
        "sintaxis",
        "colorear el código según la paleta (`true`/`false`); con `NO_COLOR` o en ASCII, nunca",
        "`true`",
    ),
    (
        "paleta",
        "la paleta de colores de sintaxis: `\"tema\"` (la del tema de `[tema] nombre`: el editor sigue al tema) o una fija, `\"oscura\"` (la de `sampler`), `\"clara\"`, `\"contraste\"`, `\"catppuccin-latte\"`, `\"catppuccin-frappe\"` o `\"darkvoid\"` (Ver › Editor › «Paleta del editor: la siguiente» la cambia en la sesión); los colores sueltos, en `[colores.sintaxis]`",
        "`\"tema\"`",
    ),
    (
        "sintaxis_colores",
        "cuántos colores tiene la terminal para la sintaxis: `\"auto\"` (truecolor si `COLORTERM` lo dice; 16 con un `TERM` de consola como `linux`; si no, 256), `\"truecolor\"`, `\"256\"` o `\"16\"`",
        "`\"auto\"`",
    ),
    (
        "sintaxis_negrita",
        "palabras clave en negrita (y, con 16 colores, también las funciones de la API) (`true`/`false`)",
        "`true`",
    ),
    (
        "sintaxis_cursiva",
        "comentarios en cursiva (`true`/`false`; algunas terminales no la dibujan bien)",
        "`true`",
    ),
    (
        "fondo",
        "el fondo del editor con las paletas que traen el suyo (`clara`, `contraste`, `catppuccin-latte`, `catppuccin-frappe`, `darkvoid`): `\"paleta\"` lo pinta en todo el editor (margen y líneas vacías incluidos) o `\"terminal\"` deja el de la terminal. Sin escribirlo, sigue a `[tema] fondo`. Con `catppuccin-latte` (o `clara`) hace falta el de la paleta: sus colores no se leen sobre una terminal oscura, y con `\"terminal\"` se avisa",
        "el de `[tema] fondo`",
    ),
];

/// Lo que se lee del archivo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Config {
    pub keys: Keymap,
    /// El tema ya resuelto (de `look`).
    pub theme: Theme,
    /// `[tema]`, `[colores]`, `[resaltado]` y la paleta del editor: lo
    /// que decide el tema, sin resolver (ver [`theme::Settings`]).
    pub look: theme::Settings,
    /// `[midi]`: nota del corte 1, canal y reloj.
    pub midi: MidiConfig,
    /// `[editor] terminal`: el comando que abre una terminal nueva para el
    /// editor en su ventana (`tui --edit … --split`); detrás va
    /// `tui --window-editor <script>`.
    pub editor_terminal: Option<Vec<String>>,
    /// `[editor]`: el ratón.
    pub editor: EditorConfig,
    /// `[editor] paleta`, `sintaxis*` y `[colores.sintaxis]`: el resaltado
    /// de sintaxis (ya resuelto en `theme.syntax`).
    pub syntax: crate::syntax::SyntaxConfig,
    /// La profundidad de color con que se resolvió la sintaxis y si se
    /// apagó por `NO_COLOR` (para volver a resolverla al cambiar de
    /// paleta en la sesión).
    pub syntax_depth: crate::syntax::Depth,
    pub syntax_off: bool,
    /// `[resaltado]`: encendido y retardo (los colores y el estilo van en
    /// `theme`).
    pub highlight: HighlightConfig,
    /// `[ocupacion]`: si se ve al arrancar.
    pub occupancy: OccupancyConfig,
    /// `[voces]`: el límite de voces a la vez.
    pub voices: VoicesConfig,
    /// `[script]`: la memoria y el tiempo de una carga.
    pub script: ScriptConfig,
    /// `[interfaz]`: ASCII y refresco.
    pub interface: InterfaceConfig,
    /// `[roll]` y `[roll.teclas]`: el piano roll.
    pub roll: RollConfig,
    /// `[dispositivos]`: los elegidos la última vez.
    pub devices: crate::devices::Choice,
    /// `[dispositivos] terminal`: la terminal del panel de dispositivos en
    /// su ventana (si no, la de `[editor] terminal`).
    pub devices_terminal: Option<Vec<String>>,
    /// `[midi] mandos`: los mandos MIDI de un proyecto que no tiene los
    /// suyos (MIDI learn; ver `script::learn`).
    pub learned: Vec<script::learn::Learned>,
    /// `[samples] carpeta`: la carpeta de samples global (compartida entre
    /// canciones), con `~` ya expandida; si es relativa, respecto a la
    /// carpeta de `config.toml` (la resuelve [`Config::load`]).
    pub samples_dir: Option<PathBuf>,
    /// Avisos (archivo que falta o roto, claves desconocidas, choques...).
    pub warnings: Vec<String>,
}

/// Si `NO_COLOR` pide no usar colores (https://no-color.org: puesta y no
/// vacía). Solo apaga los colores de sintaxis: el resto de la interfaz no
/// lo miraba antes y sigue igual.
pub fn no_color() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
}

/// Carpeta de configuración: `$XDG_CONFIG_HOME/sampler` o
/// `~/.config/sampler`.
pub fn dir() -> Option<PathBuf> {
    script::blocks::global_dir().and_then(|blocks| blocks.parent().map(Path::to_path_buf))
}

impl Config {
    /// Lee el archivo (si falta o está roto, por defecto y un aviso).
    pub fn load(path: &Path, truecolor: bool) -> Config {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut config = Config::parse(&text, truecolor, &path.display().to_string());
                config.resolve_syntax(truecolor, std::env::var("TERM").ok().as_deref(), no_color());
                // Una carpeta relativa, respecto a la de `config.toml` (nunca a
                // la carpeta desde la que se lanzó el programa).
                if let (Some(dir), Some(base)) = (&config.samples_dir, path.parent())
                    && dir.is_relative()
                {
                    config.samples_dir = Some(base.join(dir));
                }
                config
            }
            Err(e) => {
                let warning = if e.kind() == std::io::ErrorKind::NotFound {
                    format!(
                        "sin {}: teclas y colores por defecto (ver la guía)",
                        path.display()
                    )
                } else {
                    format!("{}: {e}; valores por defecto", path.display())
                };
                let mut config = Config {
                    warnings: vec![warning],
                    ..Config::default()
                };
                config.resolve_syntax(truecolor, std::env::var("TERM").ok().as_deref(), no_color());
                config
            }
        }
    }

    /// Lee el texto de un `config.toml`.
    pub fn parse(text: &str, truecolor: bool, name: &str) -> Config {
        let mut config = Config::default();
        let table: toml::Table = match text.parse() {
            Ok(table) => table,
            Err(e) => {
                let first = e.to_string().lines().next().unwrap_or("").to_string();
                config
                    .warnings
                    .push(format!("{name} está roto ({first}); valores por defecto"));
                return config;
            }
        };
        for (section, value) in &table {
            let Some(inner) = value.as_table() else {
                config.warnings.push(format!(
                    "{name}: «{section}» tendría que ser una sección [{section}]"
                ));
                continue;
            };
            match section.as_str() {
                "teclas" => config.keys.apply(inner, &mut config.warnings),
                "colores" => {
                    for (key, value) in inner {
                        if key == "sintaxis" {
                            match value.as_table() {
                                Some(table) => config.apply_syntax_colors(table),
                                None => config.warnings.push(
                                    "[colores] sintaxis: tendría que ser una sección [colores.sintaxis]".into(),
                                ),
                            }
                            continue;
                        }
                        let color = value
                            .as_str()
                            .map(String::from)
                            .or_else(|| value.as_integer().map(|n| n.to_string()))
                            .and_then(|text| theme::parse(&text, true));
                        match (color, theme::Role::from_key(key)) {
                            (Some(color), Some(role)) => config.look.overrides.push((role, color)),
                            (Some(_), None) => config.warnings.push(format!(
                                "[colores] «{key}» no existe (hay: {})",
                                theme::names().join(", ")
                            )),
                            (None, _) => config
                                .warnings
                                .push(format!("[colores] {key}: color no válido")),
                        }
                    }
                }
                "midi" => {
                    for (key, value) in inner {
                        let number = value.as_integer();
                        match (key.as_str(), number, value.as_bool()) {
                            ("nota_base", Some(n), _) if (0..=127).contains(&n) => {
                                config.midi.base_note = n as u8
                            }
                            ("canal", Some(n), _) if (1..=16).contains(&n) => {
                                config.midi.channel = Some(n as u8)
                            }
                            ("reloj", _, Some(on)) => config.midi.clock = on,
                            ("mpe", _, Some(on)) => config.midi.mpe = on,
                            ("bend", Some(n), _) if (1..=96).contains(&n) => {
                                config.midi.bend = Some(n as u8)
                            }
                            ("mandos", _, _) => {
                                let lines = value.as_array().map(|list| {
                                    list.iter()
                                        .map(|v| {
                                            v.as_str()
                                                .ok_or_else(|| "cada mando es un texto".to_string())
                                                .and_then(script::learn::Learned::parse)
                                        })
                                        .collect::<Vec<_>>()
                                });
                                match lines {
                                    Some(lines) => {
                                        for line in lines {
                                            match line {
                                                Ok(l) => config.learned.push(l),
                                                Err(e) => config
                                                    .warnings
                                                    .push(format!("[midi] mandos: {e}")),
                                            }
                                        }
                                    }
                                    None => config.warnings.push(
                                        "[midi] mandos: una lista de textos \
                                         [\"1 21 drums lowpass.cutoff 200 8000 log\"]"
                                            .into(),
                                    ),
                                }
                            }
                            ("macros", _, _) => match midi_macros(value) {
                                Some(list) => config.midi.macros = list,
                                None => config.warnings.push(format!(
                                    "[midi] macros: una lista de hasta {} controladores (0-127), \
                                     uno por macro: [21, 22, 23]",
                                    engine::MAX_MACROS
                                )),
                            },
                            ("nota_base" | "canal" | "reloj" | "mpe" | "bend", _, _) => {
                                config.warnings.push(format!(
                                    "[midi] {key}: valor no válido (nota_base 0-127, canal 1-16, \
                                     reloj true/false, mpe true/false, bend 1-96 semitonos)"
                                ))
                            }
                            _ => config.warnings.push(format!(
                                "[midi] «{key}» no existe (hay: nota_base, canal, reloj, mpe, bend, macros, mandos)"
                            )),
                        }
                    }
                }
                "editor" => {
                    for (key, value) in inner {
                        match (key.as_str(), terminal_words(value)) {
                            ("terminal", Some(words)) => config.editor_terminal = Some(words),
                            ("terminal", _) => config.warnings.push(
                                "[editor] terminal: un comando, como \"kitty --class sampler-editor -e\" o una lista de palabras".into(),
                            ),
                            ("raton", _) => match value.as_bool() {
                                Some(on) => config.editor.mouse = on,
                                None => config
                                    .warnings
                                    .push("[editor] raton: true o false".into()),
                            },
                            ("modo", _) => match value.as_str() {
                                Some("vim") => config.editor.vim = true,
                                Some("clasico" | "clásico") => config.editor.vim = false,
                                _ => config
                                    .warnings
                                    .push("[editor] modo: \"clasico\" o \"vim\"".into()),
                            },
                            ("salir_insert", _) => {
                                let keys: Vec<char> =
                                    value.as_str().map_or(Vec::new(), |s| s.chars().collect());
                                match keys[..] {
                                    [a, b] if a.is_alphanumeric() && b.is_alphanumeric() => {
                                        config.editor.insert_exit = [a, b]
                                    }
                                    _ => config.warnings.push(
                                        "[editor] salir_insert: dos letras seguidas, como \"jk\"".into(),
                                    ),
                                }
                            }
                            ("rueda_lineas", _) => {
                                match ranged(value, WHEEL_LINES) {
                                    Some(n) => config.editor.wheel_lines = n,
                                    None => config.warnings.push(
                                        "[editor] rueda_lineas: un número de 1 a 20".into(),
                                    ),
                                }
                            }
                            ("rueda_columnas", _) => {
                                match ranged(value, WHEEL_COLUMNS) {
                                    Some(n) => config.editor.wheel_columns = n,
                                    None => config.warnings.push(
                                        "[editor] rueda_columnas: un número de 1 a 40".into(),
                                    ),
                                }
                            }
                            ("margen", _) => match ranged(value, EDITOR_MARGIN) {
                                Some(n) => config.editor.margin = n,
                                None => config
                                    .warnings
                                    .push("[editor] margen: un número de 0 a 10".into()),
                            },
                            ("barras", _) => match value.as_bool() {
                                Some(on) => config.editor.bars = on,
                                None => config
                                    .warnings
                                    .push("[editor] barras: true o false".into()),
                            },
                            ("linter", _) => match value.as_bool() {
                                Some(on) => config.editor.linter = on,
                                None => config
                                    .warnings
                                    .push("[editor] linter: true o false".into()),
                            },
                            ("numeros_relativos", _) => match value.as_bool() {
                                Some(on) => config.editor.relative_numbers = on,
                                None => config
                                    .warnings
                                    .push("[editor] numeros_relativos: true o false".into()),
                            },
                            ("guias", _) => match value.as_bool() {
                                Some(on) => config.editor.indent_guides = on,
                                None => config
                                    .warnings
                                    .push("[editor] guias: true o false".into()),
                            },
                            ("cerrar_pares", _) => match value.as_bool() {
                                Some(on) => config.editor.close_pairs = on,
                                None => config
                                    .warnings
                                    .push("[editor] cerrar_pares: true o false".into()),
                            },
                            ("pareja", _) => match value.as_bool() {
                                Some(on) => config.editor.match_pairs = on,
                                None => config
                                    .warnings
                                    .push("[editor] pareja: true o false".into()),
                            },
                            ("ajuste_numeros", _) => match value.as_str() {
                                Some("ctrl") => config.editor.adjust.modifier = AdjustModifier::Ctrl,
                                Some("alt") => config.editor.adjust.modifier = AdjustModifier::Alt,
                                Some("no") => config.editor.adjust.modifier = AdjustModifier::Off,
                                _ => config.warnings.push(
                                    "[editor] ajuste_numeros: \"ctrl\", \"alt\" o \"no\" (Shift no: la terminal lo usa para seleccionar)".into(),
                                ),
                            },
                            ("ajuste_invertir", _) => match value.as_bool() {
                                Some(on) => config.editor.adjust.invert = on,
                                None => config
                                    .warnings
                                    .push("[editor] ajuste_invertir: true o false".into()),
                            },
                            ("ajuste_aceleracion", _) => match value.as_bool() {
                                Some(on) => config.editor.adjust.acceleration = on,
                                None => config
                                    .warnings
                                    .push("[editor] ajuste_aceleracion: true o false".into()),
                            },
                            ("ajuste_sensibilidad", _) => match value
                                .as_float()
                                .or_else(|| value.as_integer().map(|n| n as f64))
                                .filter(|s| ADJUST_SENSITIVITY.contains(s))
                            {
                                Some(s) => config.editor.adjust.sensitivity = s,
                                None => config.warnings.push(
                                    "[editor] ajuste_sensibilidad: un número de 0.1 a 10".into(),
                                ),
                            },
                            ("ajuste_pausa_ms", _) => match ranged(value, ADJUST_PAUSE_MS) {
                                Some(n) => config.editor.adjust.pause_ms = n,
                                None => config.warnings.push(
                                    "[editor] ajuste_pausa_ms: un número de 100 a 3000".into(),
                                ),
                            },
                            ("sintaxis", _) => match value.as_bool() {
                                Some(on) => config.syntax.on = on,
                                None => config
                                    .warnings
                                    .push("[editor] sintaxis: true o false".into()),
                            },
                            ("paleta", _) if value.as_str() == Some("tema") => {
                                config.syntax.follow_theme = true;
                            }
                            ("paleta", _) => match value.as_str().and_then(crate::syntax::palette) {
                                Some(p) => {
                                    config.syntax.palette = p;
                                    config.syntax.follow_theme = false;
                                }
                                None => config.warnings.push(format!(
                                    "[editor] paleta: \"tema\", {}",
                                    crate::syntax::PALETTES
                                        .iter()
                                        .map(|p| format!("\"{}\"", p.name))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )),
                            },
                            ("sintaxis_colores", _) => match value.as_str() {
                                Some("auto") => config.syntax.depth = None,
                                Some(name) if crate::syntax::Depth::NAMES.iter().any(|(n, _)| *n == name) => {
                                    config.syntax.depth = crate::syntax::Depth::NAMES
                                        .iter()
                                        .find(|(n, _)| *n == name)
                                        .map(|(_, d)| *d);
                                }
                                _ => config.warnings.push(
                                    "[editor] sintaxis_colores: \"auto\", \"truecolor\", \"256\" o \"16\"".into(),
                                ),
                            },
                            ("sintaxis_negrita", _) => match value.as_bool() {
                                Some(on) => config.syntax.bold = on,
                                None => config
                                    .warnings
                                    .push("[editor] sintaxis_negrita: true o false".into()),
                            },
                            ("fondo", _) => match value.as_str().and_then(|v| {
                                crate::syntax::Fill::NAMES.iter().find(|(n, _)| *n == v)
                            }) {
                                Some((_, fill)) => {
                                    config.syntax.fill = *fill;
                                    config.syntax.fill_set = true;
                                }
                                None => config
                                    .warnings
                                    .push("[editor] fondo: \"paleta\" o \"terminal\"".into()),
                            },
                            ("sintaxis_cursiva", _) => match value.as_bool() {
                                Some(on) => config.syntax.italic = on,
                                None => config
                                    .warnings
                                    .push("[editor] sintaxis_cursiva: true o false".into()),
                            },
                            ("linter_ms", _) => match ranged(value, LINTER_MS) {
                                Some(n) => config.editor.linter_ms = n,
                                None => config
                                    .warnings
                                    .push("[editor] linter_ms: un número de 50 a 5000".into()),
                            },
                            _ => config.warnings.push(format!(
                                "[editor] «{key}» no existe (hay: {})",
                                EDITOR_KEY_NAMES.join(", ")
                            )),
                        }
                    }
                }
                "resaltado" => config.apply_highlight(inner),
                "tema" => config.apply_theme(inner),
                "ocupacion" | "ocupación" => {
                    for (key, value) in inner {
                        match (key.as_str(), value.as_bool()) {
                            ("visible", Some(on)) => config.occupancy.visible = on,
                            ("visible", None) => config
                                .warnings
                                .push("[ocupacion] visible: true o false".into()),
                            _ => config.warnings.push(format!(
                                "[ocupacion] «{key}» no existe (hay: visible; los colores, hueco y sugerencia, en [colores])"
                            )),
                        }
                    }
                }
                "roll" => config.parse_roll(inner),
                "script" => {
                    for (key, value) in inner {
                        match key.as_str() {
                            "memoria" => match value
                                .as_integer()
                                .filter(|n| SCRIPT_MEMORY_MB.contains(&(*n as usize)) && *n > 0)
                            {
                                Some(n) => config.script.memory_mb = n as usize,
                                None => config.warnings.push(format!(
                                    "[script] memoria: MB, de {} a {}",
                                    SCRIPT_MEMORY_MB.start(),
                                    SCRIPT_MEMORY_MB.end()
                                )),
                            },
                            "tiempo" => match value
                                .as_float()
                                .or_else(|| value.as_integer().map(|n| n as f64))
                                .filter(|s| SCRIPT_SECONDS.contains(s))
                            {
                                Some(s) => {
                                    config.script.time_limit = std::time::Duration::from_secs_f64(s)
                                }
                                None => config.warnings.push(format!(
                                    "[script] tiempo: segundos, de {} a {}",
                                    SCRIPT_SECONDS.start(),
                                    SCRIPT_SECONDS.end()
                                )),
                            },
                            _ => config.warnings.push(format!(
                                "[script] «{key}» no existe (hay: memoria, tiempo)"
                            )),
                        }
                    }
                }
                "voces" => {
                    for (key, value) in inner {
                        let limit = value
                            .as_integer()
                            .filter(|n| (1..=engine::MAX_VOICE_LIMIT as i64).contains(n));
                        match (key.as_str(), limit) {
                            ("limite" | "límite", Some(n)) => config.voices.limit = n as usize,
                            ("limite" | "límite", None) => config.warnings.push(format!(
                                "[voces] limite: un número de 1 a {}",
                                engine::MAX_VOICE_LIMIT
                            )),
                            _ => config
                                .warnings
                                .push(format!("[voces] «{key}» no existe (hay: limite)")),
                        }
                    }
                }
                "interfaz" => {
                    for (key, value) in inner {
                        match key.as_str() {
                            "ascii" => match value.as_bool() {
                                Some(on) => config.interface.ascii = Some(on),
                                None => config
                                    .warnings
                                    .push("[interfaz] ascii: true o false".into()),
                            },
                            "refresco" => match value
                                .as_integer()
                                .filter(|n| REFRESH.contains(&(*n as u32)) && *n > 0)
                            {
                                Some(n) => config.interface.refresh = n as u32,
                                None => config.warnings.push(format!(
                                    "[interfaz] refresco: cuadros por segundo, de {} a {}",
                                    REFRESH.start(),
                                    REFRESH.end()
                                )),
                            },
                            "visuales_hz" => match value
                                .as_integer()
                                .filter(|n| VIZ_HZ.contains(&(*n as u32)) && *n > 0)
                            {
                                Some(n) => config.interface.viz_hz = n as u32,
                                None => config.warnings.push(format!(
                                    "[interfaz] visuales_hz: cuadros por segundo, de {} a {}",
                                    VIZ_HZ.start(),
                                    VIZ_HZ.end()
                                )),
                            },
                            "explorador" => match value.as_bool() {
                                Some(on) => config.interface.explorer = on,
                                None => config
                                    .warnings
                                    .push("[interfaz] explorador: true o false".into()),
                            },
                            "ancho_explorador" => match value.as_integer() {
                                Some(0) => config.interface.explorer_width = 0,
                                Some(n) if n > 0 && EXPLORER_WIDTHS.contains(&(n as u16)) => {
                                    config.interface.explorer_width = n as u16
                                }
                                _ => config.warnings.push(format!(
                                    "[interfaz] ancho_explorador: 0 o columnas, de {} a {}",
                                    EXPLORER_WIDTHS.start(),
                                    EXPLORER_WIDTHS.end()
                                )),
                            },
                            "alto_editor" => match value.as_integer() {
                                Some(0) => config.interface.editor_rows = 0,
                                Some(n) if n > 0 && EDITOR_ROWS.contains(&(n as u16)) => {
                                    config.interface.editor_rows = n as u16
                                }
                                _ => config.warnings.push(format!(
                                    "[interfaz] alto_editor: 0 o filas, de {} a {}",
                                    EDITOR_ROWS.start(),
                                    EDITOR_ROWS.end()
                                )),
                            },
                            "espectro" => match value.as_str().and_then(crate::viz::master::Look::from_name) {
                                Some(look) => config.interface.spectrum = look,
                                None => config.warnings.push(
                                    "[interfaz] espectro: \"relleno\", \"linea\", \"barras\" o \"espectrograma\"".into(),
                                ),
                            },
                            "bajo_consumo" => match value.as_bool() {
                                Some(on) => config.interface.low_power = on,
                                None => config
                                    .warnings
                                    .push("[interfaz] bajo_consumo: true o false".into()),
                            },
                            "espectro_modo" => {
                                match value.as_str().and_then(crate::viz::stereo::Mode::from_name)
                                {
                                    Some(mode) => config.interface.stereo_mode = mode,
                                    None => config.warnings.push(
                                        "[interfaz] espectro_modo: \"campo\" o \"espejo\"".into(),
                                    ),
                                }
                            }
                            "regla_marcas" => match value.as_str().and_then(crate::bar_line::Marks::from_name) {
                                Some(marks) => config.interface.ruler_marks = marks,
                                None => config.warnings.push(
                                    "[interfaz] regla_marcas: \"no\", \"tiempos\" o \"pasos\"".into(),
                                ),
                            },
                            "regla_subcelda" => match value.as_str().and_then(crate::bar_line::Subcell::from_name) {
                                Some(subcell) => config.interface.ruler_subcell = subcell,
                                None => config.warnings.push(
                                    "[interfaz] regla_subcelda: \"media\" u \"octavos\"".into(),
                                ),
                            },
                            "onda" => match value.as_str().and_then(|v| {
                                crate::theme::WaveStyle::NAMES
                                    .iter()
                                    .find(|(name, _)| *name == v)
                            }) {
                                Some((_, style)) => config.interface.wave = Some(*style),
                                None => config
                                    .warnings
                                    .push("[interfaz] onda: \"puntos\" o \"barras\"".into()),
                            },
                            _ => config.warnings.push(format!(
                                "[interfaz] «{key}» no existe (hay: {})",
                                INTERFACE_NAMES.join(", ")
                            )),
                        }
                    }
                }
                "dispositivos" => {
                    for (key, value) in inner {
                        if key == "terminal" {
                            match terminal_words(value) {
                                Some(words) => config.devices_terminal = Some(words),
                                None => config.warnings.push(
                                    "[dispositivos] terminal: un comando, como \"kitty --class sampler-dispositivos -e\" o una lista de palabras".into(),
                                ),
                            }
                            continue;
                        }
                        let kind = crate::devices::Kind::from_key(key);
                        match (kind, value.as_str()) {
                            (Some(kind), Some(name)) => config
                                .devices
                                .set(kind, (!name.is_empty()).then(|| name.to_string())),
                            (Some(_), None) => config.warnings.push(format!(
                                "[dispositivos] {key}: el nombre entre comillas"
                            )),
                            (None, _) => config.warnings.push(format!(
                                "[dispositivos] «{key}» no existe (hay: audio, midi_entrada, midi_salida, terminal)"
                            )),
                        }
                    }
                }
                "samples" => {
                    for (key, value) in inner {
                        match (key.as_str(), value.as_str()) {
                            ("carpeta", Some(dir)) if !dir.trim().is_empty() => {
                                config.samples_dir = Some(expand_home(dir.trim()));
                            }
                            ("carpeta", _) => config.warnings.push(
                                "[samples] carpeta: una ruta entre comillas, como \"~/samples\""
                                    .into(),
                            ),
                            (other, _) => config
                                .warnings
                                .push(format!("[samples] «{other}» no existe (hay: carpeta)")),
                        }
                    }
                }
                other => config.warnings.push(format!(
                    "{name}: sección [{other}] desconocida (hay: tema, teclas, colores, midi, editor, resaltado, ocupacion, roll, voces, dispositivos, samples)"
                )),
            }
        }
        // La sintaxis, al final: la paleta y los colores sueltos pueden
        // venir en cualquier orden.
        config.resolve_syntax(truecolor, None, false);
        if let Some(warning) = config.syntax.warning() {
            config.warnings.push(warning);
        }
        if let Some(warning) = config.look.warning() {
            config.warnings.push(warning);
        }
        config
    }

    /// Resuelve los colores de sintaxis para la terminal: con
    /// `sintaxis_colores = "auto"`, truecolor si `truecolor` y si no según
    /// `term` (`TERM`); con `no_color` (`NO_COLOR`), sin colores de sintaxis.
    pub fn resolve_syntax(&mut self, truecolor: bool, term: Option<&str>, no_color: bool) {
        use crate::syntax::Depth;
        let depth = self
            .syntax
            .depth
            .unwrap_or_else(|| Depth::detect(truecolor, term));
        self.syntax_depth = depth;
        self.syntax_off = no_color;
        self.look.syntax = self.syntax.clone();
        self.look.syntax_depth = depth;
        self.look.depth = if truecolor {
            Depth::TrueColor
        } else {
            match Depth::detect(false, term) {
                Depth::Colors16 => Depth::Colors16,
                _ => Depth::Colors256,
            }
        };
        self.look.no_color = no_color;
        self.theme = self.look.build();
    }

    /// Lee `[colores.sintaxis]`: un color por clase, `fondo` y `texto`.
    fn apply_syntax_colors(&mut self, table: &toml::Table) {
        for (key, value) in table {
            // Sin degradar aún: se resuelve con la profundidad de la sintaxis.
            let color = value
                .as_str()
                .map(String::from)
                .or_else(|| value.as_integer().map(|n| n.to_string()))
                .and_then(|text| theme::parse(&text, true));
            let Some(color) = color else {
                self.warnings
                    .push(format!("[colores.sintaxis] {key}: color no válido"));
                continue;
            };
            match key.as_str() {
                "fondo" => self.syntax.background = Some(color),
                "texto" => self.syntax.text = Some(color),
                name => match script::syntax::Class::ALL.iter().find(|c| c.key() == name) {
                    Some(class) => self.syntax.overrides.push((*class, color)),
                    None => self.warnings.push(format!(
                        "[colores.sintaxis] «{name}» no existe (hay: {})",
                        script::syntax::Class::ALL
                            .iter()
                            .map(|c| c.key())
                            .chain(crate::syntax::EXTRA_KEYS.iter().map(|(k, _)| *k))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                },
            }
        }
    }
}

/// Las claves de `[tema]`, con lo que hacen y su valor por defecto (para
/// la guía).
pub const THEME_KEYS: &[(&str, &str, &str)] = &[
    (
        "nombre",
        "el tema de toda la interfaz (Ver › Tema lo cambia en vivo y lo guarda aquí)",
        "`\"darkvoid\"`",
    ),
    (
        "fondo",
        "`\"tema\"` pinta el fondo del tema en toda la pantalla; `\"terminal\"` deja el de la terminal (y su transparencia). Con un tema claro hace falta el del tema, y con `\"terminal\"` se avisa",
        "`\"tema\"`",
    ),
    (
        "realce",
        "aproxima el `glow` de darkvoid: palabras clave, funciones, nombres y operadores en negrita y algo más claros (`true`/`false`)",
        "`false`",
    ),
    (
        "negrita",
        "la negrita en toda la interfaz (`true`/`false`)",
        "`true`",
    ),
    (
        "cursiva",
        "la cursiva en toda la interfaz (`true`/`false`)",
        "`true`",
    ),
    (
        "subrayado",
        "el subrayado en toda la interfaz (`true`/`false`)",
        "`true`",
    ),
];

impl Config {
    /// Aplica `[tema]`; lo que no vale se avisa y se queda como está.
    fn apply_theme(&mut self, table: &toml::Table) {
        for (key, value) in table {
            let flag = |warnings: &mut Vec<String>, slot: &mut bool| match value.as_bool() {
                Some(on) => *slot = on,
                None => warnings.push(format!("[tema] {key}: true o false")),
            };
            match key.as_str() {
                "nombre" => match value.as_str() {
                    Some(name) if theme::themes::find(name).is_some() => {
                        self.look.name = name.to_string();
                    }
                    _ => self.warnings.push(format!(
                        "[tema] nombre: {} (sigue {})",
                        theme::themes::names()
                            .iter()
                            .map(|n| format!("\"{n}\""))
                            .collect::<Vec<_>>()
                            .join(", "),
                        self.look.name
                    )),
                },
                "fondo" => match value
                    .as_str()
                    .and_then(|v| theme::Background::NAMES.iter().find(|(n, _)| *n == v))
                {
                    Some((_, background)) => self.look.background = *background,
                    None => self
                        .warnings
                        .push("[tema] fondo: \"tema\" o \"terminal\"".into()),
                },
                "realce" => flag(&mut self.warnings, &mut self.look.glow),
                "negrita" => flag(&mut self.warnings, &mut self.look.attrs.bold),
                "cursiva" => flag(&mut self.warnings, &mut self.look.attrs.italic),
                "subrayado" => flag(&mut self.warnings, &mut self.look.attrs.underline),
                _ => self.warnings.push(format!(
                    "[tema] «{key}» no existe (hay: {})",
                    THEME_KEYS
                        .iter()
                        .map(|(k, _, _)| *k)
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            }
        }
    }

    /// Aplica `[resaltado]`; lo que no vale se avisa y se queda como está.
    fn apply_highlight(&mut self, table: &toml::Table) {
        for (key, value) in table {
            match key.as_str() {
                "activo" => match value.as_bool() {
                    Some(on) => self.highlight.enabled = on,
                    None => self
                        .warnings
                        .push("[resaltado] activo: true o false".into()),
                },
                "estilo" => {
                    let mode = value.as_str().and_then(|text| {
                        theme::HighlightMode::NAMES
                            .iter()
                            .find(|(name, _)| *name == text)
                    });
                    match mode {
                        Some((_, mode)) => self.look.highlight_mode = *mode,
                        None => self.warnings.push(
                            "[resaltado] estilo: \"fondo\", \"subrayado\" o \"invertido\"".into(),
                        ),
                    }
                }
                "colores" => {
                    let list = match value {
                        toml::Value::Array(list) => list.clone(),
                        other => vec![other.clone()],
                    };
                    let colors: Option<Vec<_>> = list
                        .iter()
                        .map(|v| {
                            let text = v
                                .as_str()
                                .map(String::from)
                                .or_else(|| v.as_integer().map(|n| n.to_string()))?;
                            theme::parse(&text, true)
                        })
                        .collect();
                    match colors {
                        Some(colors) if !colors.is_empty() => self.look.tracks = colors,
                        _ => self.warnings.push(
                            "[resaltado] colores: una lista de colores (nombre, #rrggbb o un número de la paleta de 256)".into(),
                        ),
                    }
                }
                "retardo_ms" => {
                    let ms = value
                        .as_float()
                        .or_else(|| value.as_integer().map(|n| n as f64))
                        .filter(|ms| (0.0..=MAX_HIGHLIGHT_DELAY_MS).contains(ms));
                    match ms {
                        Some(ms) => self.highlight.delay_ms = ms,
                        None => self
                            .warnings
                            .push("[resaltado] retardo_ms: de 0 a 1000".into()),
                    }
                }
                _ => self.warnings.push(format!(
                    "[resaltado] «{key}» no existe (hay: activo, estilo, colores, retardo_ms)"
                )),
            }
        }
    }
}

impl Config {
    /// `[roll]` y su `[roll.teclas]`.
    fn parse_roll(&mut self, inner: &toml::Table) {
        for (key, value) in inner {
            match key.as_str() {
                "visible" | "ajustar" | "escuchar_al_insertar" => match value.as_bool() {
                    Some(on) => match key.as_str() {
                        "visible" => self.roll.visible = on,
                        "ajustar" => self.roll.snap_on = on,
                        _ => self.roll.preview_on_insert = on,
                    },
                    None => self.warnings.push(format!("[roll] {key}: true o false")),
                },
                "zoom" => match value.as_str() {
                    Some("auto") => self.roll.zoom = None,
                    Some(name) if crate::roll_panel::Zoom::from_name(name).is_some() => {
                        self.roll.zoom = crate::roll_panel::Zoom::from_name(name)
                    }
                    _ => self.warnings.push(
                        "[roll] zoom: \"auto\", \"1/32\", \"1/16\", \"1/8\" o \"1/4\"".into(),
                    ),
                },
                "rejilla" => {
                    let steps = value
                        .as_str()
                        .and_then(|v| ROLL_SNAPS.iter().find(|(n, _)| *n == v))
                        .map(|(_, s)| *s);
                    match steps {
                        Some(steps) => self.roll.snap = steps,
                        None => self.warnings.push(
                            "[roll] rejilla: \"1/16\", \"1/8\", \"1/4\", \"1/2\" o \"1/1\"".into(),
                        ),
                    }
                }
                "terminal" => match terminal_words(value) {
                    Some(words) => self.roll.terminal = Some(words),
                    None => self.warnings.push(
                        "[roll] terminal: un comando, como \"kitty --class sampler-roll -e\" o una lista de palabras".into(),
                    ),
                },
                "teclas" => {
                    let Some(table) = value.as_table() else {
                        self.warnings
                            .push("[roll.teclas]: una tabla de orden = tecla".into());
                        continue;
                    };
                    for (name, keys) in table {
                        let keys: Option<Vec<String>> = match keys {
                            toml::Value::String(k) => Some(vec![k.clone()]),
                            toml::Value::Array(list) => {
                                list.iter().map(|v| v.as_str().map(String::from)).collect()
                            }
                            _ => None,
                        };
                        let result = match keys {
                            Some(keys) => self.roll.keys.set(name, &keys),
                            None => Err(format!(
                                "[roll.teclas] {name}: una tecla o una lista de teclas"
                            )),
                        };
                        if let Err(e) = result {
                            self.warnings.push(e);
                        }
                    }
                }
                _ => self.warnings.push(format!(
                    "[roll] «{key}» no existe (hay: visible, zoom, rejilla, ajustar, escuchar_al_insertar, terminal, teclas; los colores, roll_* en [colores])"
                )),
            }
        }
    }
}

/// Marcas de la tabla de la configuración en la guía.
#[cfg(test)]
const GUIDE_BEGIN: &str = "<!-- config:inicio (generado desde tui/src/config.rs) -->";
#[cfg(test)]
const GUIDE_END: &str = "<!-- config:fin -->";

/// Tablas de `[teclas]` y `[colores]` para `docs/GUIA.md`.
#[cfg(test)]
fn guide_markdown() -> String {
    let mut out = String::from("| En `[teclas]` | Acción | Por defecto |\n| --- | --- | --- |\n");
    for (name, bound, keys) in BINDABLE {
        let what = match bound {
            Bound::Palette => "Abrir la paleta de comandos (F1 la abre siempre)".to_string(),
            Bound::Action(a) => crate::palette::ACTIONS
                .iter()
                .find(|d| d.action == *a)
                .map_or(String::new(), |d| d.name.to_string()),
        };
        let keys: Vec<String> = keys.iter().map(|k| format!("`{k}`")).collect();
        let keys = if keys.is_empty() {
            "—".to_string()
        } else {
            keys.join(", ")
        };
        out.push_str(&format!("| `{name}` | {what} | {keys} |\n"));
    }
    out.push_str("\n| En `[tema]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in THEME_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[colores]` | Para |\n| --- | --- |\n");
    for role in theme::Role::ALL {
        out.push_str(&format!("| `{}` | {} |\n", role.key(), role.description()));
    }
    out.push_str("\n| En `[colores.sintaxis]` | Para |\n| --- | --- |\n");
    for class in script::syntax::Class::ALL {
        out.push_str(&format!(
            "| `{}` | {} |\n",
            class.key(),
            class.description()
        ));
    }
    for (name, what) in crate::syntax::EXTRA_KEYS {
        out.push_str(&format!("| `{name}` | {what} |\n"));
    }
    out.push_str("\n| En `[editor]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in EDITOR_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[resaltado]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in HIGHLIGHT_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[ocupacion]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in OCCUPANCY_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[roll]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in ROLL_CONFIG_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[roll.teclas]` | Orden | Por defecto |\n| --- | --- | --- |\n");
    for (name, _, keys, what) in crate::roll_keys::ROLL_KEYS {
        let keys: Vec<String> = keys.iter().map(|k| format!("`{k}`")).collect();
        out.push_str(&format!("| `{name}` | {what} | {} |\n", keys.join(", ")));
    }
    out.push_str("\n| En `[script]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in SCRIPT_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[voces]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in VOICES_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[interfaz]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in INTERFACE_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[dispositivos]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in DEVICES_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out.push_str("\n| En `[samples]` | Para | Por defecto |\n| --- | --- | --- |\n");
    for (name, what, default) in SAMPLES_KEYS {
        out.push_str(&format!("| `{name}` | {what} | {default} |\n"));
    }
    out
}

/// `~` y `~/…` al principio, con la carpeta de casa (`$HOME`).
pub fn expand_home(path: &str) -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match (path, home) {
        ("~", Some(home)) => home,
        (p, Some(home)) if p.starts_with("~/") => home.join(&p[2..]),
        (p, _) => PathBuf::from(p),
    }
}

/// Un comando de terminal: un texto (se parte por los espacios) o una
/// lista de palabras; `None` si no es ninguna de las dos o está vacío.
fn terminal_words(value: &toml::Value) -> Option<Vec<String>> {
    let words: Option<Vec<String>> = match value {
        toml::Value::String(s) => Some(s.split_whitespace().map(String::from).collect()),
        toml::Value::Array(list) => list.iter().map(|v| v.as_str().map(String::from)).collect(),
        _ => None,
    };
    words.filter(|w| !w.is_empty())
}

/// Escribe `[midi] mandos` en `path` con `learned` sin tocar lo demás
/// (comentarios incluidos): sustituye la lista que haya o la pone al final
/// de `[midi]` (o añade la sección). En un temporal y luego en su sitio.
pub fn save_learned(path: &Path, learned: &[script::learn::Learned]) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let updated = with_learned(&text, learned);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    script::atomic::write(path, updated)
}

/// El texto de un `config.toml` con `[midi] mandos` puesto a `learned`.
pub fn with_learned(text: &str, learned: &[script::learn::Learned]) -> String {
    let header = |line: &str| {
        let line = line.split('#').next().unwrap_or("").trim();
        line.starts_with('[')
            .then(|| line.trim_matches(['[', ']']).trim().to_string())
    };
    let mut entry = vec!["mandos = [".to_string()];
    for l in learned {
        entry.push(format!("  {},", toml_string(&l.to_line())));
    }
    entry.push("]".to_string());
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let Some(start) = lines
        .iter()
        .position(|l| header(l).as_deref() == Some("midi"))
    else {
        let mut out = text.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("[midi]\n");
        for line in entry {
            out.push_str(&line);
            out.push('\n');
        }
        return out;
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| header(l).is_some())
        .map_or(lines.len(), |i| start + 1 + i);
    // La lista que haya (en una línea o en varias, hasta su `]`).
    let old = (start + 1..end).find(|&i| {
        lines[i]
            .split_once('=')
            .is_some_and(|(k, _)| k.trim().trim_matches('"') == "mandos")
    });
    match old {
        Some(first) => {
            let last = (first..end)
                .find(|&i| lines[i].split('#').next().unwrap_or("").contains(']'))
                .unwrap_or(first);
            lines.splice(first..=last, entry);
        }
        None => {
            // Detrás de la última clave de la sección.
            let at = (start + 1..end)
                .rev()
                .find(|&i| !lines[i].trim().is_empty())
                .map_or(start + 1, |i| i + 1);
            lines.splice(at..at, entry);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Guarda `values` (clave y valor ya en TOML) en `[section]` de `path` sin
/// tocar lo demás (comentarios incluidos): cambia la línea de cada clave
/// o la añade al final de la sección (o la sección al final). En un
/// temporal y luego en su sitio; si no cambia nada, no escribe.
pub fn save_keys(path: &Path, section: &str, values: &[(&str, String)]) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let updated = with_keys(&text, section, values);
    if updated == text {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    script::atomic::write(path, updated)
}

/// El texto de un `config.toml` con `values` puestos en `[section]`.
pub fn with_keys(text: &str, section: &str, values: &[(&str, String)]) -> String {
    let header = |line: &str| {
        let line = line.split('#').next().unwrap_or("").trim();
        line.starts_with('[')
            .then(|| line.trim_matches(['[', ']']).trim().to_string())
    };
    let key_of = |line: &str| {
        line.split_once('=')
            .map(|(k, _)| k.trim().trim_matches('"').to_string())
    };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let start = match lines
        .iter()
        .position(|l| header(l).as_deref() == Some(section))
    {
        Some(start) => start,
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{section}]"));
            lines.len() - 1
        }
    };
    for (key, value) in values {
        let end = lines[start + 1..]
            .iter()
            .position(|l| header(l).is_some())
            .map_or(lines.len(), |i| start + 1 + i);
        let entry = format!("{key} = {value}");
        match (start + 1..end).find(|&i| key_of(&lines[i]).as_deref() == Some(key)) {
            Some(i) => lines[i] = entry,
            None => {
                let at = (start + 1..end)
                    .rev()
                    .find(|&i| !lines[i].trim().is_empty())
                    .map_or(start + 1, |i| i + 1);
                lines.insert(at, entry);
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Guarda lo elegido en `[dispositivos]` de `path` sin tocar lo demás
/// (comentarios incluidos): cambia o quita las líneas de esas claves, o
/// añade la sección al final. Se escribe entero en un temporal y se cambia
/// por el de verdad.
pub fn save_devices(path: &Path, choice: &crate::devices::Choice) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let updated = with_devices(&text, choice);
    if updated == text {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    script::atomic::write(path, updated)
}

/// Guarda el tema elegido en `[tema] nombre` de `config.toml`, sin tocar
/// nada más (comentarios y orden incluidos). Si la clave está escrita de
/// una forma que no se puede cambiar sin riesgo (en línea, con puntos), no
/// lo toca y lo dice.
pub fn save_theme(path: &Path, name: &str) -> std::io::Result<()> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let updated = with_theme(&text, name).map_err(std::io::Error::other)?;
    if updated == text {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    script::atomic::write(path, updated)
}

/// El texto de un `config.toml` con `[tema] nombre = name`: cambia solo esa
/// línea (o la añade al principio de `[tema]`, o añade la sección al
/// final). El resultado se vuelve a leer: si no dice `name` o cambia
/// alguna otra cosa, es un error y el archivo no se toca.
pub fn with_theme(text: &str, name: &str) -> Result<String, String> {
    let header = |line: &str| {
        let line = line.trim();
        let line = line.split('#').next().unwrap_or("").trim();
        line.starts_with('[')
            .then(|| line.trim_matches(['[', ']']).trim().to_string())
    };
    let entry = format!("nombre = {}", toml_string(name));
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let section = lines
        .iter()
        .position(|l| header(l).as_deref() == Some("tema"));
    let out = match section {
        None => {
            let mut out = text.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str("[tema]\n");
            out.push_str(&entry);
            out.push('\n');
            out
        }
        Some(start) => {
            let end = lines[start + 1..]
                .iter()
                .position(|l| header(l).is_some())
                .map_or(lines.len(), |i| start + 1 + i);
            let key = lines[start + 1..end].iter().position(|l| {
                l.split_once('=')
                    .is_some_and(|(k, _)| k.trim().trim_matches('"') == "nombre")
            });
            match key {
                Some(i) => {
                    let line = &lines[start + 1 + i];
                    // Lo que haya detrás del valor (un comentario), se
                    // conserva.
                    let comment = line
                        .split_once('=')
                        .and_then(|(_, v)| comment_of(v))
                        .map_or(String::new(), |c| format!(" {c}"));
                    let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                    lines[start + 1 + i] = format!("{indent}{entry}{comment}");
                }
                None => lines.insert(start + 1, entry.clone()),
            }
            let mut out = lines.join("\n");
            if text.ends_with('\n') || text.is_empty() {
                out.push('\n');
            }
            out
        }
    };
    // Se comprueba leyéndolo: dice el nombre, y lo demás no cambia.
    let before: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        format!("config.toml no se lee ({}); no se toca", e.message())
    })?;
    let after: toml::Table = out
        .parse()
        .map_err(|_| "no se pudo escribir [tema] nombre sin riesgo; no se toca".to_string())?;
    let mut expected = before.clone();
    let tema = expected
        .entry("tema")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    match tema.as_table_mut() {
        Some(table) => {
            table.insert("nombre".into(), toml::Value::String(name.into()));
        }
        None => return Err("[tema] no es una sección; no se toca".into()),
    }
    if after != expected {
        return Err(
            "[tema] nombre está escrito de una forma que no se puede cambiar sin riesgo (en línea o con puntos); no se toca"
                .into(),
        );
    }
    Ok(out)
}

/// El comentario de detrás de un valor sencillo de TOML (`"x" # nota`).
fn comment_of(value: &str) -> Option<&str> {
    let mut in_string = None;
    for (i, ch) in value.char_indices() {
        match (in_string, ch) {
            (None, '"' | '\'') => in_string = Some(ch),
            (Some(q), c) if c == q => in_string = None,
            (None, '#') => return Some(value[i..].trim_end()),
            _ => {}
        }
    }
    None
}

/// El texto de un `config.toml` con `[dispositivos]` puesto a `choice`.
pub fn with_devices(text: &str, choice: &crate::devices::Choice) -> String {
    use crate::devices::Kind;
    let header = |line: &str| {
        let line = line.trim();
        let line = line.split('#').next().unwrap_or("").trim();
        line.starts_with('[')
            .then(|| line.trim_matches(['[', ']']).trim().to_string())
    };
    let key_of = |line: &str| {
        let (key, _) = line.split_once('=')?;
        let key = key.trim().trim_matches('"');
        Kind::from_key(key)
    };
    let entry = |kind: Kind, value: &str| format!("{} = {}", kind.key(), toml_string(value));
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let section = lines
        .iter()
        .position(|l| header(l).as_deref() == Some("dispositivos"));
    let Some(start) = section else {
        let wanted: Vec<String> = Kind::ALL
            .into_iter()
            .filter_map(|k| choice.get(k).map(|v| entry(k, v)))
            .collect();
        if wanted.is_empty() {
            return text.to_string();
        }
        let mut out = text.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str("[dispositivos]\n");
        for line in wanted {
            out.push_str(&line);
            out.push('\n');
        }
        return out;
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| header(l).is_some())
        .map_or(lines.len(), |i| start + 1 + i);
    let mut seen = Vec::new();
    let mut body: Vec<String> = Vec::new();
    for line in &lines[start + 1..end] {
        match key_of(line) {
            Some(kind) if !seen.contains(&kind) => {
                seen.push(kind);
                if let Some(value) = choice.get(kind) {
                    body.push(entry(kind, value));
                }
            }
            // Una clave repetida (TOML no la deja): fuera.
            Some(_) => {}
            None => body.push(line.clone()),
        }
    }
    // Las que faltan, tras la última clave (antes de las líneas en blanco
    // del final de la sección).
    let tail = body
        .iter()
        .rev()
        .take_while(|l| l.trim().is_empty())
        .count();
    let at = body.len() - tail;
    let missing: Vec<String> = Kind::ALL
        .into_iter()
        .filter(|k| !seen.contains(k))
        .filter_map(|k| choice.get(k).map(|v| entry(k, v)))
        .collect();
    body.splice(at..at, missing);
    lines.splice(start + 1..end, body);
    let mut out = lines.join("\n");
    if text.ends_with('\n') || text.is_empty() {
        out.push('\n');
    }
    out
}

/// Una cadena de TOML con sus escapes.
fn toml_string(value: &str) -> String {
    let mut out = String::from('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Color;

    #[test]
    fn the_interface_section() {
        let c = Config::parse("[interfaz]\nascii = true\nrefresco = 60\n", false, "c");
        assert_eq!(c.interface.ascii, Some(true));
        assert_eq!(c.interface.refresh, 60);
        assert!(c.interface.ascii());
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        let c = Config::parse("[interfaz]\nrefresco = 500\nzz = 1\n", false, "c");
        assert_eq!(c.interface.refresh, DEFAULT_REFRESH);
        assert_eq!(c.warnings.len(), 2, "{:?}", c.warnings);
        // El refresco del scope y el espectro del master, aparte.
        let c = Config::parse("[interfaz]\nvisuales_hz = 5\n", false, "c");
        assert_eq!(
            (c.interface.viz_hz, c.interface.refresh),
            (5, DEFAULT_REFRESH)
        );
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        let c = Config::parse("[interfaz]\nvisuales_hz = 0\n", false, "c");
        assert_eq!(c.interface.viz_hz, DEFAULT_VIZ_HZ);
        assert!(c.warnings[0].contains("visuales_hz"), "{:?}", c.warnings);
        assert_eq!(Config::default().interface.viz_rate(), DEFAULT_VIZ_HZ);
        // Bajo consumo: el refresco, como mucho el suyo (uno más bajo se
        // queda).
        let c = Config::parse("[interfaz]\nbajo_consumo = true\n", false, "c");
        assert!(c.interface.low_power && c.warnings.is_empty());
        assert_eq!(c.interface.frame_rate(), LOW_POWER_REFRESH);
        // ...y el scope y el espectro del master, como mucho a la mitad
        // del refresco (uno más bajo se queda).
        assert_eq!(c.interface.viz_rate(), LOW_POWER_REFRESH / 2);
        let c = Config::parse(
            "[interfaz]\nbajo_consumo = true\nvisuales_hz = 3\n",
            false,
            "c",
        );
        assert_eq!(c.interface.viz_rate(), 3);
        let c = Config::parse(
            "[interfaz]\nbajo_consumo = true\nrefresco = 10\n",
            false,
            "c",
        );
        assert_eq!(c.interface.frame_rate(), 10);
        assert_eq!(Config::default().interface.frame_rate(), DEFAULT_REFRESH);
        let c = Config::parse("[interfaz]\nbajo_consumo = 1\n", false, "c");
        assert!(!c.interface.low_power && c.warnings.len() == 1);
        // El modo de la ventana del espectro estéreo.
        let c = Config::parse("[interfaz]\nespectro_modo = \"espejo\"\n", false, "c");
        assert_eq!(c.interface.stereo_mode, crate::viz::stereo::Mode::Mirror);
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        assert_eq!(
            Config::default().interface.stereo_mode,
            crate::viz::stereo::Mode::Field
        );
        let c = Config::parse("[interfaz]\nespectro_modo = \"x\"\n", false, "c");
        assert_eq!(c.interface.stereo_mode, crate::viz::stereo::Mode::Field);
        assert!(c.warnings[0].contains("espectro_modo"));
        // `onda`: sin ponerla, nada fijado (puntos, o barras con el bajo
        // consumo); puesta, lo que diga; un valor que no existe avisa y
        // el resto se lee.
        use crate::theme::WaveStyle;
        assert_eq!(Config::default().interface.wave, None);
        for (value, wave, warnings) in [
            ("\"puntos\"", Some(WaveStyle::Dots), 0),
            ("\"barras\"", Some(WaveStyle::Bars), 0),
            ("3", None, 1),
            ("\"lineas\"", None, 1),
        ] {
            let c = Config::parse(
                &format!("[interfaz]\nonda = {value}\nrefresco = 20\nbajo_consumo = true\n"),
                false,
                "c",
            );
            assert_eq!(c.interface.refresh, 20);
            assert!(c.interface.low_power);
            assert_eq!(c.interface.wave, wave, "{value}");
            assert_eq!(c.warnings.len(), warnings, "{:?}", c.warnings);
        }
    }

    #[test]
    fn the_script_section() {
        let c = Config::parse("[script]\nmemoria = 64\ntiempo = 0.5\n", false, "c");
        assert_eq!(c.script.memory_mb, 64);
        assert_eq!(c.script.time_limit, std::time::Duration::from_millis(500));
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        // Un entero también vale como segundos.
        let c = Config::parse("[script]\ntiempo = 5\n", false, "c");
        assert_eq!(c.script.time_limit, std::time::Duration::from_secs(5));
        // Fuera de rango, o una clave que no existe: el de siempre y aviso.
        let c = Config::parse("[script]\nmemoria = 0\ntiempo = 600\nzz = 1\n", false, "c");
        assert_eq!(c.script, ScriptConfig::default());
        assert_eq!(c.warnings.len(), 3, "{:?}", c.warnings);
        assert_eq!(ScriptConfig::default().memory_mb, 256);
    }

    #[test]
    fn the_guide_lists_the_config() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/GUIA.md");
        let guide = std::fs::read_to_string(path).unwrap();
        let begin = guide
            .find(GUIDE_BEGIN)
            .expect("faltan las marcas config:inicio/config:fin")
            + GUIDE_BEGIN.len();
        let end = guide[begin..].find(GUIDE_END).unwrap() + begin;
        let updated = format!(
            "{}\n\n{}\n{}",
            &guide[..begin],
            guide_markdown(),
            &guide[end..]
        );
        if std::env::var_os("ACTUALIZAR_GUIA").is_some() {
            std::fs::write(path, &updated).unwrap();
            return;
        }
        assert!(
            updated == guide,
            "docs/GUIA.md no coincide con tui/src/config.rs: \
             ACTUALIZAR_GUIA=1 cargo test -p tui the_guide_lists_the_config"
        );
    }

    #[test]
    fn the_samples_folder_expands_home_and_is_relative_to_the_config() {
        let config = Config::parse(
            "[samples]\ncarpeta = \"~/songsproject/samples\"\n",
            true,
            "c",
        );
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(config.samples_dir, Some(home.join("songsproject/samples")));
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        let dir = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../target/tmp/config_samples"
        ));
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "[samples]\ncarpeta = \"mis-samples\"\n",
        )
        .unwrap();
        let config = Config::load(&dir.join("config.toml"), true);
        assert_eq!(config.samples_dir, Some(dir.join("mis-samples")));
        let config = Config::parse("[samples]\ncarpeta = 3\notra = 1\n", true, "c");
        assert_eq!(config.samples_dir, None);
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);
    }

    #[test]
    fn the_roll_section_and_its_keys() {
        let config = Config::parse(
            "[roll]\nvisible = true\nzoom = \"1/8\"\nrejilla = \"1/4\"\najustar = false\n\
             escuchar_al_insertar = true\nterminal = \"foot -e\"\n\
             [roll.teclas]\ninsertar = \"n\"\nborrar = [\"x\", \"delete\"]\n\
             [colores]\nroll_fuera = \"red\"\n",
            false,
            "config.toml",
        );
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        let roll = &config.roll;
        assert!(roll.visible && !roll.snap_on && roll.preview_on_insert);
        assert_eq!(roll.zoom, Some(crate::roll_panel::Zoom::Z8));
        assert_eq!(roll.snap, 4);
        assert_eq!(
            roll.terminal.as_deref(),
            Some(&["foot".to_string(), "-e".into()][..])
        );
        let n = Input {
            key: Key::Char('n'),
            ..Input::default()
        };
        assert_eq!(roll.keys.lookup(&n), Some(crate::roll_keys::RollOp::Insert));
        assert_eq!(config.theme.roll_outside, Color::Red);
        // Lo que no vale, avisado; lo demás, por defecto.
        let config = Config::parse(
            "[roll]\nzoom = \"1/3\"\nrejilla = 2\nvolar = 1\n[roll.teclas]\nvolar = \"q\"\n",
            false,
            "config.toml",
        );
        assert_eq!(config.warnings.len(), 4, "{:?}", config.warnings);
        assert_eq!(config.roll.zoom, None);
        assert_eq!(config.roll.snap, 1);
    }

    #[test]
    fn the_devices_section_names_them() {
        let config = Config::parse(
            "[dispositivos]\naudio = \"Auriculares USB\"\nmidi_entrada = \"Seaboard:Seaboard MIDI 1\"\n\
             midi_salida = \"\"\n",
            true,
            "c",
        );
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        assert_eq!(config.devices.audio.as_deref(), Some("Auriculares USB"));
        assert_eq!(
            config.devices.midi_in.as_deref(),
            Some("Seaboard:Seaboard MIDI 1")
        );
        // Vacío: el puerto virtual.
        assert_eq!(config.devices.midi_out, None);
        let config = Config::parse("[dispositivos]\naudio = 2\nmidi = \"x\"\n", true, "c");
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);
        assert_eq!(config.devices, crate::devices::Choice::default());
    }

    #[test]
    fn saving_the_devices_keeps_everything_else() {
        use crate::devices::Choice;
        let choice = Choice {
            audio: Some("Auriculares \"USB\"".into()),
            midi_in: Some("Seaboard:Seaboard MIDI 1".into()),
            midi_out: None,
        };
        // Sin sección: se añade al final.
        let text = "# mis teclas\n[teclas]\nguardar = \"alt-s\" # así\n";
        let saved = with_devices(text, &choice);
        assert_eq!(
            saved,
            "# mis teclas\n[teclas]\nguardar = \"alt-s\" # así\n\n[dispositivos]\n\
             audio = \"Auriculares \\\"USB\\\"\"\nmidi_entrada = \"Seaboard:Seaboard MIDI 1\"\n"
        );
        let config = Config::parse(&saved, true, "c");
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        assert_eq!(config.devices, choice);
        // Otra vez lo mismo: no cambia nada.
        assert_eq!(with_devices(&saved, &choice), saved);

        // Con sección: cambia sus líneas, quita las que pasan a por
        // defecto, añade las que faltan y deja comentarios y lo de después.
        let text = "[dispositivos] # elegidos en el panel\n# el bueno:\naudio = \"viejo\"\n\
                    midi_salida = \"Surge\"\n\n[midi]\ncanal = 2\n";
        let saved = with_devices(text, &choice);
        assert_eq!(
            saved,
            "[dispositivos] # elegidos en el panel\n# el bueno:\naudio = \"Auriculares \\\"USB\\\"\"\n\
             midi_entrada = \"Seaboard:Seaboard MIDI 1\"\n\n[midi]\ncanal = 2\n"
        );
        assert_eq!(Config::parse(&saved, true, "c").devices, choice);
        assert_eq!(Config::parse(&saved, true, "c").midi.channel, Some(2));
        // Nada elegido y sin sección: igual que estaba.
        assert_eq!(with_devices("[midi]\n", &Choice::default()), "[midi]\n");
        assert_eq!(with_devices("", &Choice::default()), "");
    }

    #[test]
    fn the_knobs_replace_their_list_and_keep_the_rest() {
        let knob = script::learn::Learned::parse("1 21 drums gain 0 1 lin").unwrap();
        let text = "[midi]\nmandos = [\n  \"1 9 x pan -1 1 lin\",\n] # viejos\ncanal = 2\n[editor]\nraton = true\n";
        let out = with_learned(text, std::slice::from_ref(&knob));
        assert_eq!(
            out,
            "[midi]\nmandos = [\n  \"1 21 drums gain 0 1 lin\",\n]\ncanal = 2\n[editor]\nraton = true\n"
        );
        let config = Config::parse(&out, true, "c");
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        assert_eq!(config.learned, std::slice::from_ref(&knob));
        assert_eq!(config.midi.channel, Some(2));
        // Sin sección, al final.
        assert_eq!(
            with_learned("[editor]\nraton = true\n", &[knob]),
            "[editor]\nraton = true\n\n[midi]\nmandos = [\n  \"1 21 drums gain 0 1 lin\",\n]\n"
        );
        // Un mando mal escrito avisa y no cuenta.
        let config = Config::parse("[midi]\nmandos = [\"1 21 drums\"]\n", true, "c");
        assert!(
            config.warnings[0].starts_with("[midi] mandos: «1 21 drums»"),
            "{:?}",
            config.warnings
        );
        assert!(config.learned.is_empty());
    }

    #[test]
    fn with_keys_changes_or_adds_keys_and_keeps_the_rest() {
        let text = "# mío\n[interfaz]\nascii = false # sí\nexplorador = true\n\n[teclas]\nguardar = \"alt-s\"\n";
        let out = with_keys(
            text,
            "interfaz",
            &[
                ("explorador", "false".into()),
                ("ancho_explorador", "30".into()),
            ],
        );
        assert_eq!(
            out,
            "# mío\n[interfaz]\nascii = false # sí\nexplorador = false\nancho_explorador = 30\n\n[teclas]\nguardar = \"alt-s\"\n"
        );
        let out = with_keys(
            "[teclas]\nguardar = \"alt-s\"\n",
            "interfaz",
            &[("explorador", "true".into())],
        );
        assert_eq!(
            out,
            "[teclas]\nguardar = \"alt-s\"\n\n[interfaz]\nexplorador = true\n"
        );
        assert_eq!(
            with_keys("", "interfaz", &[("a", "1".into())]),
            "[interfaz]\na = 1\n"
        );
        let c = Config::parse(&out, false, "c");
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    }

    #[test]
    fn save_devices_writes_the_file() {
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/tmp"))
            .join("config_save_devices");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sampler/config.toml");
        let choice = crate::devices::Choice {
            midi_out: Some("Surge XT:Surge XT MIDI In".into()),
            ..Default::default()
        };
        // Sin archivo (ni carpeta): se crea.
        save_devices(&path, &choice).unwrap();
        let config = Config::load(&path, true);
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        assert_eq!(config.devices, choice);
        assert!(!path.with_extension("toml.tmp").exists());
    }

    #[test]
    fn the_occupancy_section_and_its_colors() {
        let config = Config::parse(
            "[ocupacion]\nvisible = true\n[colores]\nhueco = \"#330000\"\nsugerencia = \"22\"\n",
            true,
            "c",
        );
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        assert!(config.occupancy.visible);
        assert_eq!(config.theme.gap, Color::Rgb(0x33, 0, 0));
        assert_eq!(config.theme.suggestion, Color::Indexed(22));
        assert!(!Config::default().occupancy.visible);
        let config = Config::parse("[ocupacion]\nvisible = 1\ncolor = 2\n", false, "c");
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);
        assert!(!config.occupancy.visible);
    }

    #[test]
    fn the_highlight_section_sets_its_switch_style_colors_and_delay() {
        let config = Config::parse(
            "[resaltado]\nactivo = false\nestilo = \"subrayado\"\n\
             colores = [\"#ff0000\", \"45\"]\nretardo_ms = 40\n",
            true,
            "c",
        );
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        assert!(!config.highlight.enabled);
        assert_eq!(config.highlight.delay_ms, 40.0);
        assert_eq!(config.theme.highlight_mode, theme::HighlightMode::Underline);
        // Dos colores para ocho pistas: se repiten; los apagados, en RGB.
        assert_eq!(config.theme.highlight[0], Color::Rgb(255, 0, 0));
        assert_eq!(config.theme.highlight[1], Color::Indexed(45));
        assert_eq!(config.theme.highlight[6], Color::Rgb(255, 0, 0));
        assert_eq!(config.theme.highlight_dim[0], Color::Rgb(115, 0, 0));
        // Sin truecolor, los apagados también de la paleta de 256.
        let config = Config::parse("[resaltado]\ncolores = \"#ff0000\"\n", false, "c");
        assert_eq!(config.theme.highlight[3], Color::Indexed(196));
        assert!(matches!(config.theme.highlight_dim[3], Color::Indexed(_)));
        // Por defecto: encendido, fondo, sin retardo.
        let config = Config::parse("", false, "c");
        assert_eq!(config.highlight, HighlightConfig::default());
        assert!(config.highlight.enabled);
        assert_eq!(
            config.theme.highlight_mode,
            theme::HighlightMode::Background
        );
        // Lo que no vale se avisa y no cambia nada.
        let config = Config::parse(
            "[resaltado]\nactivo = 1\nestilo = \"recuadro\"\ncolores = [\"rosa chicle\"]\n\
             retardo_ms = 5000\notra = 1\n",
            false,
            "c",
        );
        assert_eq!(config.warnings.len(), 5, "{:?}", config.warnings);
        assert_eq!(config.highlight, HighlightConfig::default());
        assert_eq!(config.theme, Config::parse("", false, "c").theme);
    }

    fn input(key: Key, ctrl: bool, alt: bool) -> Input {
        Input {
            key,
            ctrl,
            alt,
            ..Input::default()
        }
    }

    #[test]
    fn keys_parse_and_describe_themselves() {
        let k = KeyCombo::parse("Ctrl-S").unwrap();
        assert_eq!(k.text(), "Ctrl-S");
        assert!(k.matches(&input(Key::Char('s'), true, false)));
        assert!(k.matches(&input(Key::Char('S'), true, false)));
        assert!(!k.matches(&input(Key::Char('s'), false, false)));
        assert_eq!(KeyCombo::parse("f12").unwrap().key, Key::F(12));
        assert_eq!(KeyCombo::parse("ctrl-alt-k").unwrap().text(), "Ctrl-Alt-K");
        assert!(
            KeyCombo::parse("s")
                .unwrap_err()
                .contains("escribiría texto")
        );
        assert!(KeyCombo::parse("f13").is_err());
        assert!(KeyCombo::parse("ctrl-enter").is_err());
        let keys = Keymap::default();
        assert_eq!(keys.describe(Bound::Action(Action::Load)), "Ctrl-L o F5");
        assert_eq!(keys.describe(Bound::Palette), "F1");
    }

    #[test]
    fn the_config_rebinds_and_warns_about_conflicts() {
        let text = r##"
[teclas]
guardar = "alt-s"
paleta = "ctrl-p"
marcha = ["ctrl-g", "f8"]
cargar = "f1"
explorador = ["alt-b", "alt-s"]
inventada = "alt-x"
salir = "q"

[colores]
acento = "#ff8700"
sonando = 22
tenue = "fucsia"
brillo = "red"
"##;
        let config = Config::parse(text, true, "config.toml");
        let keys = &config.keys;
        let at = |k, c, a| keys.lookup(&input(k, c, a));
        assert_eq!(
            at(Key::Char('s'), false, true),
            Some(Bound::Action(Action::SaveAndLoad))
        );
        assert_eq!(at(Key::Char('s'), true, false), None, "ctrl-s ya no guarda");
        assert_eq!(at(Key::Char('p'), true, false), Some(Bound::Palette));
        assert_eq!(
            at(Key::F(1), false, false),
            Some(Bound::Palette),
            "F1, siempre"
        );
        assert_eq!(
            at(Key::Char('g'), true, false),
            Some(Bound::Action(Action::Transport))
        );
        assert_eq!(
            at(Key::Char('b'), false, true),
            Some(Bound::Action(Action::Browser))
        );
        // salir = "q" no vale: se queda con su tecla por defecto.
        assert_eq!(
            at(Key::Char('q'), true, false),
            Some(Bound::Action(Action::Quit))
        );
        assert_eq!(keys.describe(Bound::Palette), "F1 o Ctrl-P");
        assert_eq!(
            config.warnings,
            [
                "[teclas] cargar: F1 es siempre la paleta de comandos",
                "[teclas] explorador: Alt-S ya es de guardar; no se usa",
                format!(
                    "[teclas] «inventada» no existe (hay: {})",
                    BINDABLE
                        .iter()
                        .map(|(n, _, _)| *n)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
                .as_str(),
                "[teclas] salir: «q»: una letra sin ctrl- ni alt- escribiría texto",
                "[teclas] Ctrl-G era de ir_al_error; ahora es de marcha",
                "[colores] tenue: color no válido",
                format!(
                    "[colores] «brillo» no existe (hay: {})",
                    theme::names().join(", ")
                )
                .as_str(),
            ]
        );
        assert_eq!(config.theme.accent, Color::Rgb(0xff, 0x87, 0x00));
        assert_eq!(config.theme.playing, Color::Indexed(22));
        // Sin truecolor, el más cercano de 256.
        let plain = Config::parse(text, false, "config.toml");
        assert_eq!(plain.theme.accent, Color::Indexed(208));
    }

    #[test]
    fn the_editor_terminal_is_a_command_or_a_list_of_words() {
        let text = "[editor]\nterminal = \"kitty --class sampler-editor -e\"\n";
        let config = Config::parse(text, true, "c.toml");
        assert_eq!(
            config.editor_terminal.unwrap(),
            ["kitty", "--class", "sampler-editor", "-e"]
        );
        let text = "[editor]\nterminal = [\"foot\", \"--app-id\", \"sampler editor\"]\n";
        let config = Config::parse(text, true, "c.toml");
        assert_eq!(
            config.editor_terminal.unwrap(),
            ["foot", "--app-id", "sampler editor"]
        );
        assert!(config.warnings.is_empty());
        let config = Config::parse("[editor]\nterminal = 3\nventana = 1\n", true, "c.toml");
        assert_eq!(config.editor_terminal, None);
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);
        assert!(
            config.warnings[1].contains("(hay: terminal, raton, modo, salir_insert, rueda_lineas")
        );
    }

    #[test]
    fn a_broken_or_missing_file_gives_defaults_and_a_warning() {
        let broken = Config::parse("[teclas\nguardar = ", true, "config.toml");
        assert_eq!(broken.keys, Keymap::default());
        assert_eq!(broken.theme, Theme::default());
        assert!(
            broken.warnings[0].starts_with("config.toml está roto ("),
            "{:?}",
            broken.warnings
        );
        let missing = Config::load(Path::new("/no/existe/config.toml"), true);
        assert_eq!(missing.keys, Keymap::default());
        assert!(missing.warnings[0].starts_with("sin /no/existe/config.toml"));
        let odd = Config::parse("teclas = 3\n[otra]\nx = 1\n", true, "c.toml");
        assert_eq!(odd.warnings.len(), 2, "{:?}", odd.warnings);
    }
}
