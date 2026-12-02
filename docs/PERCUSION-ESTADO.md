# Percusión sintética: inventario y decisiones

Continuación de los synths (no es una fase): caja (`snare`), charles (`hat`),
palmas (`clap`) y tom (`tom`), y rampas a lo largo de un redoble por paso. El
detalle de lo hecho va en «Percusión sintética» de [ESTADO.md](ESTADO.md); aquí,
lo que había antes de empezar y por qué se hizo así.

## Lo que ya existía

Buscado `kick`, `snare`, `hat`, `hihat`, `clap`, `tom`, `perc`, `drum`,
`choke`, `ratchet`, `rep`, `stutter` en `script/src/api.rs`, `engine/src`, los
presets, la guía y `git log`.

- **Bombo (`kick{...}`)**: hecho antes (commits «Bombo: …»). Voz propia dentro
  del núcleo `engine::synth` (`Patch::kick`, `Voice::render_kick`,
  `Synth::kick_note_on`): seno con la fase acumulada, barrido exponencial,
  envolvente `Rates::one_shot` (ataque y caída de 60 dB), click de ruido por un
  paso banda, `soft()` con `quality = 2` al doble y diezmado con el `Halfband`,
  paso alto fijo de 20 Hz contra la continua, paso bajo, choke en otra ranura,
  golpes iguales con la misma onda (ruido resembrado con `Patch::seed`).
  Parámetros por paso con `KickNote` (`x{decay=120,sweep=400}`, `{lp=800}`).
  Cuatro sonidos (`techno`, `sub`, `break`, `dist`). **No se rehace**.
- **Núcleo reutilizable** (`engine/src/synth/`): `env::Env` y `Rates::one_shot`
  (envolventes exponenciales), `osc::Noise` (xorshift con semilla, sin reservas),
  `osc::shape` (cuadrada con PolyBLEP, seno), `osc::Halfband` (diezmado del
  sobremuestreo), `filter::Svf` (paso bajo, alto y banda TPT), `filter::OnePoleHp`,
  `filter::soft` (tanh de Padé, igual en todas las arquitecturas), `warp`,
  `constant_power`, el accent (`Accent`), la velocidad, `glide`, la modulación por
  golpe (`modu`) y la expresión por nota. Los parámetros continuos están en una
  tabla plana del núcleo (`PARAMS`, con curvas, mandos MIDI, lanes y macros).
- **Redisparo por paso (`r4`)**: existe desde el paso 4 (`Step::retrig`, de 1 a
  16; `Retrig` en `engine/src/engine.rs`). El paso se divide en N partes iguales
  y el frame de cada una es `inicio + round(k · largo / N)` con aritmética entera
  (`Retrig::next_frame`): **posición exacta en muestras, sin deriva**, también
  con retraso (swing) y con tresillos (`r3`, `r6`). Vale para cortes,
  instrumentos y synths (`play_hit` → `play_synth`), y en el bombo cada parte
  corta la anterior con el choke. Faltaba que los golpes del redoble cambien
  (rampas).
- **Choke entre pistas**: `pista:choke(n)` (grupos 1 a 16, `Pattern::choke`,
  `Engine::choke`): un golpe calla las demás pistas del grupo, también los
  sintetizadores (`Synth::kill`, fundido de 1,5 ms). Sirve tal cual para que el
  charles cerrado de una pista corte el abierto de otra.
- **Bitcrusher**: efecto de pista (`:fx("crush", …)`) y de corte; no se escribe
  otro dentro de la voz (ver «crush» abajo).

## Decisiones

- **Dónde vive**: como el bombo, dentro del núcleo (`Patch::drum: Option<Drum>`),
  para heredar sin código nuevo las curvas, lanes, macros, mandos MIDI, el accent,
  la velocidad, el slide, la modulación por golpe, el ajuste en vivo, el lote
  atómico al compás y la cola de basura del motor (un patrón viejo con su patch
  se libera fuera del hilo de audio, como cualquier patrón). Un solo bucle de
  render para toda la familia (`engine/src/synth/perc.rs`, `Voice::render_drum`)
  con el trozo de cada instrumento; las utilidades comunes, ahí: `drive_gains`
  (la saturación del bombo), `sweep_shape` (su barrido), `hit_env` (la envolvente
  de golpe sobre `Env`), `Tilt`, `below_nyquist`, `Jitter`, `DrumNote` y el paso
  banda de pico constante. **El bombo usa también `drive_gains`, `sweep_shape` y
  `Synth::hit_slot`** (la ranura y el choke): mismas operaciones en el mismo
  orden, las huellas de `golden.rs` no cambian.
- **Parámetros del núcleo**: los que significan lo mismo se reutilizan (decay
  principal = `KICK_DECAY`, tiempo de caída = `SWEEP_TIME`, nivel del ruido =
  `CLICK`, frecuencia del filtro del ruido = `CLICK_TONE`, `q` = `RESONANCE`,
  cuerpo = `BODY`, `DRIVE`, `CUTOFF`, `LEVEL`, `PAN`, `GLIDE`); se añaden 14 al
  final de la tabla (`DROP` … `SPACING`, `PARAM_COUNT` de 46 a 60). Los synths que
  no los usan suenan igual (los leen solo la caja, el charles y las palmas) y su
  coste no cambia (medido con el test de CPU del bombo: 0,56 % frente a 0,55 %).
- **Nombres**: los comunes a todos los synths como en el bombo (`level`, `pan`,
  `drive`, `cutoff` y `{lp=…}` por paso, `decay`, `choke`, `quality`, `glide`,
  `seed`; tiempos en ms); los propios, los del encargo en castellano, como hizo el
  FM (`caida`, `caida_t`, `cuerpo`, `cuerpo_decay`, `snap`, `snap_decay`,
  `snap_filtro`, `snap_q`, `ruido`, `tono_ruido`, `metal`, `hp`, `bp`, `q`,
  `brillo`, `decay_abierto`, `ataque`, `curva`, `fuente`, `rafagas`,
  `separacion`, `variacion`). **`tono` es la nota**, como en todos los synths:
  `root` (con nombre de nota o MIDI) y la del paso (`x^3`, `melody`), así que el
  pitch por paso, los redobles con rampa de tono, `transpose()` y el MIDI valen
  sin nada nuevo. En la caja es la frecuencia del cuerpo; en el charles y las
  palmas, cuánto se suben sus frecuencias (un semitono por semitono sobre la
  raíz).
- **Determinismo**: cada golpe empieza desde cero (fases a 0, filtros vacíos) con
  el ruido resembrado desde `seed`: dos golpes iguales dan la misma onda bit a bit
  (test). Con `variacion` (0 a 1), cada golpe cambia la semilla del ruido y
  hasta ±0,3 semitonos, ±25 % el decay, ±20 % el nivel y ±0,3 octavas los filtros
  del ruido, con una secuencia que sale de `seed` y del número del golpe en la
  pista (`perc::Jitter`): la misma en cada ejecución, sin azar sin semilla.
- **Choke**: monofónicos; un golpe nuevo corta el que suena con un fundido recto
  de `choke` ms (0,5 a 20, 1,5 por defecto) en otra ranura de la voz, el mismo
  mecanismo que el bombo. Un cerrado corta así al abierto del mismo charles (test:
  lo que queda del abierto es el abierto por la rampa, y en la unión no salta más
  que cada uno solo). Entre pistas, el `:choke(n)` que ya había (su fundido es el
  de robo del motor, 1,5 ms); no se añade `choke = "nombre"` en el instrumento.
- **Generador metálico del charles**: seis cuadradas a 205,3, 304,4, 369,6,
  522,7, 540 y 800 Hz (las del circuito de platillo y charles de una caja de
  ritmos analógica clásica, medidas en el circuito), cuadradas PolyBLEP del
  núcleo. `metal` las escala (0,25 a 4) y mueve los filtros a medias (en
  octavas): escalar solo las cuadradas apenas cambia el sonido tras el paso alto
  (medido: el centroide se queda en ±100 Hz), así que `metal` es «más agudo y más
  metálico». Cerca de Nyquist cada cuadrada se atenúa desde el 40 % de la
  frecuencia del sobremuestreo y calla en el 45 % (`below_nyquist`): nunca pasa de
  Nyquist. Paso alto de 24 dB/oct (dos `Svf`): con 12 dB/oct quedaba demasiado
  grave (22 dB por debajo a 2 kHz con el corte a 7 kHz).
- **Antialiasing**: PolyBLEP siempre; con `quality = 2` (por defecto) los
  osciladores, el ruido, los filtros del golpe y la saturación van al doble y se
  diezman con el `Halfband` del núcleo. Medido en el charles: sin saturación, lo
  que no cae en un armónico de sus cuadradas está a -40 dB con 1 y a -61 con 2;
  con `drive = 1`, lo que sobra frente al mismo charles a 192 kHz, a -8 dB con 1
  y -16,5 con 2.
- **Filtros de pico constante**: el paso banda del charles, de las palmas y del
  chasquido es `k · banda` (1 en el centro con cualquier `q`); el paso alto del
  chasquido con resonancia llega como mucho a `0,85` (unos 10 dB de pico). Con la
  resonancia sin normalizar, un `q = 1` subía 28 dB.
- **crush**: no se escribe otro reductor de bits en la voz; el de la pista
  (`:fx("crush", { bits = 6 })`) ya existe y se automatiza.
- **Tom y percusión metálica**: el tom es el bombo con otros rangos y sonidos de
  partida (`tom{...}`, la voz del bombo; ver ESTADO). La percusión metálica
  (cencerro, platillo, aro) no se hace aparte: el charles con `metal`, `decay` y
  sus filtros da platillos, y un FM con operadores fijos da cencerros; descrita
  en ESTADO.

## Redobles

Ver «Redobles con rampa» en ESTADO: el redoble ya era exacto (`rN`); lo nuevo son
las rampas a lo largo de él, resueltas al cargar.
