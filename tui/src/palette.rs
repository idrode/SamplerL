//! Paleta de comandos (F1): todas las acciones del editor en una lista que
//! se filtra escribiendo. Las acciones nuevas van aquí en vez de gastar
//! atajos de teclado. La tabla de la paleta de `docs/GUIA.md` se genera
//! desde [`ACTIONS`] y los snippets del registro de la API (ver
//! [`guide_markdown`]).

use script::api;

/// Acción de la paleta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Undo,
    Redo,
    ToggleComment,
    DuplicateLines,
    MoveLinesUp,
    /// El número del cursor: sube o baja un paso (o diez, `Coarse`).
    NumberUp,
    NumberDown,
    NumberUpCoarse,
    NumberDownCoarse,
    MoveLinesDown,
    TextStart,
    TextEnd,
    GotoLine,
    Find,
    FindNext,
    FindPrevious,
    Complete,
    SaveAndLoad,
    Load,
    Transport,
    Cue,
    ClearCue,
    GotoError,
    NextProblem,
    PreviousProblem,
    NextTrack,
    PlayMode,
    ReloadExternal,
    Export,
    Commands,
    LabelSlice,
    Mute,
    Solo,
    ClearMuteSolo,
    ResetMeters,
    Metronome,
    DetectBpm,
    SliceNotes,
    SampleKey,
    SidechainView,
    LanesView,
    LaneTouch,
    Freeze,
    Unfreeze,
    MidiLearn,
    MidiKnobs,
    ExportKnobs,
    Preview,
    SliceEarlier,
    SliceLater,
    SliceEdge,
    ClearSliceAdjust,
    NextSlice,
    PreviousSlice,
    SplitSlice,
    JoinSlice,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Resample,
    Browser,
    EditTracker,
    Occupancy,
    PianoRoll,
    EditRoll,
    RollWindow,
    RollBack,
    SpectrumWindow,
    SpectrumBack,
    Panic,
    PanicPause,
    FillGap,
    SuggestFills,
    TapTempo,
    Macros,
    Record,
    SaveBlock,
    InsertBlock,
    UpdateBlock,
    DeleteBlock,
    YankSlot,
    PasteSlot,
    NextSection,
    PreviousSection,
    JumpSection,
    LoopSection,
    FollowTimeline,
    Versions,
    AnalyzeMasking,
    LiveClashes,
    ToggleVariant,
    Highlight,
    EditorWindow,
    EditorBack,
    Devices,
    RefreshDevices,
    DevicesWindow,
    DevicesBack,
    ToggleVim,
    /// Lleva el foco a un panel (Alt-0…9).
    Focus(crate::focus::Panel),
    ToggleExplorer,
    RefreshFiles,
    AddSample,
    ReferenceSample,
    GatherSamples,
    EditorTaller,
    EditorShorter,
    Wider,
    Narrower,
    MaximizeEditor,
    FloatEditor,
    FloatUp,
    FloatDown,
    FloatLeft,
    FloatRight,
    WaveStyle,
    EditorPalette,
    /// Elegir el tema de toda la interfaz (con vista previa).
    ThemePicker,
    SpectrumStyle,
    MasterViz,
    OpenMenu,
    TerminalInfo,
    Quit,
}

/// Una acción con su nombre, descripción y atajo (si tiene).
#[derive(Debug, Clone, Copy)]
pub struct ActionDef {
    pub action: Action,
    pub name: &'static str,
    pub description: &'static str,
    /// Atajo de teclado, o vacío.
    pub keys: &'static str,
}

/// Acciones de la paleta, en el orden en que se muestran.
pub const ACTIONS: &[ActionDef] = &[
    ActionDef {
        action: Action::Undo,
        name: "Deshacer",
        description: "Deshace el último cambio del texto",
        keys: "Ctrl-Z o Ctrl-U",
    },
    ActionDef {
        action: Action::Redo,
        name: "Rehacer",
        description: "Rehace lo último deshecho",
        keys: "Ctrl-R",
    },
    ActionDef {
        action: Action::ToggleComment,
        name: "Comentar o descomentar líneas",
        description: "Pone o quita `-- ` en la línea del cursor o en las seleccionadas",
        keys: "",
    },
    ActionDef {
        action: Action::DuplicateLines,
        name: "Duplicar líneas",
        description: "Copia la línea del cursor (o las seleccionadas) debajo",
        keys: "",
    },
    ActionDef {
        action: Action::MoveLinesUp,
        name: "Subir líneas",
        description: "Mueve la línea del cursor (o las seleccionadas) una arriba",
        keys: "",
    },
    ActionDef {
        action: Action::MoveLinesDown,
        name: "Bajar líneas",
        description: "Mueve la línea del cursor (o las seleccionadas) una abajo",
        keys: "",
    },
    ActionDef {
        action: Action::NumberUp,
        name: "Subir el número del cursor",
        description: "El número del cursor (o el primero a su derecha en la línea) sube un paso, con el rango del parámetro si lo es; las pulsaciones seguidas son un paso de deshacer, Esc lo deja como estaba y al parar se carga. Con el ratón: Ctrl y la rueda sobre el número",
        keys: "Alt-A (vim: Ctrl-A)",
    },
    ActionDef {
        action: Action::NumberDown,
        name: "Bajar el número del cursor",
        description: "Como «Subir el número del cursor», hacia abajo",
        keys: "Alt-X (vim: Ctrl-X)",
    },
    ActionDef {
        action: Action::NumberUpCoarse,
        name: "Subir el número del cursor (diez pasos)",
        description: "Como «Subir el número del cursor», de diez pasos en diez",
        keys: "Alt-Shift-A",
    },
    ActionDef {
        action: Action::NumberDownCoarse,
        name: "Bajar el número del cursor (diez pasos)",
        description: "Como «Bajar el número del cursor», de diez pasos en diez",
        keys: "Alt-Shift-X",
    },
    ActionDef {
        action: Action::TextStart,
        name: "Ir al principio del texto",
        description: "Lleva el cursor a la primera línea del script (con Shift, selecciona hasta allí)",
        keys: "Ctrl-Inicio",
    },
    ActionDef {
        action: Action::TextEnd,
        name: "Ir al final del texto",
        description: "Lleva el cursor al final de la última línea (con Shift, selecciona hasta allí)",
        keys: "Ctrl-Fin",
    },
    ActionDef {
        action: Action::GotoLine,
        name: "Ir a la línea",
        description: "Abre «linea » para escribir el número de línea; Enter lleva el cursor a su principio",
        keys: "Alt-G",
    },
    ActionDef {
        action: Action::Find,
        name: "Buscar",
        description: "Abre «buscar » para escribir el texto (tal cual; sin mayúsculas, no las distingue); Enter va al primero desde el cursor y los resalta todos; «buscar» sin texto quita el resaltado",
        keys: "Ctrl-F",
    },
    ActionDef {
        action: Action::FindNext,
        name: "Buscar el siguiente",
        description: "Va a la siguiente vez que sale lo buscado (al final, vuelve al principio)",
        keys: "F6",
    },
    ActionDef {
        action: Action::FindPrevious,
        name: "Buscar el anterior",
        description: "Va a la vez anterior que sale lo buscado (al principio, vuelve al final)",
        keys: "F7",
    },
    ActionDef {
        action: Action::Complete,
        name: "Autocompletar",
        description: "Abre el autocompletado en el cursor",
        keys: "F4",
    },
    ActionDef {
        action: Action::SaveAndLoad,
        name: "Guardar y cargar",
        description: "Guarda el script y lo carga (entra en el siguiente compás)",
        keys: "Ctrl-S",
    },
    ActionDef {
        action: Action::Load,
        name: "Cargar sin guardar",
        description: "Carga el texto del editor sin guardarlo",
        keys: "Ctrl-L o F5",
    },
    ActionDef {
        action: Action::Transport,
        name: "Marcha / paro",
        description: "Arranca o para el secuenciador (en el cue, si hay uno)",
        keys: "Ctrl-Espacio o Ctrl-T o F8",
    },
    ActionDef {
        action: Action::Cue,
        name: "Fijar el cue",
        description: "El siguiente arranque empieza ahí: el compás que suena (con secciones, su entrada) o, parado, el del cursor del tracker",
        keys: "Shift-Ctrl-Espacio o F9",
    },
    ActionDef {
        action: Action::ClearCue,
        name: "Borrar el cue",
        description: "Vuelve a arrancar desde el principio",
        keys: "",
    },
    ActionDef {
        action: Action::GotoError,
        name: "Ir al error",
        description: "Lleva el cursor a la línea del error de la última carga; sin él, al siguiente diagnóstico del texto (los errores antes)",
        keys: "Ctrl-G",
    },
    ActionDef {
        action: Action::NextProblem,
        name: "Diagnóstico siguiente",
        description: "Lleva el cursor al siguiente error, aviso o pista del linter o de la notación (da la vuelta); en vim, ]d",
        keys: "Alt-J",
    },
    ActionDef {
        action: Action::PreviousProblem,
        name: "Diagnóstico anterior",
        description: "Lleva el cursor al diagnóstico anterior (da la vuelta); en vim, [d",
        keys: "Alt-K",
    },
    ActionDef {
        action: Action::NextTrack,
        name: "Siguiente pista",
        description: "Selecciona la pista siguiente (vista del sample y modo tocar)",
        keys: "Ctrl-O",
    },
    ActionDef {
        action: Action::PlayMode,
        name: "Modo tocar",
        description: "Entra o sale del modo tocar",
        keys: "Esc",
    },
    ActionDef {
        action: Action::ReloadExternal,
        name: "Recargar del disco",
        description: "Recarga el archivo si cambió fuera del editor",
        keys: "F3",
    },
    ActionDef {
        action: Action::Export,
        name: "Exportar la mezcla",
        description: "Renderiza la canción entera a `<script>-mezcla.wav`",
        keys: "",
    },
    ActionDef {
        action: Action::Commands,
        name: "Línea de órdenes",
        description: "Abre la línea de órdenes (exportar, guardar, abrir, muestras)",
        keys: "F2",
    },
    ActionDef {
        action: Action::Mute,
        name: "Mute de la pista",
        description: "Silencia la pista seleccionada, o la vuelve a dejar sonar (en vivo, sin esperar al compás)",
        keys: "m (modo tocar)",
    },
    ActionDef {
        action: Action::Solo,
        name: "Solo de la pista",
        description: "Pone la pista seleccionada en solo, o se lo quita (en vivo)",
        keys: "s (modo tocar)",
    },
    ActionDef {
        action: Action::ClearMuteSolo,
        name: "Quitar mute y solo",
        description: "Quita todos los mute y solo en vivo (los del script siguen)",
        keys: "",
    },
    ActionDef {
        action: Action::DetectBpm,
        name: "Detectar el BPM del sample",
        description: "Propone el tempo y los compases del sample de la pista; Enter pone bpm() en el script",
        keys: "",
    },
    ActionDef {
        action: Action::SliceNotes,
        name: "Notas de los cortes",
        description: "Lista la nota de cada corte de la pista en cifrado americano (C#4), con sus cents si está desafinada",
        keys: "",
    },
    ActionDef {
        action: Action::SampleKey,
        name: "Tonalidad del sample",
        description: "Analiza la tonalidad del sample de la pista (las tres más probables, la raíz y la confianza): r la pone de raíz del instrumento, i inserta un instrumento con ella, k propone key() para la canción",
        keys: "Ctrl-K en el explorador",
    },
    ActionDef {
        action: Action::SidechainView,
        name: "Vista del sidechain",
        description: "Enseña o quita, por cada EQ dinámico y compresor, quién lo dispara, cuánto reduce ahora y sus curvas (disparo y reducción) en tiempo real",
        keys: "",
    },
    ActionDef {
        action: Action::LanesView,
        name: "Lanes de automatización",
        description: "Enseña o quita las lanes de la pista seleccionada (pista:auto): su curva, sus puntos y el cursor de lo que suena, en tiempo real",
        keys: "",
    },
    ActionDef {
        action: Action::LaneTouch,
        name: "Grabar lanes (touch)",
        description: "Arma o desarma la grabación de lanes: con el transporte en marcha, mover un mando MIDI asignado a un parámetro con lane (o arrastrar en vertical sobre su curva en el panel) graba sus valores; al soltar (o con el mando 0,6 s quieto), la toma simplificada sustituye a los puntos de ese tramo en el código",
        keys: "",
    },
    ActionDef {
        action: Action::Metronome,
        name: "Metrónomo",
        description: "Enciende o apaga el clic en cada pulso (no entra en lo exportado salvo que se pida)",
        keys: "",
    },
    ActionDef {
        action: Action::ResetMeters,
        name: "Reiniciar medidores",
        description: "Pone a cero los medidores y quita los avisos de limitador y saturación",
        keys: "",
    },
    ActionDef {
        action: Action::LabelSlice,
        name: "Etiquetar el corte seleccionado",
        description: "Abre «etiquetar N » para escribir la etiqueta (kick, snare...); se guarda en el proyecto",
        keys: "",
    },
    ActionDef {
        action: Action::Preview,
        name: "Preescuchar el corte seleccionado",
        description: "Lo toca en una voz aparte, sin pasar por la pista ni tocar el script",
        keys: "espacio (modo tocar)",
    },
    ActionDef {
        action: Action::SliceEarlier,
        name: "Adelantar el corte 5 ms",
        description: "Mueve 5 ms antes el inicio del corte seleccionado (o lo que elija «Cambiar qué mueven las teclas del corte»), sin tocar a los demás; se escribe en el código: slice({ {inicio, fin}, ... })",
        keys: ", (modo tocar; < 1 ms)",
    },
    ActionDef {
        action: Action::SliceLater,
        name: "Retrasar el corte 5 ms",
        description: "Mueve 5 ms después el inicio del corte seleccionado (o lo que elija «Cambiar qué mueven las teclas del corte»)",
        keys: ". (modo tocar; > 1 ms)",
    },
    ActionDef {
        action: Action::SliceEdge,
        name: "Cambiar qué mueven las teclas del corte",
        description: "Lo que mueven , . < > del corte seleccionado: el inicio, el final, el corte entero o la marca compartida (con ella se mueven también los vecinos que empiezan o acaban ahí, como Alt o Ctrl con el ratón)",
        keys: "b (modo tocar)",
    },
    ActionDef {
        action: Action::ClearSliceAdjust,
        name: "Quitar el ajuste del corte",
        description: "El corte seleccionado vuelve a empezar donde lo pone el detector (solo los ajustes de un proyecto antiguo; los cortes escritos en el código se cambian en el código)",
        keys: "",
    },
    ActionDef {
        action: Action::NextSlice,
        name: "Corte siguiente",
        description: "Selecciona el corte siguiente de la pista (sin tocarlo)",
        keys: "",
    },
    ActionDef {
        action: Action::PreviousSlice,
        name: "Corte anterior",
        description: "Selecciona el corte anterior de la pista (sin tocarlo)",
        keys: "",
    },
    ActionDef {
        action: Action::SplitSlice,
        name: "Partir el corte seleccionado",
        description: "Añade un corte en su mitad (se escribe en el código; los cortes siguientes se corren uno); con el ratón, clic derecho en la onda lo pone ahí",
        keys: "n (modo tocar)",
    },
    ActionDef {
        action: Action::JoinSlice,
        name: "Unir el corte seleccionado con el anterior",
        description: "Lo quita y el anterior se alarga hasta donde acababa este (se escribe en el código); con el ratón, clic derecho en su marca",
        keys: "Supr (modo tocar)",
    },
    ActionDef {
        action: Action::ZoomIn,
        name: "Acercar la vista del sample",
        description: "Ve la mitad del sample alrededor del corte seleccionado, para ajustar los cortes con más detalle (también la rueda del ratón sobre la onda)",
        keys: "+ (modo tocar; Shift-←→ desplaza)",
    },
    ActionDef {
        action: Action::ZoomOut,
        name: "Alejar la vista del sample",
        description: "Ve el doble del sample (hasta verlo entero)",
        keys: "- (modo tocar)",
    },
    ActionDef {
        action: Action::ZoomReset,
        name: "Ver el sample entero",
        description: "Quita el zoom de la vista del sample",
        keys: "",
    },
    ActionDef {
        action: Action::Record,
        name: "Grabar lo tocado",
        description: "Abre «grabar 1»: graba N compases de lo que tocas (pads o MIDI) en la pista seleccionada, desde el compás siguiente, y lo escribe como steps(\"...\") en el cursor; otra vez, para antes",
        keys: "",
    },
    ActionDef {
        action: Action::TapTempo,
        name: "Tap tempo",
        description: "Golpea el pulso con espacio (media de los últimos 8 golpes); Enter pone bpm(N) en el script",
        keys: "espacio (al golpear)",
    },
    ActionDef {
        action: Action::Macros,
        name: "Macros",
        description: "Mueve en vivo las macros del script (`macro()`): ↑↓ elegir, ←→ y -+ mover, 0-9, Esc",
        keys: "",
    },
    ActionDef {
        action: Action::MidiLearn,
        name: "MIDI learn",
        description: "Elige un parámetro que se mueve (efecto, volumen, pan, envío, sintetizador o bus) y mueve un mando: queda asignado, con su rango y su curva, y se guarda en el proyecto",
        keys: "",
    },
    ActionDef {
        action: Action::MidiKnobs,
        name: "Mandos MIDI",
        description: "Lista de los mandos asignados (parámetro, CC, canal, rango y curva): Supr borra, c cambia la curva, l asigna otro mando, Enter cambia el rango",
        keys: "",
    },
    ActionDef {
        action: Action::ExportKnobs,
        name: "Exportar los mandos MIDI a la configuración",
        description: "Escribe los mandos en [midi] mandos de config.toml: los usa un proyecto que no tiene los suyos",
        keys: "",
    },
    ActionDef {
        action: Action::EditTracker,
        name: "Editar los efectos de un paso en el tracker",
        description: "Cursor en el tracker: ↑↓ paso, ←→ pista, Enter escribe los efectos del paso (lp=800,q=4 crush=6) en su token del código y carga, Supr los quita, Esc sale; un paso de deshacer",
        keys: "",
    },
    ActionDef {
        action: Action::Panic,
        name: "Pánico: silenciar todo lo que suena",
        description: "Corta al instante todas las voces (cortes, pads, notas, sintetizadores, granos, preescucha y las colas de los efectos de corte) sin parar el secuenciador: lo siguiente entra como siempre. Funciona con cualquier cosa abierta",
        keys: "",
    },
    ActionDef {
        action: Action::PanicPause,
        name: "Pánico en pausa (otra vez: reanudar)",
        description: "Como el pánico, y además no deja sonar nada nuevo (pasos, pads, notas, preescucha) hasta reanudar; el secuenciador y el compás siguen contando y el metrónomo suena",
        keys: "",
    },
    ActionDef {
        action: Action::Occupancy,
        name: "Vista de ocupación",
        description: "Enseña u oculta la rejilla de qué pista suena en cada paso (una fila por pista, Σ cuántas suenan y los pasos vacíos resaltados), de lo que toca el secuenciador; con el editor en su ventana, en la principal",
        keys: "",
    },
    ActionDef {
        action: Action::PianoRoll,
        name: "Piano roll",
        description: "Enseña u oculta el piano roll de la pista seleccionada: notas (o cortes) en vertical y pasos en horizontal, con su duración, volumen, acordes, la escala de key() y las variaciones de every/chance; de lo que toca el secuenciador",
        keys: "",
    },
    ActionDef {
        action: Action::EditRoll,
        name: "Editar en el piano roll",
        description: "Cursor en el piano roll: flechas, Enter pone una nota, Supr la quita, +/- semitono, </> octava, ]/[ duración, ,/. mover, V/v volumen, d duplica, s o Shift-←→ selecciona, Espacio la oye, g rejilla, z/Z zoom, Esc sale; cada cambio se escribe en su token del código (un paso de deshacer) y carga",
        keys: "",
    },
    ActionDef {
        action: Action::RollWindow,
        name: "Abrir el piano roll en su ventana",
        description: "Lo saca a una terminal nueva ([roll] terminal o, si no, [editor] terminal), unida a esta por un socket privado; edita el mismo texto que el editor",
        keys: "",
    },
    ActionDef {
        action: Action::RollBack,
        name: "Volver a meter el piano roll en la principal",
        description: "Cierra su ventana y lo enseña aquí",
        keys: "",
    },
    ActionDef {
        action: Action::SpectrumWindow,
        name: "Espectro",
        description: "Abre el espectro estéreo del master en una terminal nueva ([editor] terminal), unida a esta por un socket privado: la frecuencia en vertical y la posición estéreo de cada banda en horizontal (m cambia al modo espejo); cerrada no cuesta nada",
        keys: "",
    },
    ActionDef {
        action: Action::SpectrumBack,
        name: "Cerrar la ventana del espectro",
        description: "Cierra la ventana del espectro estéreo; el motor deja de copiar el master en estéreo y no se calcula nada",
        keys: "",
    },
    ActionDef {
        action: Action::FillGap,
        name: "Rellenar un hueco desde la vista de ocupación",
        description: "Cursor en la vista de ocupación: ←→ paso, ↑↓ pista, Tab el hueco siguiente, Enter pone en ese silencio un golpe de la pista (el anterior, cambiable) escrito en su token del código y carga, Esc sale; un paso de deshacer",
        keys: "",
    },
    ActionDef {
        action: Action::SuggestFills,
        name: "Sugerir rellenos de huecos",
        description: "Hasta 4 huecos de la página que se ve en la vista de ocupación y qué golpe de qué pista los rellenaría (que alterne con las de al lado, sin choque de frecuencia con ellas si hay análisis, y con sitio); solo texto, no escribe nada",
        keys: "",
    },
    ActionDef {
        action: Action::Freeze,
        name: "Congelar la pista seleccionada",
        description: "Renderiza la pista tras sus efectos a congelado/<pista>.wav y la cambia por ese WAV (frozen() al final del script): ahorra CPU; el resto del texto no se toca y Ctrl-Z la devuelve",
        keys: "",
    },
    ActionDef {
        action: Action::Unfreeze,
        name: "Descongelar la pista seleccionada",
        description: "Quita su frozen() del script: vuelve a sonar desde el script, como antes de congelarla (el WAV se queda)",
        keys: "",
    },
    ActionDef {
        action: Action::Browser,
        name: "Explorador de samples",
        description: "Los WAV de la carpeta de muestras: filtra, ↑↓ preescucha (sin tocar las pistas), Enter inserta sample(\"...\")",
        keys: "",
    },
    ActionDef {
        action: Action::Resample,
        name: "Remuestrear la pista seleccionada",
        description: "Abre «remuestrear pista »: graba su salida (render offline) como un WAV nuevo en la carpeta de samples",
        keys: "",
    },
    ActionDef {
        action: Action::SaveBlock,
        name: "Guardar la selección como bloque",
        description: "Abre «bloque » para escribir nombre, etiquetas y `-- descripción`; va a la biblioteca global",
        keys: "",
    },
    ActionDef {
        action: Action::InsertBlock,
        name: "Insertar un bloque",
        description: "Lista filtrable (nombre, etiquetas, descripción) con vista previa; Tab salta entre sus campos `${...}`",
        keys: "",
    },
    ActionDef {
        action: Action::UpdateBlock,
        name: "Actualizar un bloque con la selección",
        description: "Elige un bloque y sustituye su texto por la selección (conserva nombre, descripción y etiquetas); Enter dos veces",
        keys: "",
    },
    ActionDef {
        action: Action::DeleteBlock,
        name: "Borrar un bloque",
        description: "Elige un bloque y borra su archivo; Enter dos veces",
        keys: "",
    },
    ActionDef {
        action: Action::YankSlot,
        name: "Guardar en una ranura (1-9)",
        description: "Guarda la selección (o la línea del cursor) en la ranura del número que se pulse, como los registros de vim",
        keys: "",
    },
    ActionDef {
        action: Action::PasteSlot,
        name: "Pegar una ranura (1-9)",
        description: "Pega la ranura del número que se pulse; las líneas enteras van encima de la del cursor",
        keys: "",
    },
    ActionDef {
        action: Action::NextSection,
        name: "Saltar a la sección siguiente",
        description: "Con arrange(): la entrada siguiente de la línea de tiempo empieza en el compás siguiente",
        keys: "] (modo tocar)",
    },
    ActionDef {
        action: Action::PreviousSection,
        name: "Saltar a la sección anterior",
        description: "Con arrange(): la entrada anterior de la línea de tiempo empieza en el compás siguiente",
        keys: "[ (modo tocar)",
    },
    ActionDef {
        action: Action::JumpSection,
        name: "Saltar a una sección",
        description: "Abre «seccion » para escribir su nombre: su primera entrada en la línea de tiempo empieza en el compás siguiente",
        keys: "",
    },
    ActionDef {
        action: Action::LoopSection,
        name: "Repetir la sección",
        description: "La sección que suena se repite en vez de pasar a la siguiente; otra vez, vuelve a la línea de tiempo",
        keys: "l (modo tocar)",
    },
    ActionDef {
        action: Action::FollowTimeline,
        name: "Volver a la línea de tiempo",
        description: "Deja de repetir la sección: al acabar, sigue la siguiente",
        keys: "",
    },
    ActionDef {
        action: Action::Highlight,
        name: "Resaltado en vivo",
        description: "Enciende o apaga el resaltado en el código de los pasos que suenan (al arrancar, el de [resaltado] activo)",
        keys: "",
    },
    ActionDef {
        action: Action::ToggleVariant,
        name: "Alternar variante A/B",
        description: "Con variant(): pasa a la otra variante; entra entera al empezar el compás siguiente (con secciones, por la misma sección y compás)",
        keys: "v (modo tocar)",
    },
    ActionDef {
        action: Action::Versions,
        name: "Versiones",
        description: "El historial del script (una versión por carga buena): lista con fecha y vista previa; Enter la restaura en el editor sin guardar (Ctrl-Z lo deshace)",
        keys: "",
    },
    ActionDef {
        action: Action::AnalyzeMasking,
        name: "Choques de frecuencia",
        description: "Renderiza offline cada pista en solo (un ciclo entero de la canción) y muestra en qué bandas se pisan: tabla pareja × banda con su puntuación (0 a 1), un resumen y el EQ sugerido para la que cede; Enter lo propone y Enter otra vez lo inserta en el script sin guardar; no toca lo que suena",
        keys: "",
    },
    ActionDef {
        action: Action::LiveClashes,
        name: "Solapes de frecuencia en vivo",
        description: "Enseña o quita, en la pestaña «choques», la matriz pista × banda (30 tercios de octava) de lo que suena en los últimos segundos, con los choques resaltados y la lista por gravedad (↑↓ o un clic eligen uno); solo cuesta mientras se ve",
        keys: "",
    },
    ActionDef {
        action: Action::EditorWindow,
        name: "Abrir el editor en su ventana",
        description: "Saca el editor a una terminal nueva ([editor] terminal en config.toml) con su texto, cursor e historial de deshacer; con el editor ya fuera, lo vuelve a abrir si no está conectado",
        keys: "",
    },
    ActionDef {
        action: Action::EditorBack,
        name: "Volver a meter el editor en la principal",
        description: "Con el editor en su ventana: lo cierra y vuelve a la principal con su texto, cursor e historial de deshacer (sin guardar)",
        keys: "",
    },
    ActionDef {
        action: Action::Devices,
        name: "Dispositivos",
        description: "Panel de dispositivos: audio de salida, MIDI de entrada y de salida con el que está en uso marcado; ↑↓ elegir, ←→/Tab lista, Enter usar (se guarda en [dispositivos] de config.toml), r refrescar, Esc",
        keys: "",
    },
    ActionDef {
        action: Action::RefreshDevices,
        name: "Refrescar los dispositivos",
        description: "Vuelve a leer las listas de dispositivos (no se sondean solas); si el puerto MIDI en uso ya no está, vuelve al virtual",
        keys: "",
    },
    ActionDef {
        action: Action::DevicesWindow,
        name: "Abrir el panel de dispositivos en su ventana",
        description: "El panel de dispositivos en una terminal nueva ([dispositivos] terminal, o [editor] terminal, en config.toml); si no se puede lanzar, se abre aquí",
        keys: "",
    },
    ActionDef {
        action: Action::DevicesBack,
        name: "Volver a meter el panel de dispositivos en la principal",
        description: "Con el panel de dispositivos en su ventana: la cierra y lo abre aquí",
        keys: "",
    },
    ActionDef {
        action: Action::ToggleVim,
        name: "Modo vim",
        description: "Enciende o apaga el modo vim del editor en esta sesión (el de siempre, `[editor] modo`)",
        keys: "",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Code),
        name: "Foco: código",
        description: "Lleva el foco a el editor de código (el modo editar); Esc vuelve",
        keys: "Alt-1",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Wave),
        name: "Foco: sample",
        description: "Lleva el foco a la forma de onda del sample (el modo tocar); Esc vuelve",
        keys: "Alt-2",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Tracker),
        name: "Foco: tracker",
        description: "Lleva el foco a el tracker (o el piano roll, si está abierto) con su cursor; Esc vuelve",
        keys: "Alt-3",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Mixer),
        name: "Foco: mezcla",
        description: "Lleva el foco a el mezclador: ←→ pista, m mute, s solo; Esc vuelve",
        keys: "Alt-4",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Fx),
        name: "Foco: efectos",
        description: "Lleva el foco a los efectos por pista: ←→ pista; Esc vuelve",
        keys: "Alt-5",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Lanes),
        name: "Foco: lanes",
        description: "Lleva el foco a las lanes de la pista con el primer punto elegido; Esc vuelve",
        keys: "Alt-6",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Scope),
        name: "Foco: scope",
        description: "Lleva el foco a el scope del master; Esc vuelve",
        keys: "Alt-7",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Spectrum),
        name: "Foco: espectro",
        description: "Lleva el foco a el espectro del master; Esc vuelve",
        keys: "Alt-8",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Occupancy),
        name: "Foco: ocupación",
        description: "Lleva el foco a la vista de ocupación con su cursor; Esc vuelve",
        keys: "Alt-9",
    },
    ActionDef {
        action: Action::Focus(crate::focus::Panel::Files),
        name: "Foco: archivos",
        description: "Lleva el foco a el explorador de archivos (si no se veía, aparece); Esc vuelve",
        keys: "Alt-0",
    },
    ActionDef {
        action: Action::ToggleExplorer,
        name: "Explorador de archivos",
        description: "Muestra o esconde el árbol de la carpeta del proyecto a la izquierda; en una terminal estrecha, lo abre encima",
        keys: "Alt-E",
    },
    ActionDef {
        action: Action::AddSample,
        name: "Añadir sample al proyecto",
        description: "Copia el sample (o la carpeta, o lo marcado con m) elegido en el explorador a samples/ junto al script, sin tocar el original; con un solo sample escribe su sample(\"...\") en el cursor. Con el foco en el explorador, a; también arrastrándolo al editor",
        keys: "",
    },
    ActionDef {
        action: Action::ReferenceSample,
        name: "Referenciar sample sin copiar",
        description: "Escribe sample(\"...\") del sample elegido en el explorador con la ruta que lo encuentra, sin copiarlo (si está fuera del proyecto, el proyecto deja de poder moverse entero). Con el foco en el explorador, A",
        keys: "",
    },
    ActionDef {
        action: Action::GatherSamples,
        name: "Recoger los samples en el proyecto",
        description: "Copia a samples/ los samples que usa el script desde fuera del proyecto y cambia su ruta en el código, en un paso de deshacer (para proyectos de antes)",
        keys: "",
    },
    ActionDef {
        action: Action::RefreshFiles,
        name: "Refrescar el explorador",
        description: "Vuelve a leer las carpetas abiertas del explorador de archivos (las cerradas se leen al abrirlas); con el foco en él, R",
        keys: "",
    },
    ActionDef {
        action: Action::EditorTaller,
        name: "Editor más alto",
        description: "Una fila más para el editor de abajo (o el flotante); el sonido se aprieta. También arrastrando su borde de arriba",
        keys: "Ctrl-Alt-↑",
    },
    ActionDef {
        action: Action::EditorShorter,
        name: "Editor más bajo",
        description: "Una fila menos para el editor de abajo (o el flotante)",
        keys: "Ctrl-Alt-↓",
    },
    ActionDef {
        action: Action::Wider,
        name: "Más ancho",
        description: "El editor flotante, si flota; si no, el explorador de archivos: dos columnas más",
        keys: "Ctrl-Alt-→",
    },
    ActionDef {
        action: Action::Narrower,
        name: "Menos ancho",
        description: "El editor flotante, si flota; si no, el explorador de archivos: dos columnas menos",
        keys: "Ctrl-Alt-←",
    },
    ActionDef {
        action: Action::MaximizeEditor,
        name: "Maximizar el editor",
        description: "El editor ocupa todo el centro (los paneles del sonido no se ven; el audio sigue); otra vez lo devuelve a su sitio",
        keys: "Alt-Z",
    },
    ActionDef {
        action: Action::FloatEditor,
        name: "Editor flotante",
        description: "El editor flota encima de los paneles (que se siguen viendo detrás); se mueve arrastrando su título y cambia de tamaño por sus bordes de abajo y de la derecha; otra vez lo devuelve abajo. No es la ventana aparte (`--split`)",
        keys: "Alt-W",
    },
    ActionDef {
        action: Action::FloatUp,
        name: "Mover el flotante arriba",
        description: "Una fila arriba",
        keys: "Alt-Shift-↑",
    },
    ActionDef {
        action: Action::FloatDown,
        name: "Mover el flotante abajo",
        description: "Una fila abajo",
        keys: "Alt-Shift-↓",
    },
    ActionDef {
        action: Action::FloatLeft,
        name: "Mover el flotante a la izquierda",
        description: "Dos columnas a la izquierda",
        keys: "Alt-Shift-←",
    },
    ActionDef {
        action: Action::FloatRight,
        name: "Mover el flotante a la derecha",
        description: "Dos columnas a la derecha",
        keys: "Alt-Shift-→",
    },
    ActionDef {
        action: Action::WaveStyle,
        name: "Onda: puntos o barras",
        description: "Dibuja la onda de los samples con puntos Braille o con barras de bloques en esta sesión (la de siempre, `[interfaz] onda`)",
        keys: "",
    },
    ActionDef {
        action: Action::ThemePicker,
        name: "Tema",
        description: "Elige el tema de toda la interfaz en una lista: se ve al moverse, Enter lo deja y lo guarda en `[tema] nombre` de config.toml, Esc vuelve al de antes",
        keys: "",
    },
    ActionDef {
        action: Action::EditorPalette,
        name: "Paleta del editor: la siguiente",
        description: "Los colores de sintaxis del editor con la paleta siguiente (la del tema, oscura, clara, contraste, catppuccin-latte, catppuccin-frappe, darkvoid) en esta sesión, sin reiniciar (la de siempre, `[editor] paleta`)",
        keys: "",
    },
    ActionDef {
        action: Action::SpectrumStyle,
        name: "Espectro: otro dibujo",
        description: "El espectro del master en relleno, en línea, en barras o como espectrograma, por turno, en esta sesión (el de siempre, `[interfaz] espectro`)",
        keys: "",
    },
    ActionDef {
        action: Action::MasterViz,
        name: "Scope y espectro del master",
        description: "Enseña o quita el scope y el espectro del master como pestañas; apagados no cuestan nada (ni el motor copia, ni se calcula la FFT)",
        keys: "Alt-M",
    },
    ActionDef {
        action: Action::OpenMenu,
        name: "Menús",
        description: "Abre la barra de menús: ←→ menú, ↑↓ entrada, Enter ejecuta, la letra subrayada abre su menú",
        keys: "F10",
    },
    ActionDef {
        action: Action::TerminalInfo,
        name: "Qué sabe hacer esta terminal",
        description: "Dice si hay truecolor, Unicode, teclas al soltar y ratón, y dónde está la configuración",
        keys: "",
    },
    ActionDef {
        action: Action::Quit,
        name: "Salir",
        description: "Sale (pide confirmación si hay cambios sin guardar)",
        keys: "Ctrl-Q",
    },
];

/// Lo que ejecuta una entrada de la paleta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Action(Action),
    /// Insertar un snippet del registro de la API.
    Snippet(&'static str),
}

/// Entrada de la paleta.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub item: Item,
    pub name: String,
    pub description: String,
    pub keys: String,
}

/// Todas las entradas; la última usada (si la hay) va primero.
#[cfg(test)]
pub fn entries(last: Option<Item>) -> Vec<Entry> {
    entries_with(last, &crate::config::Keymap::default())
}

/// Como [`entries`], con los atajos de un mapa de teclas (el de la
/// configuración) para las acciones que tienen.
pub fn entries_with(last: Option<Item>, keys: &crate::config::Keymap) -> Vec<Entry> {
    let mut all: Vec<Entry> = ACTIONS
        .iter()
        .map(|a| {
            let bound = crate::config::Bound::Action(a.action);
            let configurable = crate::config::BINDABLE.iter().any(|(_, b, _)| *b == bound);
            Entry {
                item: Item::Action(a.action),
                name: a.name.into(),
                description: a.description.into(),
                keys: if configurable {
                    keys.describe(bound)
                } else {
                    a.keys.into()
                },
            }
        })
        .collect();
    all.extend(api::SNIPPETS.iter().map(|s| Entry {
        item: Item::Snippet(s.name),
        name: format!("Snippet: {}", s.name),
        description: s.summary.into(),
        keys: String::new(),
    }));
    if let Some(i) = all.iter().position(|e| Some(e.item) == last) {
        let entry = all.remove(i);
        all.insert(0, entry);
    }
    all
}

/// Minúsculas y sin tildes, para comparar.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// Entradas cuyo nombre contiene cada palabra de la búsqueda (sin
/// distinguir mayúsculas ni tildes), en su orden.
pub fn filter(entries: &[Entry], query: &str) -> Vec<Entry> {
    let words: Vec<String> = query.split_whitespace().map(fold).collect();
    entries
        .iter()
        .filter(|e| {
            let name = fold(&e.name);
            words.iter().all(|w| name.contains(w.as_str()))
        })
        .cloned()
        .collect()
}

/// Marcas de la tabla de la paleta en la guía.
#[cfg(test)]
const GUIDE_BEGIN: &str = "<!-- paleta:inicio (generado desde tui/src/palette.rs) -->";
#[cfg(test)]
const GUIDE_END: &str = "<!-- paleta:fin -->";

/// Tabla de la paleta para `docs/GUIA.md` (la comprueba un test).
#[cfg(test)]
fn guide_markdown() -> String {
    let mut out = String::from("| Acción | Qué hace | Atajo |\n| --- | --- | --- |\n");
    for a in ACTIONS {
        let keys = if a.keys.is_empty() { "—" } else { a.keys };
        out.push_str(&format!("| {} | {} | {keys} |\n", a.name, a.description));
    }
    let names: Vec<String> = api::SNIPPETS
        .iter()
        .map(|s| format!("`{}`", s.name))
        .collect();
    out.push_str(&format!(
        "| Snippet: {} | Inserta el snippet en el cursor (ver «Snippets» en la sección 4) | — |\n",
        names.join(", ")
    ));
    out
}

/// Sustituye la tabla generada de la guía. `None` si faltan las marcas.
#[cfg(test)]
fn update_guide(guide: &str) -> Option<String> {
    let begin = guide.find(GUIDE_BEGIN)? + GUIDE_BEGIN.len();
    let end = guide[begin..].find(GUIDE_END)? + begin;
    Some(format!(
        "{}\n\n{}\n{}",
        &guide[..begin],
        guide_markdown(),
        &guide[end..]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(entries: &[Entry]) -> Vec<String> {
        entries.iter().map(|e| e.name.clone()).collect()
    }

    #[test]
    fn filters_by_every_word_without_accents() {
        let all = entries(None);
        assert_eq!(
            names(&filter(&all, "lineas")),
            [
                "Comentar o descomentar líneas",
                "Duplicar líneas",
                "Subir líneas",
                "Bajar líneas"
            ]
        );
        assert_eq!(names(&filter(&all, "BAJ lin")), ["Bajar líneas"]);
        assert_eq!(filter(&all, "").len(), ACTIONS.len() + api::SNIPPETS.len());
        assert_eq!(names(&filter(&all, "snip gho")), ["Snippet: ghost"]);
        assert!(filter(&all, "xyzzy de nada").is_empty());
    }

    #[test]
    fn the_last_action_goes_first() {
        let all = entries(Some(Item::Action(Action::MoveLinesDown)));
        assert_eq!(all[0].name, "Bajar líneas");
        let all = entries(Some(Item::Snippet("fill")));
        assert_eq!(all[0].name, "Snippet: fill");
    }

    #[test]
    fn the_guide_lists_the_palette() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/GUIA.md");
        let guide = std::fs::read_to_string(path).unwrap();
        let updated = update_guide(&guide).expect("faltan las marcas paleta:inicio/paleta:fin");
        if std::env::var_os("ACTUALIZAR_GUIA").is_some() {
            std::fs::write(path, &updated).unwrap();
            return;
        }
        assert!(
            updated == guide,
            "docs/GUIA.md no coincide con tui/src/palette.rs: \
             ACTUALIZAR_GUIA=1 cargo test -p tui the_guide_lists_the_palette"
        );
    }

    /// Cada `F1 «acción»` del tutorial (`docs/PRIMERA-CANCION.md`) es una
    /// acción de la paleta, escrita tal cual.
    #[test]
    fn the_tutorial_names_real_actions() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/PRIMERA-CANCION.md");
        let tutorial = std::fs::read_to_string(path).unwrap();
        // Con los saltos de línea como espacios: una cita puede partirse.
        let tutorial = tutorial.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut cited = 0;
        for (i, _) in tutorial.match_indices("F1 «") {
            let rest = &tutorial[i + "F1 «".len()..];
            let name = &rest[..rest.find('»').unwrap()];
            assert!(
                ACTIONS.iter().any(|a| a.name == name),
                "el tutorial cita F1 «{name}», que no está en la paleta"
            );
            cited += 1;
        }
        assert!(cited >= 14, "solo {cited} acciones citadas");
    }
}
